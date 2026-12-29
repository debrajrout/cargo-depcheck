//! CLI integration tests. Registry fixtures require an initial cache warm-up.

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

const NO_DEPS_MANIFEST: &str = "tests/fixtures/no-deps/Cargo.toml";
const PATH_CHAIN_MANIFEST: &str = "tests/fixtures/chain/Cargo.toml";
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

fn depcheck() -> Command {
    Command::cargo_bin("cargo-depcheck").expect("binary should build")
}

fn report_ignored(config_rules: &str, flags: &[&str]) -> serde_json::Value {
    let dir = tempfile::tempdir().unwrap();
    let manifest = dir.path().join("Cargo.toml");
    fs::create_dir(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/main.rs"), "fn main() {}\n").unwrap();
    fs::write(
        &manifest,
        format!(
            "{}\n[package.metadata.depcheck]\nignore = [{config_rules}]\n",
            include_str!("fixtures/no-deps/Cargo.toml"),
        ),
    )
    .unwrap();
    let result = depcheck()
        .args(["depcheck", "--json", "--offline", "--no-advisories"])
        .arg("--manifest-path")
        .arg(manifest)
        .args(flags)
        .assert()
        .success();
    let mut report: serde_json::Value =
        serde_json::from_slice(&result.get_output().stdout).unwrap();
    report["ignored"].take()
}

#[test]
fn report_ignore_with_expiry() {
    let ignored = report_ignored(
        r#"{ crate = "example", reason = "under review", expires = "2099-03-07" }"#,
        &[],
    );
    assert_eq!(
        ignored,
        serde_json::json!([{"name": "example", "reason": "under review", "expires": "2099-03-07"}]),
    );
}

#[test]
fn report_ignore_without_expiry() {
    let ignored = report_ignored(r#"{ crate = "example", reason = "under review" }"#, &[]);
    assert_eq!(
        ignored,
        serde_json::json!([{"name": "example", "reason": "under review", "expires": null}]),
    );
}

#[test]
fn report_ignore_from_cli_only() {
    let ignored = report_ignored("", &["--ignore", "example"]);
    assert_eq!(
        ignored,
        serde_json::json!([{"name": "example", "reason": null, "expires": null}]),
    );
}

#[test]
fn report_ignore_preserves_config_metadata_on_cli_overlap() {
    let ignored = report_ignored(
        r#"{ crate = "example", reason = "under review", expires = "2099-03-07" }"#,
        &["--ignore", "example"],
    );
    assert_eq!(
        ignored,
        serde_json::json!([{"name": "example", "reason": "under review", "expires": "2099-03-07"}]),
    );
}

#[test]
fn report_ignore_omits_expired_config_rule() {
    let ignored = report_ignored(r#"{ crate = "example", expires = "2000-03-07" }"#, &[]);
    assert_eq!(ignored, serde_json::json!([]));
}

fn copy_no_deps_fixture() -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "cargo-depcheck-cli-{}-{}",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(root.join("src")).unwrap();
    for relative in ["Cargo.toml", "Cargo.lock", "src/main.rs"] {
        fs::copy(
            std::path::Path::new("tests/fixtures/no-deps").join(relative),
            root.join(relative),
        )
        .unwrap();
    }
    root
}

#[test]
fn version_flag_prints_version_and_exits_zero() {
    depcheck()
        .args(["depcheck", "--version"])
        .assert()
        .success()
        .stdout(predicate::str::contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn bare_invocation_help_does_not_leak_internal_comment() {
    depcheck()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Outer struct").not());
}

#[test]
fn subcommand_help_does_not_leak_internal_comment() {
    depcheck()
        .args(["depcheck", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Outer struct").not());
}

#[test]
fn quiet_prints_at_most_two_lines() {
    let assert = depcheck()
        .args([
            "depcheck",
            "--manifest-path",
            NO_DEPS_MANIFEST,
            "--quiet",
            "--no-advisories",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(
        stdout.lines().count() <= 2,
        "expected <= 2 lines, got: {stdout:?}"
    );
}

#[test]
fn no_color_env_disables_ansi_escapes() {
    let assert = depcheck()
        .env("NO_COLOR", "1")
        .args([
            "depcheck",
            "--manifest-path",
            NO_DEPS_MANIFEST,
            "--no-advisories",
        ])
        .assert()
        .success();
    assert!(!assert.get_output().stdout.contains(&0x1b));
}

#[test]
fn color_never_wins_over_clicolor_force() {
    let assert = depcheck()
        .env("CLICOLOR_FORCE", "1")
        .args([
            "depcheck",
            "--manifest-path",
            NO_DEPS_MANIFEST,
            "--color",
            "never",
            "--no-advisories",
        ])
        .assert()
        .success();
    assert!(!assert.get_output().stdout.contains(&0x1b));
}

#[test]
fn color_always_forces_ansi_even_with_no_color_set() {
    let assert = depcheck()
        .env("NO_COLOR", "1")
        .args([
            "depcheck",
            "--manifest-path",
            NO_DEPS_MANIFEST,
            "--color",
            "always",
            "--no-advisories",
        ])
        .assert()
        .success();
    assert!(assert.get_output().stdout.contains(&0x1b));
}

#[test]
fn empty_no_color_does_not_disable_color() {
    // NO_COLOR must be "present and not an empty string" to apply —
    // https://no-color.org/. An empty value must not suppress color.
    let assert = depcheck()
        .env("NO_COLOR", "")
        .env("CLICOLOR_FORCE", "1")
        .args([
            "depcheck",
            "--manifest-path",
            NO_DEPS_MANIFEST,
            "--no-advisories",
        ])
        .assert()
        .success();
    assert!(assert.get_output().stdout.contains(&0x1b));
}

#[test]
fn invalid_flag_value_exits_two() {
    depcheck()
        .args(["depcheck", "--fail-on", "bogus"])
        .assert()
        .code(2);
}

#[test]
fn json_flag_conflicts_with_different_format() {
    for format in ["human", "markdown", "sarif"] {
        depcheck()
            .args([
                "depcheck",
                "--json",
                "--format",
                format,
                "--no-advisories",
                "--manifest-path",
                NO_DEPS_MANIFEST,
            ])
            .assert()
            .code(2)
            .stderr(predicate::str::contains("--json"))
            .stderr(predicate::str::contains(format!("--format {format}")));
    }
}

#[test]
fn json_flag_accepts_matching_format_json() {
    let assert = depcheck()
        .args([
            "depcheck",
            "--json",
            "--format",
            "json",
            "--no-advisories",
            "--manifest-path",
            NO_DEPS_MANIFEST,
        ])
        .assert()
        .success();
    let _: serde_json::Value =
        serde_json::from_slice(&assert.get_output().stdout).expect("valid JSON report");
}

#[test]
fn explain_rejects_conflicting_json_and_format() {
    depcheck()
        .args([
            "depcheck",
            "explain",
            "serde",
            "--json",
            "--format",
            "markdown",
            "--no-advisories",
            "--manifest-path",
            NO_DEPS_MANIFEST,
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--json"))
        .stderr(predicate::str::contains("--format markdown"));
}

#[test]
fn top_rejects_zero_rather_than_silently_reporting_nothing() {
    depcheck()
        .args([
            "depcheck",
            "--top",
            "0",
            "--manifest-path",
            NO_DEPS_MANIFEST,
        ])
        .assert()
        .code(2);
}

#[test]
fn markdown_output_is_plain_and_carries_the_sticky_comment_marker() {
    let assert = depcheck()
        .args([
            "depcheck",
            "--format",
            "markdown",
            "--no-advisories",
            "--manifest-path",
            NO_DEPS_MANIFEST,
        ])
        .env("CLICOLOR_FORCE", "1")
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();

    assert!(
        stdout.starts_with("<!-- cargo-depcheck -->"),
        "the marker must be first so automation can update its own comment: {stdout}"
    );
    // CLICOLOR_FORCE is set above precisely because CI often sets it: the
    // Markdown body must never carry terminal escapes into a PR comment.
    assert!(
        !stdout.contains('\u{1b}'),
        "ANSI escape leaked into Markdown: {stdout:?}"
    );
    assert!(stdout.contains("cargo-depcheck —"), "{stdout}");
}

#[test]
fn thresholds_are_checked_for_cli_environment_and_manifest() {
    for invalid in ["NaN", "inf", "-inf", "-1", "101"] {
        depcheck()
            .args([
                "depcheck",
                &format!("--threshold={invalid}"),
                "--no-advisories",
                "--manifest-path",
                NO_DEPS_MANIFEST,
            ])
            .assert()
            .code(2)
            .stderr(predicate::str::contains("threshold"));
    }
    depcheck()
        .env("CARGO_DEPCHECK_THRESHOLD", "NaN")
        .args([
            "depcheck",
            "--no-advisories",
            "--manifest-path",
            NO_DEPS_MANIFEST,
        ])
        .assert()
        .code(2);
    let root = copy_no_deps_fixture();
    let path = root.join("Cargo.toml");
    let manifest = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        format!("{manifest}\n[package.metadata.depcheck]\nthreshold = 101\n"),
    )
    .unwrap();
    depcheck()
        .current_dir(&root)
        .args(["depcheck", "--no-advisories"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("threshold"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn malformed_or_degraded_baselines_are_usage_errors() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("baseline.json");
    for body in [
        r#"{}"#,
        r#"{"findings":[{"name":"","version":"1.0.0"}]}"#,
        r#"{"findings":[{"name":"demo","version":"bad"}]}"#,
        r#"{"findings":[{"name":"demo","version":"1.0.0","level":"typo"}]}"#,
        r#"{"findings":[],"summary":{"degraded":true}}"#,
    ] {
        fs::write(&path, body).unwrap();
        depcheck()
            .args([
                "depcheck",
                "--no-advisories",
                "--manifest-path",
                NO_DEPS_MANIFEST,
                "--baseline",
            ])
            .arg(&path)
            .assert()
            .code(2);
    }
}

#[test]
fn a_baseline_round_trips_through_a_written_file() {
    let root = copy_no_deps_fixture();
    let baseline = root.join("depcheck-baseline.json");

    depcheck()
        .args([
            "depcheck",
            "--no-advisories",
            "--write-baseline",
            baseline.to_str().unwrap(),
            "--manifest-path",
        ])
        .arg(root.join("Cargo.toml"))
        .assert()
        .success();

    let written = fs::read_to_string(&baseline).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&written).unwrap();
    assert!(
        parsed.get("findings").is_some_and(|f| f.is_array()),
        "a baseline must be a readable report: {written}"
    );

    // Comparing a run against a baseline taken from that same state must find
    // nothing new — the property the whole feature rests on.
    depcheck()
        .args([
            "depcheck",
            "--no-advisories",
            "--fail-on",
            "warn",
            "--baseline",
            baseline.to_str().unwrap(),
            "--manifest-path",
        ])
        .arg(root.join("Cargo.toml"))
        .assert()
        .success()
        .stdout(predicate::str::contains("0 new"));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_missing_baseline_file_explains_how_to_create_one() {
    depcheck()
        .args([
            "depcheck",
            "--no-advisories",
            "--baseline",
            "/nonexistent/depcheck-baseline.json",
            "--manifest-path",
            NO_DEPS_MANIFEST,
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--write-baseline"));
}

#[test]
fn baseline_protects_workspace_files_before_cargo_runs() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("member")).unwrap();
    fs::write(root.join("Cargo.toml"), "[workspace]\nmembers=['member']\n").unwrap();
    fs::write(
        root.join("member/Cargo.toml"),
        "[package]\nname='member'\nversion='1.0.0'\n",
    )
    .unwrap();
    fs::create_dir(root.join("member/src")).unwrap();
    fs::write(root.join("member/src/lib.rs"), "").unwrap();
    let lock = root.join("Cargo.lock");
    let backup = root.join("Cargo.lock.cargo-depcheck.bak");
    for path in [
        lock.clone(),
        backup.clone(),
        root.join("Cargo.toml"),
        root.join("member/Cargo.toml"),
    ] {
        let before = fs::read(&path).ok();
        depcheck()
            .current_dir(root.join("member"))
            .args([
                "depcheck",
                "--offline",
                "--no-advisories",
                "--write-baseline",
            ])
            .arg(&path)
            .assert()
            .code(2)
            .stderr(predicate::str::contains("--write-baseline"));
        assert_eq!(fs::read(path).ok(), before);
        assert!(!lock.exists());
    }
    for path in [&lock, &backup] {
        fs::write(path, "preserve me").unwrap();
        depcheck()
            .current_dir(root.join("member"))
            .args(["depcheck", "--locked", "--write-baseline"])
            .arg(std::path::Path::new("..").join(path.file_name().unwrap()))
            .assert()
            .code(2)
            .stderr(predicate::str::contains("--write-baseline"));
        assert_eq!(fs::read_to_string(path).unwrap(), "preserve me");
    }
}

#[test]
fn baseline_rejects_aliases_but_allows_a_separate_output() {
    let root = copy_no_deps_fixture();
    let input = root.join("report.json");
    let original = r#"{"findings":[]}"#;
    fs::write(&input, original).unwrap();
    fs::hard_link(&input, root.join("hardlink.json")).unwrap();
    let mut targets = vec!["./report.json", "src/../report.json", "hardlink.json"];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&root, root.join("link")).unwrap();
        targets.push("link/report.json");
    }
    targets.push("report.json");
    for target in targets {
        depcheck()
            .current_dir(&root)
            .args([
                "depcheck",
                "--offline",
                "--no-advisories",
                "--baseline",
                "report.json",
                "--write-baseline",
                target,
            ])
            .assert()
            .code(2)
            .stderr(predicate::str::contains("--baseline and --write-baseline"));
        assert_eq!(fs::read_to_string(&input).unwrap(), original);
    }
    depcheck()
        .current_dir(&root)
        .args([
            "depcheck",
            "--offline",
            "--no-advisories",
            "--baseline",
            "report.json",
            "--write-baseline",
            "new.json",
        ])
        .assert()
        .success();
    assert!(root.join("new.json").is_file());
    assert_eq!(fs::read_to_string(input).unwrap(), original);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn write_baseline_refuses_a_truncated_report() {
    depcheck()
        .args([
            "depcheck",
            "--top",
            "3",
            "--write-baseline",
            "/tmp/should-not-be-written.json",
            "--manifest-path",
            NO_DEPS_MANIFEST,
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--top cannot be used"));
    assert!(
        !std::path::Path::new("/tmp/should-not-be-written.json").exists(),
        "the rejected run must not have written a baseline"
    );
}

#[test]
fn explain_names_a_missing_crate_and_suggests_close_matches() {
    depcheck()
        .args([
            "depcheck",
            "explain",
            "serde",
            "--no-advisories",
            "--manifest-path",
            NO_DEPS_MANIFEST,
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("not in this project's analyzed"))
        .stderr(predicate::str::contains("--include-build"));
}

#[test]
fn explain_rejects_sarif_which_describes_a_project_not_a_crate() {
    depcheck()
        .args([
            "depcheck",
            "explain",
            "serde",
            "--format",
            "sarif",
            "--manifest-path",
            NO_DEPS_MANIFEST,
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--format sarif"));
}

#[test]
fn explain_rejects_report_flags_before_analysis() {
    // Without a manifest, starting analysis would fail with a cargo metadata error.
    let dir = tempfile::tempdir().unwrap();
    for (flag, value) in [
        ("--baseline", "baseline.json"),
        ("--write-baseline", "baseline.json"),
        ("--top", "1"),
    ] {
        depcheck()
            .current_dir(dir.path())
            .args(["depcheck", "explain", "serde", "--no-advisories"])
            .args(["--manifest-path", "Cargo.toml", flag, value])
            .assert()
            .code(2)
            .stdout("")
            .stderr(predicate::str::contains(format!(
                "error: {flag} cannot be used with explain"
            )));
    }
    assert!(!dir.path().join("baseline.json").exists());
}

#[test]
fn explain_uses_the_threshold_and_accepts_a_ci_failure_policy() {
    depcheck()
        .env("CARGO_DEPCHECK_FAIL_ON", "warn")
        .args([
            "depcheck",
            "explain",
            "chain-leaf",
            "--threshold",
            "75",
            "--no-advisories",
            "--manifest-path",
            PATH_CHAIN_MANIFEST,
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "below your display threshold of 75",
        ));
}

#[test]
fn explain_help_documents_the_path_limit() {
    depcheck()
        .args(["depcheck", "explain", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--max-paths"));
}

#[test]
fn explain_rejects_a_zero_path_limit() {
    depcheck()
        .args([
            "depcheck",
            "explain",
            "chain-leaf",
            "--max-paths",
            "0",
            "--no-advisories",
            "--manifest-path",
            PATH_CHAIN_MANIFEST,
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--max-paths"));
}

#[test]
fn explain_reports_a_path_dependency_with_its_dependency_path() {
    // The `chain` fixture is all path dependencies, so this stays
    // network-free while still exercising the real path search:
    // chain-root → chain-mid → chain-leaf.
    depcheck()
        .args([
            "depcheck",
            "explain",
            "chain-leaf",
            "--max-paths",
            "1",
            "--no-advisories",
            "--color",
            "never",
            "--manifest-path",
            PATH_CHAIN_MANIFEST,
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("chain-leaf"))
        .stdout(predicate::str::contains("Pulled in by"))
        .stdout(predicate::str::contains(
            "chain-root → chain-mid 0.1.0 → chain-leaf 0.1.0",
        ));
}

#[test]
fn upgrade_help_documents_the_safety_controls() {
    depcheck()
        .args(["depcheck", "upgrade", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--compatible"))
        .stdout(predicate::str::contains("--dry-run"))
        .stdout(predicate::str::contains("--no-verify"));
}

#[test]
fn analysis_scope_resolves_features_and_platforms_offline() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for name in ["app", "base", "extra", "win", "linux", "macos"] {
        let path = root.join(name);
        fs::create_dir_all(path.join("src")).unwrap();
        fs::write(path.join("src/lib.rs"), "").unwrap();
        fs::write(
            path.join("Cargo.toml"),
            format!("[package]\nname = '{name}'\nversion = '0.1.0'\nedition = '2021'\n"),
        )
        .unwrap();
    }
    let manifest = root.join("app/Cargo.toml");
    let mut contents = fs::read_to_string(&manifest).unwrap();
    contents.push_str(
        r#"
[features]
default = ["dep:base"]
extras = ["dep:extra"]
[dependencies]
base = { path = "../base", optional = true }
extra = { path = "../extra", optional = true }
[target.'cfg(windows)'.dependencies]
win = { path = "../win" }
[target.'cfg(target_os = "linux")'.dependencies]
linux = { path = "../linux" }
[target.'cfg(target_os = "macos")'.dependencies]
macos = { path = "../macos" }
"#,
    );
    fs::write(&manifest, contents).unwrap();
    let run = |flags: &[&str]| {
        let mut cmd = depcheck();
        cmd.args(["depcheck", "--manifest-path"])
            .arg(&manifest)
            .args(["--offline", "--no-advisories", "--json", "--threshold", "0"])
            .args(flags);
        cmd
    };
    let names = |flags: &[&str]| {
        let result = run(flags).assert().success();
        let json: serde_json::Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
        let mut names: Vec<_> = json["findings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["name"].as_str().unwrap().to_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(&[]), ["base", "linux", "macos", "win"]);
    assert_eq!(names(&["--no-default-features"]), ["linux", "macos", "win"]);
    assert_eq!(
        names(&["--all-features"]),
        ["base", "extra", "linux", "macos", "win"]
    );
    assert_eq!(
        names(&[
            "--no-default-features",
            "-F",
            "extras",
            "--target",
            "x86_64-unknown-linux-gnu"
        ]),
        ["extra", "linux"]
    );
    assert_eq!(
        names(&["--target", "x86_64-pc-windows-msvc", "--frozen"]),
        ["base", "win"]
    );
    assert_eq!(
        names(&[
            "--target",
            "x86_64-unknown-linux-gnu",
            "--target",
            "x86_64-pc-windows-msvc",
        ]),
        ["base", "linux", "win"]
    );
    run(&["--target", "bogus-triple"])
        .assert()
        .code(4)
        .stderr(predicate::str::contains(
            "could not find specification for target",
        ));
    run(&["--features", "missing"]).assert().code(4);
    run(&["explain", "extra", "--features", "extras"])
        .assert()
        .success();
    run(&[
        "explain",
        "win",
        "--target",
        "x86_64-unknown-linux-gnu",
        "--target",
        "x86_64-pc-windows-msvc",
    ])
    .assert()
    .success();
    run(&[
        "explain",
        "macos",
        "--target",
        "x86_64-unknown-linux-gnu",
        "--target",
        "x86_64-pc-windows-msvc",
    ])
    .assert()
    .code(2);
}

#[test]
fn analysis_scope_limits_workspace_roots_and_explain_paths() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let manifest = root.join("workspace/Cargo.toml");
    for (name, deps) in [
        ("workspace/app", "corelib = { path = '../corelib' }"),
        ("workspace/corelib", "shared = { path = '../../shared' }"),
        (
            "workspace/tools",
            "shared = { path = '../../shared' }\nhelper = { path = '../../helper' }",
        ),
        ("shared", ""),
        ("helper", ""),
    ] {
        let path = root.join(name);
        fs::create_dir_all(path.join("src")).unwrap();
        fs::write(path.join("src/lib.rs"), "").unwrap();
        let package = path.file_name().unwrap().to_str().unwrap();
        fs::write(path.join("Cargo.toml"), format!(
            "[package]\nname = '{package}'\nversion = '0.1.0'\nedition = '2021'\n[dependencies]\n{deps}\n"
        )).unwrap();
    }
    fs::write(
        &manifest,
        "[workspace]\nmembers = ['app', 'corelib', 'tools']\nresolver = '2'\n",
    )
    .unwrap();
    let run = |flags: &[&str]| {
        let mut cmd = depcheck();
        cmd.args(["depcheck", "--manifest-path"])
            .arg(&manifest)
            .args(["--offline", "--no-advisories", "--json", "--threshold", "0"])
            .args(flags);
        cmd
    };
    let report = |flags: &[&str]| -> serde_json::Value {
        let result = run(flags).assert().success();
        serde_json::from_slice(&result.get_output().stdout).unwrap()
    };
    let app = report(&["-p", "app"]);
    assert_eq!(app["summary"]["total"], 1);
    assert_eq!(app["findings"][0]["name"], "shared");
    assert_eq!(app["findings"][0]["is_direct"], false);
    assert_eq!(report(&["-p", "app", "-p", "tools"])["summary"]["total"], 2);
    let explanation = report(&["explain", "shared", "--package", "app"]);
    let paths = explanation["paths"].as_array().unwrap();
    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0][0]["name"], "app");
    assert_eq!(paths[0][1]["name"], "corelib");
    run(&["-p", "shared"])
        .assert()
        .code(4)
        .stderr(predicate::str::contains(
            "no workspace member named `shared`",
        ));
}

#[test]
fn analysis_scope_rejects_partial_upgrade_verification() {
    for flag in [
        "--features=extras",
        "--all-features",
        "--no-default-features",
        "--target=wasm32-unknown-unknown",
        "--package=app",
    ] {
        depcheck()
            .args(["depcheck", "upgrade", "--compatible", flag])
            .assert()
            .code(2)
            .stderr(predicate::str::contains("cannot be used"));
    }
    depcheck()
        .args([
            "depcheck",
            "upgrade",
            "--compatible",
            "--target",
            "x86_64-unknown-linux-gnu",
            "--target",
            "x86_64-pc-windows-msvc",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--target cannot be used"));
}

#[test]
fn upgrade_requires_explicit_compatible_mode() {
    depcheck()
        .args(["depcheck", "upgrade"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--compatible"));
}

#[test]
fn upgrade_rejects_lockfile_guards_before_analysis() {
    for flag in ["--locked", "--frozen", "--offline"] {
        depcheck()
            .args([
                "depcheck",
                "upgrade",
                "--compatible",
                flag,
                "--manifest-path",
                NO_DEPS_MANIFEST,
            ])
            .assert()
            .code(2)
            .stderr(predicate::str::contains("cannot be used"));
    }
}

#[test]
fn upgrade_rejects_the_baseline_flags_instead_of_ignoring_them() {
    // `upgrade` reports no findings, so it has nothing to mark new or known.
    // Accepting these silently would drop a flag the user passed deliberately.
    for args in [
        vec!["--baseline", "baseline.json"],
        vec!["--write-baseline", "baseline.json"],
    ] {
        depcheck()
            .args(["depcheck", "upgrade", "--compatible"])
            .args(args)
            .assert()
            .code(2)
            .stderr(predicate::str::contains("cannot be used"));
    }
}

#[test]
fn upgrade_rejects_machine_readable_formats() {
    for args in [
        vec!["--json"],
        vec!["--format", "sarif"],
        vec!["--format", "json"],
        vec!["--format", "markdown"],
    ] {
        depcheck()
            .args(["depcheck", "upgrade", "--compatible"])
            .args(args)
            .assert()
            .code(2)
            .stderr(predicate::str::contains("cannot be used"));
    }
}

#[test]
fn upgrade_refuses_stale_and_missing_lockfiles_without_writing() {
    for dry_run in [true, false] {
        let root = copy_no_deps_fixture();
        let manifest = root.join("Cargo.toml");
        let lock = root.join("Cargo.lock");
        let original = fs::read(&lock).unwrap();
        fs::write(
            &manifest,
            fs::read_to_string(&manifest)
                .unwrap()
                .replace("0.1.0", "0.2.0"),
        )
        .unwrap();
        for missing in [false, true] {
            if missing {
                fs::remove_file(&lock).unwrap();
            }
            let mut cmd = depcheck();
            cmd.current_dir(&root)
                .args(["depcheck", "upgrade", "--compatible", "--no-advisories"]);
            if dry_run {
                cmd.arg("--dry-run");
            }
            cmd.assert()
                .failure()
                .stderr(predicate::str::contains("--locked"));
            if missing {
                assert!(!lock.exists());
            } else {
                assert_eq!(fs::read(&lock).unwrap(), original);
            }
            assert!(!root.join("Cargo.lock.cargo-depcheck.bak").exists());
        }
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn upgrade_detects_interrupted_transaction_even_without_candidates() {
    let root = copy_no_deps_fixture();
    let backup = root.join("Cargo.lock.cargo-depcheck.bak");
    fs::write(&backup, b"previous").unwrap();
    depcheck()
        .current_dir(&root)
        .args(["depcheck", "upgrade", "--compatible", "--no-advisories"])
        .assert()
        .code(6)
        .stderr(predicate::str::contains("upgrade backup exists"));
    assert_eq!(fs::read(backup).unwrap(), b"previous");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn upgrade_dry_run_leaves_lockfile_unchanged() {
    let root = copy_no_deps_fixture();
    let lockfile = root.join("Cargo.lock");
    let before = fs::read(&lockfile).unwrap();
    depcheck()
        .args([
            "depcheck",
            "upgrade",
            "--compatible",
            "--dry-run",
            "--no-advisories",
            "--manifest-path",
        ])
        .arg(root.join("Cargo.toml"))
        .assert()
        .success()
        .stdout(predicate::str::contains("No compatible lockfile upgrades"));
    assert_eq!(fs::read(&lockfile).unwrap(), before);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn path_dependencies_are_not_applicable_not_unknown() {
    let assert = depcheck()
        .args([
            "depcheck",
            "--manifest-path",
            PATH_CHAIN_MANIFEST,
            "--no-advisories",
            "--json",
        ])
        .assert()
        .success();
    let report: serde_json::Value =
        serde_json::from_slice(&assert.get_output().stdout).expect("valid JSON report");

    assert_eq!(report["schema_version"], 5);
    assert_eq!(report["summary"]["total"], 2);
    assert_eq!(report["summary"]["not_applicable"], 2);
    assert_eq!(report["summary"]["unknown"], 0);
    assert_eq!(report["summary"]["healthy"], 0);
}

#[test]
fn repeated_ignore_counts_once() {
    let assert = depcheck()
        .args([
            "depcheck",
            "--manifest-path",
            PATH_CHAIN_MANIFEST,
            "--no-advisories",
            "--threshold",
            "0",
            "--json",
            "--ignore",
            "chain-mid",
            "--ignore",
            "chain-mid",
        ])
        .assert()
        .success();
    let report: serde_json::Value =
        serde_json::from_slice(&assert.get_output().stdout).expect("valid JSON report");

    assert_eq!(report["summary"]["total"], 2);
    assert_eq!(report["summary"]["ignored"], 1);
    let findings = report["findings"].as_array().expect("findings array");
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["name"], "chain-leaf");
}

#[test]
fn flag_overrides_env_which_overrides_cargo_toml_threshold() {
    let root = copy_no_deps_fixture();
    let manifest = root.join("Cargo.toml");
    let mut contents = fs::read_to_string(&manifest).unwrap();
    contents.push_str("\n[package.metadata.depcheck]\nthreshold = 90\n");
    fs::write(&manifest, contents).unwrap();

    let run_threshold = |env_val: Option<&str>, flag_val: Option<&str>| -> f64 {
        let mut cmd = depcheck();
        cmd.env_remove("CARGO_DEPCHECK_THRESHOLD")
            .env_remove("CARGO_DEPCHECK_FAIL_ON");
        if let Some(val) = env_val {
            cmd.env("CARGO_DEPCHECK_THRESHOLD", val);
        }
        cmd.args(["depcheck", "--json", "--no-advisories", "--manifest-path"])
            .arg(&manifest);
        if let Some(val) = flag_val {
            cmd.args(["--threshold", val]);
        }
        let assert = cmd.assert().success();
        let report: serde_json::Value =
            serde_json::from_slice(&assert.get_output().stdout).expect("valid JSON report");
        report["summary"]["threshold"]
            .as_f64()
            .expect("summary.threshold must be numeric")
    };

    assert_eq!(run_threshold(None, None), 90.0);
    assert_eq!(run_threshold(Some("50"), None), 50.0);
    assert_eq!(run_threshold(Some("50"), Some("20")), 20.0);

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn sarif_output_from_cli_is_valid_and_keeps_progress_on_stderr() {
    let lockfile = fs::read_to_string("tests/fixtures/chain/Cargo.lock").unwrap();
    let package_line = |crate_name: &str| -> u64 {
        let target = format!("name = \"{crate_name}\"");
        let mut block_start = None;
        for (idx, line) in lockfile.lines().enumerate() {
            if line.trim() == "[[package]]" {
                block_start = Some((idx + 1) as u64);
            } else if line.trim() == target {
                if let Some(start) = block_start {
                    return start;
                }
            }
        }
        panic!("could not find [[package]] block for {crate_name} in chain Cargo.lock");
    };

    let assert = depcheck()
        .args([
            "depcheck",
            "--manifest-path",
            PATH_CHAIN_MANIFEST,
            "--offline",
            "--no-advisories",
            "--threshold",
            "0",
            "--format",
            "sarif",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let stderr = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("Analyzing"),
        "expected progress message on stderr, got: {stderr:?}"
    );
    assert!(
        !stdout.contains("Analyzing"),
        "progress message leaked onto stdout: {stdout:?}"
    );

    let log: serde_json::Value = serde_json::from_str(&stdout).expect("valid SARIF JSON on stdout");
    assert_eq!(log["version"], "2.1.0");

    let results = log["runs"][0]["results"]
        .as_array()
        .expect("runs[0].results must be an array");
    for expected in ["chain-mid", "chain-leaf"] {
        let result = results
            .iter()
            .find(|r| r["ruleId"] == expected)
            .unwrap_or_else(|| panic!("missing SARIF result for {expected}: {log}"));
        let location = &result["locations"][0]["physicalLocation"];
        let uri = location["artifactLocation"]["uri"]
            .as_str()
            .expect("artifactLocation.uri must be a string");
        assert!(
            uri.ends_with("Cargo.lock"),
            "expected {expected} location URI to end with Cargo.lock, got {uri:?}"
        );
        let start_line = location["region"]["startLine"]
            .as_u64()
            .expect("region.startLine must be an integer");
        assert_eq!(
            start_line,
            package_line(expected),
            "unexpected startLine for {expected}"
        );
    }
}

/// A fixture pinning one real crates.io dependency (`libc`), with a
/// committed lockfile, so its resolved version never changes underfoot.
/// Unlike every other test here, the tests below need the crate's source
/// already present in the local cargo cache before the proxy is broken —
/// `cargo metadata` itself needs that to resolve the graph at all, which is
/// a Cargo behavior, not something this tool controls. `warm_up_cache()`
/// isolates that one real-network dependency into an explicit, documented
/// step; the actual behavior under test (a broken registry connection)
/// still needs no network once the cache is warm.
const ONE_REGISTRY_DEP_MANIFEST: &str = "tests/fixtures/one-registry-dep/Cargo.toml";

fn warm_up_cache() {
    std::process::Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--manifest-path",
            ONE_REGISTRY_DEP_MANIFEST,
            "--format-version",
            "1",
        ])
        .output()
        .expect("warm-up `cargo metadata` failed to even run");
}

/// `--no-fetch` means "use the cached advisory DB, no git pull" — it
/// requires that cache to already exist, and errors otherwise (see
/// `advisories::load_cached`). On a fresh machine or CI runner with no
/// `~/.cargo/advisory-db`, every test below that passes `--no-fetch`
/// without this warm-up first fails outright, not just runs slower — this
/// isolates that one real-network dependency the same way `warm_up_cache`
/// does for the registry side.
fn warm_up_advisory_db() {
    static WARM: std::sync::Once = std::sync::Once::new();
    WARM.call_once(|| {
        depcheck()
            .args(["depcheck", "--manifest-path", NO_DEPS_MANIFEST])
            .assert()
            .success();
    });
}

#[test]
fn degraded_registry_exits_three() {
    warm_up_cache();
    warm_up_advisory_db();
    depcheck()
        .env("HTTPS_PROXY", "http://127.0.0.1:9")
        .env("ALL_PROXY", "http://127.0.0.1:9")
        .env("CARGO_DEPCHECK_TEST_BATCH_TIMEOUT_MS", "3000")
        .args([
            "depcheck",
            "--manifest-path",
            ONE_REGISTRY_DEP_MANIFEST,
            "--no-fetch",
        ])
        .timeout(std::time::Duration::from_secs(15))
        .assert()
        .code(3);
}

#[test]
fn degraded_registry_with_allow_incomplete_exits_zero() {
    warm_up_cache();
    warm_up_advisory_db();
    depcheck()
        .env("HTTPS_PROXY", "http://127.0.0.1:9")
        .env("ALL_PROXY", "http://127.0.0.1:9")
        .env("CARGO_DEPCHECK_TEST_BATCH_TIMEOUT_MS", "3000")
        .args([
            "depcheck",
            "--manifest-path",
            ONE_REGISTRY_DEP_MANIFEST,
            "--no-fetch",
            "--allow-incomplete",
            "--quiet",
        ])
        .timeout(std::time::Duration::from_secs(15))
        .assert()
        .success()
        .stdout(predicate::str::contains("INCOMPLETE"));
}

const YANKED_DEP_MANIFEST: &str = "tests/fixtures/yanked-dep/Cargo.toml";

#[test]
fn frozen_baseline_keeps_hidden_warnings_and_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let baseline = dir.path().join("baseline.json");
    let warm = std::process::Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--locked",
            "--manifest-path",
            YANKED_DEP_MANIFEST,
            "--format-version",
            "1",
        ])
        .output()
        .unwrap();
    assert!(
        warm.status.success(),
        "{}",
        String::from_utf8_lossy(&warm.stderr)
    );
    let scan = || {
        let mut cmd = depcheck();
        cmd.env("HTTPS_PROXY", "http://127.0.0.1:9")
            .env("ALL_PROXY", "http://127.0.0.1:9")
            .env("CARGO_DEPCHECK_TEST_BATCH_TIMEOUT_MS", "1")
            .args([
                "depcheck",
                "--manifest-path",
                YANKED_DEP_MANIFEST,
                "--no-advisories",
                "--frozen",
                "--threshold",
                "100",
                "--json",
            ]);
        cmd
    };
    let output = scan()
        .arg("--write-baseline")
        .arg(&baseline)
        .assert()
        .success();
    let displayed: serde_json::Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
    assert_eq!(displayed["findings"], serde_json::json!([]));
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&baseline).unwrap()).unwrap();
    assert_eq!(saved["findings"][0]["name"], "libc");
    scan().args(["--fail-on", "warn"]).assert().code(1);
    scan()
        .args(["--fail-on", "warn", "--baseline"])
        .arg(&baseline)
        .assert()
        .success();
}

#[test]
fn incomplete_scan_never_overwrites_a_baseline() {
    warm_up_cache();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("baseline.json");
    fs::write(&path, b"previous").unwrap();
    depcheck()
        .env("HTTPS_PROXY", "http://127.0.0.1:9")
        .env("ALL_PROXY", "http://127.0.0.1:9")
        .env("CARGO_DEPCHECK_TEST_BATCH_TIMEOUT_MS", "1")
        .args([
            "depcheck",
            "--manifest-path",
            ONE_REGISTRY_DEP_MANIFEST,
            "--no-advisories",
            "--allow-incomplete",
            "--write-baseline",
        ])
        .arg(&path)
        .assert()
        .code(3)
        .stderr(predicate::str::contains("refusing to write a baseline"));
    assert_eq!(fs::read(path).unwrap(), b"previous");
}

#[test]
fn yanked_version_is_detected_and_scored() {
    warm_up_advisory_db();
    let assert = depcheck()
        .args([
            "depcheck",
            "--manifest-path",
            YANKED_DEP_MANIFEST,
            "--no-fetch",
            "--threshold",
            "0",
            "--json",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let report: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON report");
    let libc = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "libc")
        .unwrap_or_else(|| panic!("libc must appear as a finding: {report}"));

    assert_eq!(libc["version"], "0.2.63");
    assert!(
        libc["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r.as_str().unwrap().starts_with("yanked:")),
        "expected a yanked reason line, got: {libc}"
    );
    assert!(
        libc["components"]["security"].as_f64().unwrap() >= 40.0,
        "a yanked version should score at least the High-severity tier: {libc}"
    );
}

#[test]
fn high_display_threshold_does_not_bypass_fail_on() {
    warm_up_advisory_db();
    depcheck()
        .args([
            "depcheck",
            "--manifest-path",
            YANKED_DEP_MANIFEST,
            "--no-fetch",
            "--threshold",
            "100",
            "--fail-on",
            "warn",
        ])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("1 warning"))
        .stdout(predicate::str::contains("No dependencies scored"));
}

#[test]
fn completions_emits_a_nonempty_script_for_every_supported_shell() {
    for shell in ["bash", "elvish", "fish", "powershell", "zsh"] {
        let assert = depcheck()
            .args(["depcheck", "completions", shell])
            .assert()
            .success();
        let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
        assert!(
            stdout.contains("cargo-depcheck"),
            "{shell} completion script should reference the binary name: {stdout}"
        );
        assert!(
            stdout.contains("upgrade"),
            "{shell} completion script should include the upgrade command"
        );
    }
}

#[test]
fn completions_is_hidden_from_help() {
    depcheck()
        .args(["depcheck", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("completions").not());
}

#[test]
fn mangen_emits_roff_with_the_binary_name() {
    depcheck()
        .args(["depcheck", "mangen"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with(".ie"))
        .stdout(predicate::str::contains("cargo\\-depcheck"))
        .stdout(predicate::str::contains("upgrade"));
}

#[test]
fn security_gate_requires_advisories() {
    depcheck()
        .args([
            "depcheck",
            "--fail-on-security",
            "critical",
            "--no-advisories",
            "--manifest-path",
            NO_DEPS_MANIFEST,
        ])
        .assert()
        .code(2);
}

#[test]
fn missing_manifest_is_an_operational_failure() {
    let dir = tempfile::tempdir().unwrap();
    depcheck()
        .args(["depcheck", "--no-advisories", "--manifest-path"])
        .arg(dir.path().join("missing.toml"))
        .assert()
        .code(4)
        .stderr(predicate::str::contains("cargo metadata"));
}
