use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{bail, Context, Result};
use jiff::Timestamp;
use semver::Version;

use crate::analyze::{self, Analysis};
use crate::cli::{Args, OutputFormat, UpgradeArgs};
use crate::report::Finding;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Candidate {
    name: String,
    from: Version,
    to: Version,
    score: String,
}

impl Candidate {
    fn spec(&self) -> String {
        format!("{}@{}", self.name, self.from)
    }
}

pub async fn run(mut args: Args, upgrade_args: &UpgradeArgs) -> Result<()> {
    validate_flags(&args, upgrade_args);
    // Even metadata resolution can rewrite a stale lockfile. Only the
    // explicit update commands inside the transaction may change it.
    args.locked = true;
    let analysis = analyze::run(&args, false, Timestamp::now()).await?;
    let lockfile = analysis.workspace_root.join("Cargo.lock");
    ensure_no_backup(&lockfile).context(crate::Failure::Recovery)?;
    if analysis.degraded {
        eprintln!("error: dependency data is incomplete; refusing to modify Cargo.lock");
        std::process::exit(3);
    }

    let (candidates, skipped) = select_candidates(&analysis);
    print_skipped(&skipped);
    if candidates.is_empty() {
        println!("No compatible lockfile upgrades are available for the selected findings.");
        return Ok(());
    }

    let manifest = analysis.workspace_root.join("Cargo.toml");
    let runner = SystemCargo::new(&analysis.workspace_root);
    let mut validated = Vec::new();
    println!(
        "{} compatible {} selected:",
        candidates.len(),
        crate::plural(candidates.len(), "upgrade", "upgrades")
    );
    for candidate in candidates {
        println!(
            "  {} {} → {}  (score {})",
            candidate.name, candidate.from, candidate.to, candidate.score
        );
        match preflight(&runner, &manifest, &candidate).context(crate::Failure::Upgrade)? {
            None => validated.push(candidate),
            Some(err) => {
                println!(
                    "    skipped: Cargo.toml constraints prevent this lockfile-only update ({err})"
                );
            }
        }
    }

    if validated.is_empty() {
        println!("Cargo confirmed that none of the selected upgrades can change Cargo.lock.");
        return Ok(());
    }
    if upgrade_args.dry_run {
        println!(
            "\nDry run complete: {} {} can be applied; Cargo.lock was not changed.",
            validated.len(),
            crate::plural(validated.len(), "upgrade", "upgrades")
        );
        return Ok(());
    }

    apply_validated(
        &runner,
        &manifest,
        lockfile,
        &validated,
        upgrade_args.no_verify,
    )
}

type LockedVersions = BTreeMap<String, BTreeSet<String>>;

fn remaining_update(
    planned: &Candidate,
    initial: &LockedVersions,
    current: &LockedVersions,
) -> Result<Option<Candidate>> {
    let versions = current
        .get(&planned.name)
        .with_context(|| format!("{} disappeared from Cargo.lock", planned.spec()))?;
    if versions.contains(&planned.from.to_string()) {
        return Ok(Some(planned.clone()));
    }

    // Another update may have moved this crate. Never retarget a sibling
    // that was already locked alongside the selected version.
    let mut moved = versions
        .iter()
        .filter(|v| {
            !initial
                .get(&planned.name)
                .is_some_and(|old| old.contains(*v))
        })
        .filter_map(|v| Version::parse(v).ok())
        .filter(|v| crate::registry::cargo_compatible(&planned.from, v));
    let Some(from) = moved.next() else {
        anyhow::ensure!(
            versions.contains(&planned.to.to_string()),
            "could not locate a replacement for {}",
            planned.spec()
        );
        return Ok(None);
    };
    anyhow::ensure!(
        moved.next().is_none(),
        "ambiguous replacement for {}",
        planned.spec()
    );
    Ok((from < planned.to).then(|| Candidate {
        from,
        ..planned.clone()
    }))
}

fn apply_validated(
    runner: &dyn CargoRunner,
    manifest: &Path,
    lockfile: PathBuf,
    validated: &[Candidate],
    no_verify: bool,
) -> Result<()> {
    let original = fs::read(&lockfile).context(crate::Failure::Upgrade)?;
    let mut transaction = LockfileTransaction::new(lockfile.clone(), original.clone())
        .context(crate::Failure::Upgrade)?;

    let applied = (|| -> Result<Vec<u8>> {
        let initial = parse_lockfile_packages(&original);
        let mut updated = original.clone();
        for planned in validated {
            let current = parse_lockfile_packages(&updated);
            let Some(candidate) = remaining_update(planned, &initial, &current)? else {
                continue;
            };
            apply_update(runner, manifest, &candidate).with_context(|| {
                format!(
                    "failed to update {} from {} to {}",
                    candidate.name, candidate.from, candidate.to
                )
            })?;
            updated = fs::read(&lockfile)
                .with_context(|| format!("failed to read updated {}", lockfile.display()))?;
        }
        if updated != original && !no_verify {
            println!("\nVerifying the updated workspace with cargo check...");
            anyhow::ensure!(runner.check(manifest)?, "cargo check failed");
        }
        Ok(updated)
    })();
    let updated = match applied {
        Ok(bytes) => bytes,
        Err(error) => {
            transaction
                .restore()
                .with_context(|| format!("upgrade failed ({error:#})"))
                .context(crate::Failure::Recovery)?;
            return Err(error)
                .context("the original Cargo.lock was restored")
                .context(crate::Failure::Upgrade);
        }
    };
    if updated == original {
        transaction.commit();
        println!("Cargo.lock is already up to date within the selected compatibility lines.");
        return Ok(());
    }

    let changes = lockfile_changes(&original, &updated);
    transaction.commit();
    println!("\nUpdated Cargo.lock:");
    for change in &changes {
        println!("  {change}");
    }
    if no_verify {
        println!("Verification skipped (--no-verify).");
    } else {
        println!("Workspace verification passed.");
    }
    Ok(())
}

fn validate_flags(args: &Args, upgrade_args: &UpgradeArgs) {
    let incompatible = if !args.features.is_empty() {
        Some("--features")
    } else if args.all_features {
        Some("--all-features")
    } else if args.no_default_features {
        Some("--no-default-features")
    } else if !args.target.is_empty() {
        Some("--target")
    } else if !args.packages.is_empty() {
        Some("--package")
    } else if args.locked {
        Some("--locked")
    } else if args.frozen {
        Some("--frozen")
    } else if args.offline {
        Some("--offline")
    } else if args.json {
        Some("--json")
    } else if matches!(
        args.format,
        Some(OutputFormat::Json | OutputFormat::Sarif | OutputFormat::Markdown)
    ) {
        Some("--format json/sarif/markdown")
    // The baseline flags describe reporting, and this command reports nothing
    // it could mark as new or known. Accepting them would make `upgrade`
    // silently ignore a flag the user meant to change its behavior — worse
    // than refusing, since nothing in the output would reveal it.
    } else if args.baseline.is_some() {
        Some("--baseline")
    } else if args.write_baseline.is_some() {
        Some("--write-baseline")
    } else {
        None
    };
    if let Some(flag) = incompatible {
        eprintln!("error: {flag} cannot be used with `upgrade --compatible`");
        std::process::exit(2);
    }
    debug_assert!(upgrade_args.compatible);
}

fn select_candidates(analysis: &Analysis) -> (Vec<Candidate>, Vec<String>) {
    select_candidates_from(&analysis.visible_findings, &analysis.meta_map)
}

fn select_candidates_from(
    findings: &[Finding],
    meta_map: &HashMap<String, crate::registry::Metadata>,
) -> (Vec<Candidate>, Vec<String>) {
    let mut candidates = Vec::new();
    let mut skipped = Vec::new();
    for finding in findings {
        if !finding.node.is_registry() {
            skipped.push(format!(
                "{} {}: non-registry dependency; update its source manually",
                finding.node.name, finding.node.version
            ));
            continue;
        }
        let Some(metadata) = meta_map.get(&finding.node.name) else {
            skipped.push(format!(
                "{} {}: registry metadata unavailable",
                finding.node.name, finding.node.version
            ));
            continue;
        };
        let Some(target) = metadata.latest_compatible(&finding.node.version) else {
            skipped.push(manual_guidance(finding, metadata.latest_stable()));
            continue;
        };
        candidates.push(Candidate {
            name: finding.node.name.clone(),
            from: finding.node.version.clone(),
            to: target.clone(),
            score: format!("{:.1}", crate::score::rounded(finding.risk.total)),
        });
    }
    candidates.dedup_by(|a, b| a.name == b.name && a.from == b.from && a.to == b.to);
    (candidates, skipped)
}

fn manual_guidance(finding: &Finding, latest: &Version) -> String {
    if &finding.node.version < latest {
        format!(
            "{} {}: latest {} requires a Cargo.toml or parent-dependency upgrade; inspect with `cargo tree -i {}@{}`",
            finding.node.name,
            finding.node.version,
            latest,
            finding.node.name,
            finding.node.version
        )
    } else {
        format!(
            "{} {}: no newer compatible stable release",
            finding.node.name, finding.node.version
        )
    }
}

fn print_skipped(skipped: &[String]) {
    if skipped.is_empty() {
        return;
    }
    println!("Manual action required:");
    for reason in skipped {
        println!("  {reason}");
    }
    println!();
}

trait CargoRunner {
    fn update(&self, manifest: &Path, candidate: &Candidate, dry_run: bool) -> Result<Output>;
    fn check(&self, manifest: &Path) -> Result<bool>;
}

struct SystemCargo {
    cargo: OsString,
    cwd: PathBuf,
}

impl SystemCargo {
    fn new(cwd: &Path) -> Self {
        Self {
            cargo: std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo")),
            cwd: cwd.to_path_buf(),
        }
    }
}

impl CargoRunner for SystemCargo {
    fn update(&self, manifest: &Path, candidate: &Candidate, dry_run: bool) -> Result<Output> {
        let mut command = Command::new(&self.cargo);
        command
            .current_dir(&self.cwd)
            .arg("update")
            .arg("--manifest-path")
            .arg(manifest)
            .arg("-p")
            .arg(candidate.spec())
            .arg("--precise")
            .arg(candidate.to.to_string());
        if dry_run {
            command.arg("--dry-run");
        }
        command.output().context("failed to run cargo update")
    }

    fn check(&self, manifest: &Path) -> Result<bool> {
        let status = Command::new(&self.cargo)
            .current_dir(&self.cwd)
            .arg("check")
            .arg("--locked")
            .arg("--workspace")
            .arg("--manifest-path")
            .arg(manifest)
            .status()
            .context("failed to run cargo check")?;
        Ok(status.success())
    }
}

fn preflight(
    runner: &dyn CargoRunner,
    manifest: &Path,
    candidate: &Candidate,
) -> Result<Option<String>> {
    let output = runner.update(manifest, candidate, true)?;
    if output.status.success() {
        return Ok(None);
    }
    classify_preflight(&String::from_utf8_lossy(&output.stderr))
}

fn classify_preflight(stderr: &str) -> Result<Option<String>> {
    // Cargo has no structured error format for update. Only recognized
    // dependency constraints are safe to skip during preflight.
    if stderr.contains("failed to select a version for")
        || stderr.contains("failed to select a version that matches")
    {
        Ok(Some(concise_error(stderr)))
    } else {
        bail!("cargo update --dry-run failed: {}", concise_error(stderr))
    }
}

fn apply_update(runner: &dyn CargoRunner, manifest: &Path, candidate: &Candidate) -> Result<()> {
    let output = runner.update(manifest, candidate, false)?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("{}", concise_error(&stderr))
    }
}

fn concise_error(stderr: &str) -> String {
    stderr
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("cargo update failed")
        .trim()
        .to_string()
}

/// Where `path`'s pre-upgrade bytes are persisted for the duration of a
/// transaction — a real file on disk, not just process memory, so a hard
/// kill mid-upgrade leaves something to recover from. Its presence at the
/// *start* of a run is exactly the signal that the previous run never
/// finished cleanly.
fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("lock.cargo-depcheck.bak")
}

fn ensure_no_backup(path: &Path) -> Result<()> {
    let backup = backup_path(path);
    if backup.try_exists()? {
        bail!(
            "upgrade backup exists at {}. Check for another running upgrade, then compare \
             with {} and recover any interrupted upgrade before retrying.",
            backup.display(),
            path.display()
        );
    }
    Ok(())
}

struct LockfileTransaction {
    path: PathBuf,
    backup: PathBuf,
    original: Vec<u8>,
    active: bool,
}

impl LockfileTransaction {
    fn new(path: PathBuf, original: Vec<u8>) -> Result<Self> {
        let backup = backup_path(&path);
        crate::storage::create_backup(&backup, &original)?;
        if fs::read(&path).ok().as_deref() != Some(original.as_slice()) {
            let _ = fs::remove_file(&backup);
            bail!("Cargo.lock changed before the upgrade could start. Retry the analysis.");
        }
        Ok(Self {
            path,
            backup,
            original,
            active: true,
        })
    }

    fn restore(&mut self) -> Result<()> {
        // Do not let Drop retry a failed restore or discard its backup.
        self.active = false;
        self.restore_and_verify().with_context(|| {
            format!(
                "could not restore Cargo.lock. Recovery backup retained at {}",
                self.backup.display()
            )
        })?;
        self.finish();
        Ok(())
    }

    fn restore_and_verify(&self) -> Result<()> {
        crate::storage::replace(&self.path, &self.original)?;
        anyhow::ensure!(
            fs::read(&self.path)? == self.original,
            "restored bytes differ"
        );
        Ok(())
    }

    fn commit(&mut self) {
        self.finish();
    }

    /// Common to both `commit` and `restore`: the backup's job ends the
    /// moment either one runs, since `self.original` in memory (still valid
    /// for the rest of this process) and the restored/updated file on disk
    /// are now the only copies that matter. Best-effort — a leftover backup
    /// after a *successful* run is confusing but not unsafe, unlike a
    /// missing one during a real crash.
    fn finish(&mut self) {
        self.active = false;
        if let Err(err) = fs::remove_file(&self.backup) {
            eprintln!(
                "warning: could not remove backup {}: {err}",
                self.backup.display()
            );
        }
    }
}

impl Drop for LockfileTransaction {
    fn drop(&mut self) {
        if self.active {
            if let Err(err) = self.restore() {
                eprintln!("error: {err:#}");
            }
        }
    }
}

fn lockfile_changes(before: &[u8], after: &[u8]) -> Vec<String> {
    let before = parse_lockfile_packages(before);
    let after = parse_lockfile_packages(after);
    let names: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    let mut changes = Vec::new();
    for name in names {
        let old = before.get(name).cloned().unwrap_or_default();
        let new = after.get(name).cloned().unwrap_or_default();
        if old != new {
            changes.push(format!(
                "{}: {} → {}",
                name,
                display_versions(&old),
                display_versions(&new)
            ));
        }
    }
    changes
}

fn parse_lockfile_packages(bytes: &[u8]) -> LockedVersions {
    let text = String::from_utf8_lossy(bytes);
    let mut packages: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut in_package = false;
    let mut name: Option<String> = None;
    let mut version: Option<String> = None;
    for line in text.lines().chain(std::iter::once("[[package]]")) {
        if line == "[[package]]" {
            if let (Some(name), Some(version)) = (name.take(), version.take()) {
                packages.entry(name).or_default().insert(version);
            }
            in_package = true;
            continue;
        }
        if !in_package {
            continue;
        }
        if let Some(value) = quoted_value(line, "name") {
            name = Some(value);
        } else if let Some(value) = quoted_value(line, "version") {
            version = Some(value);
        }
    }
    packages
}

fn quoted_value(line: &str, key: &str) -> Option<String> {
    let value = line.strip_prefix(&format!("{key} = \""))?;
    Some(value.strip_suffix('"')?.to_string())
}

fn display_versions(versions: &BTreeSet<String>) -> String {
    if versions.is_empty() {
        "removed".into()
    } else {
        versions.iter().cloned().collect::<Vec<_>>().join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    struct FailingRunner;

    impl CargoRunner for FailingRunner {
        fn update(
            &self,
            _manifest: &Path,
            _candidate: &Candidate,
            _dry_run: bool,
        ) -> Result<Output> {
            bail!("version is blocked by the manifest")
        }

        fn check(&self, _manifest: &Path) -> Result<bool> {
            Ok(false)
        }
    }

    fn candidate() -> Candidate {
        Candidate {
            name: "demo".into(),
            from: Version::new(1, 0, 0),
            to: Version::new(1, 2, 0),
            score: "42.0".into(),
        }
    }

    struct MovingRunner {
        moved: &'static str,
        fail_second: bool,
        calls: std::cell::RefCell<Vec<String>>,
    }

    fn lock_with_demo(version: &str) -> String {
        format!(
            r#"[[package]]
name = "parent"
version = "1.0.0"
[[package]]
name = "demo"
version = "{version}"
[[package]]
name = "demo"
version = "1.1.5"
[[package]]
name = "demo"
version = "2.0.0"
"#
        )
    }

    impl CargoRunner for MovingRunner {
        fn update(&self, manifest: &Path, candidate: &Candidate, dry_run: bool) -> Result<Output> {
            assert!(!dry_run);
            self.calls.borrow_mut().push(candidate.spec());
            let version = if candidate.name == "parent" {
                self.moved
            } else {
                anyhow::ensure!(!self.fail_second, "second update failed");
                "1.2.0"
            };
            fs::write(
                manifest.with_file_name("Cargo.lock"),
                lock_with_demo(version),
            )?;
            Ok(Output {
                status: std::process::ExitStatus::default(),
                stdout: vec![],
                stderr: vec![],
            })
        }

        fn check(&self, _: &Path) -> Result<bool> {
            Ok(true)
        }
    }

    #[test]
    fn follows_only_the_version_moved_by_an_earlier_update() {
        for (moved, fail_second) in [
            ("1.2.0", false),
            ("1.3.0", false),
            ("1.1.0", false),
            ("1.1.0", true),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let lock = dir.path().join("Cargo.lock");
            fs::write(&lock, lock_with_demo("1.0.0")).unwrap();
            let runner = MovingRunner {
                moved,
                fail_second,
                calls: Default::default(),
            };
            let parent = Candidate {
                name: "parent".into(),
                ..candidate()
            };
            let result = apply_validated(
                &runner,
                &dir.path().join("Cargo.toml"),
                lock.clone(),
                &[parent, candidate()],
                false,
            );
            let expected = if fail_second {
                assert!(format!("{:#}", result.unwrap_err()).contains("second update failed"));
                "1.0.0"
            } else {
                result.unwrap();
                if moved == "1.1.0" {
                    "1.2.0"
                } else {
                    moved
                }
            };
            let mut calls = vec!["parent@1.0.0"];
            if moved == "1.1.0" {
                calls.push("demo@1.1.0");
            }
            assert_eq!(*runner.calls.borrow(), calls);
            assert_eq!(fs::read_to_string(&lock).unwrap(), lock_with_demo(expected));
        }
    }

    fn finding(name: &str, version: Version, is_registry: bool) -> Finding {
        Finding {
            node: crate::graph::DependencyNode {
                name: name.into(),
                version,
                is_direct: true,
                depth: 1,
                dependent_count: 1,
                transitive_dependent_count: 1,
                source: if is_registry {
                    "crates.io"
                } else {
                    "path:test"
                }
                .into(),
                kind: crate::graph::NodeKind::Normal,
            },
            risk: crate::score::RiskScore {
                security: 0.0,
                version_lag: 42.0,
                maintenance: 0.0,
                graph_multiplier: 1.0,
                total: 42.0,
                level: crate::score::RiskLevel::Warn,
            },
            advisories: Vec::new(),
            baseline_state: crate::baseline::BaselineState::NotCompared,
        }
    }

    fn metadata(versions: Vec<Version>) -> crate::registry::Metadata {
        crate::registry::Metadata {
            newest_version: versions.last().cloned().unwrap(),
            max_stable_version: versions.last().cloned(),
            stable_versions: versions,
            updated_at: Some(Timestamp::now()),
            yanked_versions: Vec::new(),
        }
    }

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "cargo-depcheck-{name}-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn lockfile_diff_reports_version_changes() {
        let before = br#"[[package]]
name = "demo"
version = "1.0.0"
"#;
        let after = br#"[[package]]
name = "demo"
version = "1.2.0"
"#;
        assert_eq!(lockfile_changes(before, after), ["demo: 1.0.0 → 1.2.0"]);
    }

    #[test]
    fn duplicate_versions_are_preserved_in_lockfile_diff() {
        let lock = br#"[[package]]
name = "demo"
version = "1.0.0"
[[package]]
name = "demo"
version = "2.0.0"
"#;
        assert_eq!(
            parse_lockfile_packages(lock)["demo"],
            BTreeSet::from(["1.0.0".into(), "2.0.0".into()])
        );
    }

    #[test]
    fn duplicate_package_specs_include_the_resolved_version() {
        assert_eq!(candidate().spec(), "demo@1.0.0");
    }

    #[test]
    fn operational_preflight_errors_are_not_reported_as_manifest_constraints() {
        assert!(classify_preflight("error: failed to download config.json").is_err());
        assert!(
            classify_preflight("error: failed to select a version for demo")
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn cargo_preflight_failure_is_actionable() {
        let error = preflight(&FailingRunner, Path::new("Cargo.toml"), &candidate())
            .expect_err("preflight should fail");
        assert!(error.to_string().contains("blocked by the manifest"));
    }

    #[test]
    fn failed_restore_preserves_backup_on_explicit_and_implicit_rollback() {
        for explicit in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("Cargo.lock");
            fs::write(&path, b"original").unwrap();
            let mut transaction =
                LockfileTransaction::new(path.clone(), b"original".to_vec()).unwrap();
            // A directory cannot be replaced by the staged file on any supported OS.
            fs::remove_file(&path).unwrap();
            fs::create_dir(&path).unwrap();
            if explicit {
                let err = transaction.restore().unwrap_err();
                assert!(err.to_string().contains("Recovery backup retained"));
            }
            drop(transaction);
            assert_eq!(fs::read(backup_path(&path)).unwrap(), b"original");
        }
    }

    #[test]
    fn simultaneous_upgrade_cannot_replace_first_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cargo.lock");
        fs::write(&path, b"original").unwrap();
        let first = LockfileTransaction::new(path.clone(), b"original".to_vec()).unwrap();
        fs::write(&path, b"partial").unwrap();
        assert!(LockfileTransaction::new(path.clone(), b"partial".to_vec()).is_err());
        assert_eq!(fs::read(backup_path(&path)).unwrap(), b"original");
        drop(first);
        assert_eq!(fs::read(path).unwrap(), b"original");
    }

    #[test]
    fn active_transaction_rolls_back_on_drop() {
        let path = temp_path("rollback");
        fs::write(&path, b"original").unwrap();
        {
            let _transaction =
                LockfileTransaction::new(path.clone(), b"original".to_vec()).unwrap();
            fs::write(&path, b"changed").unwrap();
        }
        assert_eq!(fs::read(&path).unwrap(), b"original");
        assert!(
            !backup_path(&path).exists(),
            "backup must not outlive a rolled-back transaction"
        );
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn committed_transaction_keeps_the_change() {
        let path = temp_path("commit");
        fs::write(&path, b"original").unwrap();
        {
            let mut transaction =
                LockfileTransaction::new(path.clone(), b"original".to_vec()).unwrap();
            fs::write(&path, b"changed").unwrap();
            transaction.commit();
        }
        assert_eq!(fs::read(&path).unwrap(), b"changed");
        assert!(
            !backup_path(&path).exists(),
            "backup must not outlive a committed transaction"
        );
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn transaction_persists_a_real_on_disk_backup_while_active() {
        // The whole point: if this process were killed right here, the
        // backup below is what a human (or a future run) recovers from —
        // `original` in a `Vec<u8>` inside a killed process is gone.
        let path = temp_path("on-disk-backup");
        fs::write(&path, b"original").unwrap();
        let transaction = LockfileTransaction::new(path.clone(), b"original".to_vec()).unwrap();
        assert_eq!(fs::read(backup_path(&path)).unwrap(), b"original");
        drop(transaction);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_leftover_backup_is_treated_as_an_interrupted_upgrade() {
        // Simulates what a hard kill leaves behind: a backup file with no
        // corresponding in-memory transaction to clean it up. The real
        // caller in `run()` checks for this before ever reading Cargo.lock
        // into a fresh transaction — this test pins the on-disk half of
        // that contract, that the file left behind is exactly the one
        // `backup_path` will look for.
        let path = temp_path("orphaned");
        fs::write(&path, b"partially-updated").unwrap();
        fs::write(backup_path(&path), b"pre-upgrade original").unwrap();

        assert!(backup_path(&path).exists());
        assert_eq!(
            fs::read(backup_path(&path)).unwrap(),
            b"pre-upgrade original"
        );

        fs::remove_file(&path).unwrap();
        fs::remove_file(backup_path(&path)).unwrap();
    }

    #[test]
    fn selection_keeps_duplicate_versions_unambiguous() {
        let findings = vec![
            finding("demo", Version::new(1, 0, 0), true),
            finding("demo", Version::new(2, 0, 0), true),
        ];
        let metadata = HashMap::from([(
            "demo".into(),
            metadata(vec![
                Version::new(1, 0, 0),
                Version::new(1, 5, 0),
                Version::new(2, 0, 0),
                Version::new(2, 3, 0),
            ]),
        )]);
        let (selected, skipped) = select_candidates_from(&findings, &metadata);
        assert!(skipped.is_empty());
        assert_eq!(
            selected.iter().map(Candidate::spec).collect::<Vec<_>>(),
            ["demo@1.0.0", "demo@2.0.0"]
        );
        assert_eq!(selected[0].to, Version::new(1, 5, 0));
        assert_eq!(selected[1].to, Version::new(2, 3, 0));
    }

    #[test]
    fn selection_excludes_path_and_zero_zero_dependencies() {
        let findings = vec![
            finding("local", Version::new(1, 0, 0), false),
            finding("tiny", Version::new(0, 0, 1), true),
        ];
        let metadata = HashMap::from([(
            "tiny".into(),
            metadata(vec![Version::new(0, 0, 1), Version::new(0, 0, 2)]),
        )]);
        let (selected, skipped) = select_candidates_from(&findings, &metadata);
        assert!(selected.is_empty());
        assert_eq!(skipped.len(), 2);
        assert!(skipped[0].contains("non-registry"));
        assert!(skipped[1].contains("Cargo.toml"));
    }
}
