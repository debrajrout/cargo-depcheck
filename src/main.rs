use anyhow::{Context, Result};
use clap::{CommandFactory, Parser};
use jiff::Timestamp;

mod advisories;
mod analyze;
mod baseline;
mod cli;
mod config;
mod explain;
mod graph;
mod markdown;
mod registry;
mod report;
mod sarif;
mod score;
mod storage;
mod upgrade;

#[tokio::main]
async fn main() -> std::process::ExitCode {
    match run().await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            let kind = error
                .downcast_ref::<Failure>()
                .copied()
                .unwrap_or(Failure::Analysis);
            eprintln!("error: {error:#}");
            std::process::ExitCode::from(kind as u8)
        }
    }
}

#[derive(Clone, Copy, Debug)]
#[repr(u8)]
pub(crate) enum Failure {
    Analysis = 4,
    Upgrade = 5,
    Recovery = 6,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Analysis => "analysis failed",
            Self::Upgrade => "upgrade failed",
            Self::Recovery => "lockfile recovery required",
        })
    }
}

async fn run() -> Result<()> {
    let cli::Cargo {
        cmd: cli::CargoCommand::Depcheck(mut args),
    } = cli::Cargo::parse();

    // Cargo's --frozen also applies to our own registry and RustSec clients.
    args.offline |= args.frozen;

    if let Some(command) = args.utility.take() {
        return match command {
            cli::UtilityCommand::Explain {
                crate_name,
                max_paths,
            } => {
                resolve_color(args.color);
                explain::run(&args, &crate_name, max_paths.get()).await
            }
            cli::UtilityCommand::Upgrade {
                compatible,
                dry_run,
                no_verify,
            } => {
                resolve_color(args.color);
                let upgrade_args = cli::UpgradeArgs {
                    compatible,
                    dry_run,
                    no_verify,
                };
                upgrade::run(args, &upgrade_args).await
            }
            utility => run_utility_command(utility),
        };
    }

    resolve_color(args.color);
    let format = match args.output_format() {
        Ok(format) => format,
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(2);
        }
    };
    let machine_readable = format.is_machine_readable();
    validate_baseline_flags(&args);

    // Baseline comparison, before any rendering: the gate counts have to be
    // computed over the whole analyzed set, while the marks the reports show
    // belong on the displayed subset.
    let baseline = args
        .baseline
        .as_deref()
        .map(|path| match baseline::load(path) {
            Ok(loaded) => loaded,
            Err(err) => {
                eprintln!("error: {err:#}");
                std::process::exit(2);
            }
        });
    let now = Timestamp::now();
    let mut analysis = analyze::run(&args, machine_readable, now).await?;
    let delta = baseline.as_ref().map(|loaded| {
        baseline::warn_on_threshold_mismatch(loaded, analysis.threshold);

        let delta = baseline::diff(loaded, analysis.baseline_findings());
        baseline::apply(loaded, &mut analysis.visible_findings);
        delta
    });
    let baseline_line = baseline
        .as_ref()
        .zip(delta.as_ref())
        .map(|(loaded, delta)| baseline::summary_line(loaded, delta));

    let json_report = |findings: &[report::Finding]| {
        let project = report::JsonProject {
            name: analysis.metadata.root_package().map(|p| p.name.to_string()),
            manifest_path: analysis
                .metadata
                .root_package()
                .map(|p| p.manifest_path.to_string())
                .unwrap_or_else(|| {
                    analysis
                        .workspace_root
                        .join("Cargo.toml")
                        .display()
                        .to_string()
                }),
        };
        report::to_json(
            findings,
            &analysis.meta_map,
            now,
            &analysis.summary,
            analysis.threshold,
            report::JsonExtras {
                unchecked: &analysis.unchecked,
                duplicates: analysis.duplicates.clone(),
                ignored: analysis.ignored_with_reason.clone(),
                project,
                advisory_db_age_seconds: analysis
                    .db
                    .as_ref()
                    .and_then(|db| advisories::age_seconds(db, now)),
                advisory_db_commit: analysis.db.as_ref().and_then(advisories::commit_hash),
            },
        )
    };

    // Written before this run's own exit code is applied, so a gating run that
    // fails still leaves the baseline it was asked to record.
    let incomplete_baseline = analysis.degraded && args.write_baseline.is_some();
    if incomplete_baseline {
        eprintln!("error: refusing to write a baseline from incomplete data");
    } else if let Some(path) = args.write_baseline.as_deref() {
        let findings: Vec<_> = analysis.baseline_findings().cloned().collect();
        let text = report::render_json(&json_report(&findings))?;
        storage::replace(path, format!("{text}\n").as_bytes())
            .with_context(|| format!("failed to write the baseline to {}", path.display()))?;
        status_print(
            machine_readable,
            args.quiet,
            format!(
                "  wrote baseline with {} {} to {}",
                findings.len(),
                plural(findings.len(), "finding", "findings"),
                path.display()
            ),
        );
    }

    match format {
        cli::OutputFormat::Json => {
            write_report(&format!(
                "{}\n",
                report::render_json(&json_report(&analysis.visible_findings))?
            ))?;
        }
        cli::OutputFormat::Markdown => {
            let project = analysis.metadata.root_package().map(|p| p.name.to_string());
            write_report(&markdown::render(&markdown::MarkdownReport {
                findings: &analysis.visible_findings,
                meta_map: &analysis.meta_map,
                now,
                summary: &analysis.summary,
                threshold: analysis.threshold,
                duplicates: &analysis.duplicates,
                project: project.as_deref(),
                baseline: baseline_line.clone(),
            }))?;
        }
        cli::OutputFormat::Sarif => {
            let lockfile_path = analysis.workspace_root.join("Cargo.lock");
            let sarif_log = sarif::build(
                &analysis.visible_findings,
                &analysis.meta_map,
                now,
                &lockfile_path,
            );
            write_report(&format!("{}\n", sarif::render(&sarif_log)?))?;
        }
        cli::OutputFormat::Human => {
            if let Some(line) = &baseline_line {
                status_print(machine_readable, args.quiet, format!("  {line}\n"));
            }
            report::render(
                &analysis.visible_findings,
                &analysis.meta_map,
                now,
                &analysis.summary,
                args.quiet,
                analysis.threshold,
                &analysis.duplicates,
            )?;
        }
    }

    // With a baseline in play, the gate looks only at what is new since it —
    // the inherited backlog is still reported, but it can't fail a build
    // nobody made worse.
    let (critical, warnings) = match &delta {
        Some(delta) => (delta.new_critical, delta.new_warnings),
        None => (analysis.summary.critical, analysis.summary.warnings),
    };
    let code = exit_code(
        analysis.degraded,
        args.allow_incomplete && !incomplete_baseline,
        analysis.fail_on,
        critical,
        warnings,
    );
    if code == 0
        && analysis.fail_on_security.is_some_and(|minimum| {
            analysis.baseline_findings().any(|f| {
                if baseline
                    .as_ref()
                    .is_some_and(|b| b.classify(f) == baseline::BaselineState::Known)
                {
                    return false;
                }
                f.advisories.iter().any(|a| {
                    let hit = a.metadata.informational.is_none()
                        && advisories::meets_policy(a.severity(), minimum);
                    if hit {
                        eprintln!(
                            "security policy failed for {} {} ({})",
                            f.node.name,
                            f.node.version,
                            a.id()
                        );
                    }
                    hit
                })
            })
        })
    {
        std::process::exit(1);
    }
    if code != 0 {
        std::process::exit(code);
    }
    Ok(())
}

/// `--top` truncates the report, and a truncated report is a corrupt
/// baseline: every finding it dropped would come back as "new" on the next
/// run, silently inverting what the baseline is for. Rejected up front rather
/// than written and regretted later.
fn validate_baseline_flags(args: &cli::Args) {
    if args.write_baseline.is_some() && args.top.is_some() {
        eprintln!(
            "error: --top cannot be used with --write-baseline: a baseline must record every \
             finding, or the ones it omits are reported as new next run"
        );
        std::process::exit(2);
    }
    let Some(write) = args.write_baseline.as_deref() else {
        return;
    };
    // Check the name even for missing files, before metadata can create a
    // workspace lockfile. A member manifest may be far below its root.
    let protected = |path: &std::path::Path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| {
                let name = name.trim_end_matches(['.', ' ']);
                ["Cargo.toml", "Cargo.lock", "Cargo.lock.cargo-depcheck.bak"]
                    .iter()
                    .any(|reserved| name.eq_ignore_ascii_case(reserved))
            })
    };
    if protected(write) || write.canonicalize().is_ok_and(|path| protected(&path)) {
        eprintln!(
            "error: --write-baseline cannot replace a Cargo file or recovery backup: {}",
            write.display()
        );
        std::process::exit(2);
    }
    if let Some(read) = args.baseline.as_deref() {
        // Compare file identity as well as spelling (relative paths, directory
        // symlinks, hard links). A new output has no identity yet.
        if read == write || same_file::is_same_file(read, write).unwrap_or(false) {
            eprintln!(
                "error: --baseline and --write-baseline both point at {}",
                read.display()
            );
            std::process::exit(2);
        }
    }
}

fn exit_code(
    degraded: bool,
    allow_incomplete: bool,
    fail_on: cli::FailOn,
    critical: usize,
    warnings: usize,
) -> i32 {
    if degraded && !allow_incomplete {
        return 3;
    }
    let triggered = match fail_on {
        cli::FailOn::None => false,
        cli::FailOn::Warn => critical > 0 || warnings > 0,
        cli::FailOn::Critical => critical > 0,
    };
    i32::from(triggered)
}

pub(crate) fn status_print(machine_readable: bool, quiet: bool, message: impl std::fmt::Display) {
    if quiet {
        return;
    }
    // Progress is best-effort: a reader that closed the pipe early (or any
    // other write failure) must not take the scan down with it, and
    // `println!` would panic on exactly that.
    use std::io::Write as _;
    if machine_readable {
        let _ = writeln!(std::io::stderr().lock(), "{message}");
    } else {
        let _ = writeln!(std::io::stdout().lock(), "{message}");
    }
}

/// Writes a finished report to stdout.
///
/// A closed pipe — `| head`, a pager quit early — ends the output quietly:
/// the reader got what it asked for, so this is not an error, and the exit
/// code still comes from the scan and `--fail-on`. Any other write failure
/// (a full disk, say) is a real error and is reported as one.
pub(crate) fn write_report(text: &str) -> Result<()> {
    write_report_to(&mut std::io::stdout().lock(), text)
}

fn write_report_to(writer: &mut impl std::io::Write, text: &str) -> Result<()> {
    match writer
        .write_all(text.as_bytes())
        .and_then(|()| writer.flush())
    {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        Err(err) => Err(err).context("failed to write the report"),
    }
}

fn resolve_color(choice: cli::ColorChoice) {
    match choice {
        cli::ColorChoice::Always => {
            colored::control::set_override(true);
            return;
        }
        cli::ColorChoice::Never => {
            colored::control::set_override(false);
            return;
        }
        cli::ColorChoice::Auto => {}
    }

    if std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()) {
        colored::control::set_override(false);
        return;
    }
    if std::env::var_os("CLICOLOR_FORCE").is_some_and(|v| !v.is_empty()) {
        colored::control::set_override(true);
        return;
    }
    if std::env::var_os("TERM").is_none() {
        colored::control::set_override(false);
        return;
    }
    if std::env::var_os("CLICOLOR").is_some_and(|v| v == "0") {
        colored::control::set_override(false);
    }
}

pub(crate) fn plural(count: usize, one: &'static str, many: &'static str) -> &'static str {
    if count == 1 {
        one
    } else {
        many
    }
}

pub(crate) fn manifest_display(path: Option<&std::path::Path>) -> String {
    path.map(|p| p.display().to_string())
        .unwrap_or_else(|| "current project".to_string())
}

const UTILITY_BIN_NAME: &str = "cargo-depcheck";

fn run_utility_command(utility: cli::UtilityCommand) -> Result<()> {
    match utility {
        cli::UtilityCommand::Upgrade { .. } | cli::UtilityCommand::Explain { .. } => {
            unreachable!("upgrade and explain are handled asynchronously before utility dispatch")
        }
        cli::UtilityCommand::Completions { shell } => {
            let mut cmd = cli::Args::command().name(UTILITY_BIN_NAME);
            clap_complete::generate(shell, &mut cmd, UTILITY_BIN_NAME, &mut std::io::stdout());
        }
        cli::UtilityCommand::Mangen => {
            let cmd = cli::Args::command().name(UTILITY_BIN_NAME);
            clap_mangen::Man::new(cmd)
                .render(&mut std::io::stdout())
                .context("failed to render man page")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FailingWriter(std::io::ErrorKind);

    impl std::io::Write for FailingWriter {
        fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::from(self.0))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn broken_pipe_ends_the_report_quietly() {
        let mut writer = FailingWriter(std::io::ErrorKind::BrokenPipe);
        assert!(write_report_to(&mut writer, "report\n").is_ok());
    }

    #[test]
    fn other_write_errors_are_still_errors() {
        let mut writer = FailingWriter(std::io::ErrorKind::StorageFull);
        let err = write_report_to(&mut writer, "report\n").unwrap_err();
        assert!(format!("{err:#}").contains("failed to write the report"));
    }

    #[test]
    fn report_is_written_in_full() {
        let mut writer = Vec::new();
        write_report_to(&mut writer, "report\n").unwrap();
        assert_eq!(writer, b"report\n");
    }

    #[test]
    fn clean_run_exits_zero() {
        assert_eq!(exit_code(false, false, cli::FailOn::Critical, 0, 0), 0);
    }

    #[test]
    fn fail_on_none_never_fails_on_findings() {
        assert_eq!(exit_code(false, false, cli::FailOn::None, 5, 5), 0);
    }

    #[test]
    fn fail_on_critical_ignores_warnings() {
        assert_eq!(exit_code(false, false, cli::FailOn::Critical, 0, 3), 0);
        assert_eq!(exit_code(false, false, cli::FailOn::Critical, 1, 0), 1);
    }

    #[test]
    fn fail_on_warn_triggers_on_either() {
        assert_eq!(exit_code(false, false, cli::FailOn::Warn, 0, 0), 0);
        assert_eq!(exit_code(false, false, cli::FailOn::Warn, 0, 1), 1);
        assert_eq!(exit_code(false, false, cli::FailOn::Warn, 1, 0), 1);
    }

    #[test]
    fn degraded_run_exits_three_regardless_of_fail_on() {
        assert_eq!(exit_code(true, false, cli::FailOn::None, 0, 0), 3);
        assert_eq!(exit_code(true, false, cli::FailOn::Critical, 0, 0), 3);
    }

    #[test]
    fn allow_incomplete_overrides_the_degraded_exit() {
        assert_eq!(exit_code(true, true, cli::FailOn::None, 0, 0), 0);
    }

    #[test]
    fn allow_incomplete_does_not_suppress_a_real_finding_failure() {
        assert_eq!(exit_code(true, true, cli::FailOn::Critical, 1, 0), 1);
    }
}
