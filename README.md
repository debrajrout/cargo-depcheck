# cargo-depcheck

[![CI](https://github.com/debrajrout/cargo-depcheck/actions/workflows/ci.yml/badge.svg)](https://github.com/debrajrout/cargo-depcheck/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/cargo-depcheck.svg)](https://crates.io/crates/cargo-depcheck)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![MSRV: 1.91](https://img.shields.io/badge/rustc-1.91%2B-orange.svg)](https://releases.rs/docs/1.91.0/)

[Quick start](https://debrajrout.github.io/cargo-depcheck/quickstart/) · [CLI reference](https://debrajrout.github.io/cargo-depcheck/commands/) · [Releases](https://github.com/debrajrout/cargo-depcheck/releases) · [Support](SUPPORT.md) · [Roadmap](ROADMAP.md) · [FAQ](FAQ.md)

**Your dependency tree has 300 crates. You have time for three.**

`cargo-depcheck` is a dependency-health report for Rust projects. It combines
RustSec advisories, version lag, maintenance activity, and dependency-graph
impact into one ranked list.

`cargo audit` answers “is this vulnerable?” and `cargo outdated` answers “is
this old?”. `cargo depcheck` answers the follow-up question:

> Which dependency deserves attention first?

**Want to contribute?** [Try a three-crate example](https://github.com/debrajrout/cargo-depcheck/wiki/Try-cargo-depcheck) · [Find an unassigned first issue](https://github.com/debrajrout/cargo-depcheck/issues?q=is%3Aissue+is%3Aopen+no%3Aassignee+label%3A%22good%20first%20issue%22) · [Contributor wiki](https://github.com/debrajrout/cargo-depcheck/wiki)

<img src="https://raw.githubusercontent.com/debrajrout/cargo-depcheck/main/docs/assets/demo-report.svg" alt="cargo-depcheck ranking the three highest-scoring dependencies in its own dependency graph" width="820">

**[Documentation](https://debrajrout.github.io/cargo-depcheck/)** ·
[How scoring works](https://debrajrout.github.io/cargo-depcheck/scoring.html) ·
[Compared to cargo-audit, cargo-outdated, and cargo-deny](https://debrajrout.github.io/cargo-depcheck/vs-cargo-audit.html)

## Quick start

The [public guide](https://debrajrout.github.io/cargo-depcheck/) covers the released CLI. This README follows development. Check the [unreleased changes](CHANGELOG.md#unreleased) and `cargo depcheck --help` before using newer flags in CI.

```sh
cargo install cargo-depcheck
cd your-rust-project
cargo depcheck
```

If you use [cargo-binstall](https://github.com/cargo-bins/cargo-binstall), `cargo binstall cargo-depcheck` installs a prebuilt binary instead of building from source.

The first run downloads registry metadata and the RustSec advisory database.
Later runs reuse Cargo's caches.

### Verify a prebuilt download

Each release archive has a matching `.sha256` file. Download both into the same folder and check the archive before extracting it. Both files come from the same release, so this catches a damaged or incomplete download but does not prove who built it.

```bash
# Linux
sha256sum -c cargo-depcheck-v0.4.0-x86_64-unknown-linux-musl.sha256

# macOS
shasum -a 256 -c cargo-depcheck-v0.4.0-aarch64-apple-darwin.sha256
```

```powershell
# Windows (PowerShell): prints True when the download matches
$name = "cargo-depcheck-v0.4.0-x86_64-pc-windows-msvc"
$expected = (-split (Get-Content ".\$name.sha256"))[0]
(Get-FileHash ".\$name.zip" -Algorithm SHA256).Hash -eq $expected
```

Only extract the archive if the check reports `OK` (or the command prints `True`). If it does not, delete the download and fetch it again from the release page — do not run the binary.

## Reading the report

The report is a ranked list. Direct dependencies are **bold**, and every row
carries the score, a severity tag, and the reasons behind it:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│  WARN                                                                       │
├─────────────────────────────────────────────────────────────────────────────┤
│ wasi 0.11.1+wasi-snapshot-preview1        46.4 [W] ██████░░░░░░             │
│   3 breaking version(s) behind latest (0.11.1+wasi-snapshot-preview1 →      │
│        0.14.7+wasi-0.2.4)                                                   │
│   latest crate release published 342 days ago                               │
│   relied on by 25 crates in your graph, directly or transitively            │
└─────────────────────────────────────────────────────────────────────────────┘
```

The score is not a vulnerability severity score. It is a prioritization
score: a stale crate deep in the graph can rank above a stale leaf because
more of the project depends on it.

| Level | Score | Suggested response |
|---|---:|---|
| **CRITICAL** | > 70 | Investigate promptly |
| **WARN** | 40–70 | Plan an upgrade or document why it can wait |
| **NOTICE** | < 40 | Low-priority signal; hidden by default |

Direct dependencies are **bold**. Severity is never color-only — each row
also carries a `[C]` / `[W]` / `[N]` tag, so it stays readable in
grayscale, piped through a color stripper, or with `--color never`. Bold
identifies ownership; it does not add points to the score.

`notice` means “below the warning boundary”, not “broken”. Because even a
small amount of publish age produces a non-zero score, a mature project may
have many notices and few score-zero `healthy` crates. The default report
hides those notices so the actionable items remain short.

## Common workflows

```sh
cargo depcheck                          # the default report
cargo depcheck --top 5                  # only the five worst
cargo depcheck --threshold 30           # show lower-scoring issues too
cargo depcheck --threshold 0            # enumerate the complete checked graph
cargo depcheck --ignore libc            # hide a crate you've already triaged
cargo depcheck --quiet                  # summary counts only
cargo depcheck --json > report.json     # machine-readable
cargo depcheck --format markdown        # for a PR comment or job summary
cargo depcheck explain wasi             # why does this crate score that?
```

`--threshold` and `--top` control what is printed, not what CI evaluates. A
warning hidden by `--threshold 80` still makes `--fail-on warn` exit non-zero.
Summary buckets are also threshold-independent: `notice` means a non-zero
score below WARN, `healthy` means a checked score of zero, `unknown` means
registry metadata was unavailable, and path/git dependencies are
`not_applicable`.

### Read a JSON report in PowerShell

On Windows, pipe the JSON report into `ConvertFrom-Json` instead of installing `jq`. Save `$LASTEXITCODE` straight after the native command, before anything else can overwrite it:

```powershell
$json = cargo depcheck --json | Out-String
$exitCode = $LASTEXITCODE
$report = $json | ConvertFrom-Json
$report.summary.total
$report.findings | ForEach-Object { $_.name }
"Exit code: $exitCode"
```

When there are no findings, the `ForEach-Object` line prints nothing. `summary.total` still counts every dependency in the graph.

## Why did this crate score that?

`explain` shows the whole derivation — each signal against its cap with the
evidence behind it, the graph multiplier and the count it came from, and the
arithmetic that produces the total:

```sh
cargo depcheck explain wasi
```

<img src="https://raw.githubusercontent.com/debrajrout/cargo-depcheck/main/docs/assets/demo-explain.svg" alt="cargo depcheck explain showing wasi's score broken down by signal, the projected score after upgrading, and the dependency paths that pull it in" width="820">

Three things it answers that the ranked report can't:

- **Which of your own dependencies pulled this in.** A transitive finding is
  only actionable once you know the direct dependency behind it, so the paths
  are printed shortest-first, with `[build]` or `[dev]` marking the hop where
  a path crosses a build-script or dev-only edge. (`cargo tree -i wasi` shows
  the same relationships from Cargo's own view.)
- **Whether upgrading would actually help.** The crate is re-scored at each
  upgrade target — within its Cargo compatibility line, and at the latest
  stable — against the same advisory database, rather than assuming an upgrade
  only cancels version lag.
- **Why a crate you expected isn't listed.** Being below your threshold,
  suppressed by an ignore rule, or excluded as a dev/build dependency is
  stated outright.

Add `--format json` for the same breakdown as data. Use `--max-paths N` to
change the default limit of five paths. `N` must be a positive integer.
`explain` is a diagnostic: it never fails a build based on what it finds.

## Adopt CI on a project that already has findings

A project with an existing backlog fails `--fail-on warn` on day one, for
reasons nobody in this PR introduced. A baseline separates the two:

```sh
cargo depcheck --write-baseline depcheck-baseline.json   # once, then commit it
cargo depcheck --baseline depcheck-baseline.json --fail-on warn
```

The full report is still shown, with each finding marked `known` or `new`, and
only the new ones can fail the build. A finding is new if the baseline has no
entry for that crate **at that version**, if it carries an advisory the
baseline didn't, or if it has crossed into a higher severity.

Score drift alone never counts as new: maintenance points grow every day a
crate isn't republished, so matching on exact scores would report every
untouched dependency as new on the next run.

Use `--write-baseline` to save a JSON report that includes every warning and
critical finding, even when the display threshold hides them. Keep the same
threshold between runs to compare lower-scoring notices consistently.
Recreate older baselines if they omitted warnings. `--top` cannot be combined
with `--write-baseline`. Incomplete scans leave any existing baseline intact
and return exit code 3 when asked to write one, even with `--allow-incomplete`.

## Apply safe lockfile upgrades

After reviewing the report, ask Cargo to apply only upgrades that stay on
each resolved crate's current compatibility line:

```sh
cargo depcheck upgrade --compatible --dry-run
cargo depcheck upgrade --compatible
```

Both commands require an existing, up-to-date `Cargo.lock`. If Cargo reports a
missing or stale lockfile, resolve and review the changes separately before
retrying. A dry run validates each proposed update without writing the lockfile.
A real run takes the following steps.

1. Select compatible updates for visible, non-ignored registry findings.
2. Back up `Cargo.lock` and apply the updates without editing `Cargo.toml`.
3. Run `cargo check --workspace --locked`.
4. Restore the original lockfile if an update or verification fails.

If an upgrade is interrupted or recovery fails, check for a running upgrade
before comparing `Cargo.lock` with `Cargo.lock.cargo-depcheck.bak`. Keep the
backup until you have verified or restored the lockfile. Its presence blocks
another upgrade.

Cargo's compatibility rules are followed exactly: `1.x` stays on the same
major, `0.y` stays on the same minor, and `0.0.z` does not move automatically.
Breaking-only and manifest-blocked updates are skipped with guidance. Use
`--no-verify` only when you intend to verify the workspace yourself.
`--locked`, `--frozen`, `--offline`, JSON, and SARIF are intentionally
rejected for this mutating workflow.

## CI and automation

Let the exit code enforce policy; there is no need to parse terminal output:

```sh
cargo depcheck --fail-on critical
```

| Exit code | Meaning |
|-----------|---------|
| `0` | The scan passed the configured policies |
| `1` | A health or security policy failed |
| `2` | Usage error (bad flag, bad config) |
| `3` | Incomplete data or unmet advisory freshness requirement |
| `4` | Analysis, Cargo metadata, or report I/O failed |
| `5` | Upgrade or verification failed |
| `6` | An existing backup or failed rollback requires recovery |

First run needs network (the crates.io sparse index and the RustSec
advisory DB). Both land in the caches `cargo` already uses, so later runs
are fast — and `--offline` skips the network entirely, using whatever
both caches already hold. Any registry dependency not yet cached is reported
as unknown and marks the run incomplete rather than being quietly assumed
healthy. Path and git dependencies are counted separately as not applicable.

### Security policy

Use `cargo depcheck --fail-on-security high` or set `fail_on_security = "high"`
in the depcheck metadata table. Choose low, medium, high, or critical. This
policy uses RustSec vulnerability severity independently of the health score,
display threshold and top limit. It respects ignores and baseline comparisons.
Unrated vulnerabilities trigger every level. Informational notices are excluded.
The policy requires an available advisory database.

Use `--max-advisory-age-hours 48` to require a RustSec commit from the last
48 hours. The check uses the database commit time. A fresh fetch of an older
commit can still fail. An unknown or excessive age exits 3 even when incomplete
results are allowed. JSON reports include `advisory_db_age_seconds`.

### GitHub Action

The Action downloads a prebuilt binary and checks its SHA-256 digest before
extraction. It also verifies the binary version. The digest comes from the
same release, so it detects corruption but cannot independently verify the
publisher.

```yaml
- uses: debrajrout/cargo-depcheck@v1
  with:
    fail-on: critical    # none | warn | critical
```

It writes the report to the job summary, and exposes `critical`,
`warnings`, `notices`, `unknown`, `not_applicable`, `ignored`, and `healthy`
as step outputs:

```yaml
- uses: debrajrout/cargo-depcheck@v1
  id: depcheck
  with:
    fail-on: none    # don't fail here — decide from the outputs instead
- run: echo "found ${{ steps.depcheck.outputs.critical }} critical issues"
```

**Send findings to the Security tab** with SARIF:

```yaml
permissions:
  security-events: write

steps:
  - uses: debrajrout/cargo-depcheck@v1
    with:
      sarif: true
      fail-on: none
```

The upload runs before `fail-on` can fail the job, so findings reach the
Security tab either way. SARIF uses repository-relative lockfile paths and
puts CVSS severity on vulnerability rules when the score is available.
Each result carries its dependency health score separately.

**Comment the report on pull requests**, updating one comment instead of
adding a new one on every push:

```yaml
permissions:
  pull-requests: write

steps:
  - uses: debrajrout/cargo-depcheck@v1
    with:
      comment: true
      top: 10
      baseline: depcheck-baseline.json   # optional: mark what's new in this PR
```

Like the SARIF upload, the comment is posted before `fail-on` can fail the
job — a failing check is exactly when the reviewer needs the report. If the
job lacks `pull-requests: write` (the default for a pull request from a fork),
the comment is skipped with a warning rather than failing the build. Set
`comment-key` when one workflow runs the action more than once, so each run
updates its own comment instead of overwriting a sibling's.

Other inputs: `version`, `manifest-path`, `threshold`, `top`, `baseline`,
`ignore`, `allow-incomplete`, `summary`, `sarif-category`, `comment-key`.
Outputs also include `report-path`, `markdown-path`, and `comment-url`.
See [action.yml](action.yml).

`version: local` skips the download and runs a `cargo-depcheck` already on
`PATH` — for a job that installed it with `cargo install`, a vendored binary,
or a runner with no access to GitHub releases.

## Project configuration

Commit your policy so every developer and CI job uses the same settings:

```toml
[package.metadata.depcheck]
threshold = 30
fail_on = "critical"

[[package.metadata.depcheck.ignore]]
crate = "openssl"
reason = "vendored, patched internally"
expires = "2027-01-01"   # optional — omit for a permanent ignore
```

- CLI flags beat the config file. `CARGO_DEPCHECK_THRESHOLD` and
  `CARGO_DEPCHECK_FAIL_ON` work too.
- `--ignore` **adds to** the config's ignore list rather than replacing it.
- Once `expires` passes, the ignore stops applying and the crate is
  reported again, with a warning pointing at the stale entry — so muting
  something can't silently become permanent.
- A workspace can use `[workspace.metadata.depcheck]` as a fallback for
  members that don't define their own.

## How scoring works

Every crate scores 0–100:

```text
score = (security + version_lag + maintenance) × graph_weight
```

| Signal | Max | Source |
|--------|-----|--------|
| Security | 50 | RustSec advisories, or a yanked version |
| Version lag | 25 | Releases behind the latest stable |
| Maintenance | 15 | Days since last publish (caps at 2 years) |
| **× Graph weight** | 1.0–2.0 | How many crates depend on this one |

**That multiplier is the point.** A stale leaf crate nobody imports scores
lower than the same staleness in a crate holding up 30 others.

Three things worth knowing:

- **Version lag follows Cargo's compatibility rule.** Below 1.0, `0.3.1` →
  `0.4.0` is a *breaking* gap, scored like `1.0.0` → `2.0.0` — not a
  routine minor bump.
- **Advisories without a CVSS score still get ranked**, by category rather
  than a flat guess. That's 65% of the RustSec database.
- **Graph weight is absolute**, not relative to your project — so a
  threshold you tune once means the same thing everywhere.

See the **[full scoring reference](docs/SCORING.md)** for exact point values
and design rationale.

## Command reference

Run `cargo depcheck --help` for the version installed on your machine.

To check a Linux build with only the `tls` feature enabled, run
`cargo depcheck --target x86_64-unknown-linux-gnu --no-default-features -F tls`.
The same options work with `explain`. Without them, Cargo resolves default
features and dependencies for all platforms. These options filter Cargo's
metadata graph. They do not compile the target. Use separate baselines for
different configurations. `upgrade` rejects these options because its
verification uses the workspace's default configuration.

In a workspace, `cargo depcheck -p api -p worker` follows dependencies from
those two members. Other members can appear in dependency paths but are
excluded from findings. Package selection filters traversal after Cargo
resolves the workspace, so features shared across members can still be
enabled. Use `-F api/tls` to name a member's feature explicitly.

| Flag | What it does |
|------|--------------|
| `-F`, `--features FEATURES` | Enable features by name. Repeat the flag or separate names with spaces or commas. |
| `--all-features` | Enable all Cargo features |
| `--no-default-features` | Disable default features |
| `--target TRIPLE` | Filter Cargo's resolved graph to a target platform. Repeat to include multiple platforms. |
| `-p`, `--package NAME` | Start at a workspace member by exact name. Repeat to select multiple members. |
| `--threshold N` | Display crates scoring ≥ N (0–100, default 40). CI still evaluates hidden warnings. |
| `--top N` | Display only the N highest-scoring crates; does not weaken `--fail-on` |
| `--ignore CRATE` | Skip a crate — repeat for multiple |
| `--fail-on-security LEVEL` | Fail on low, medium, high or critical vulnerabilities and above |
| `--max-advisory-age-hours N` | Require a RustSec commit within the last N hours |
| `--fail-on LEVEL` | Exit non-zero at `none` \| `warn` \| `critical` (default: `none`) |
| `--baseline PATH` | Compare against a stored report; `--fail-on` sees only new findings |
| `--write-baseline PATH` | Write this run's report for a later `--baseline` to compare against |
| `--format FORMAT` | `human` \| `json` \| `sarif` \| `markdown` |
| `--json` | Alias for `--format json` |
| `--quiet` | Summary line only |
| `--manifest-path PATH` | Point at another project |
| `--color WHEN` | `auto` \| `always` \| `never` (respects `NO_COLOR`) |
| `--offline` | Local caches only, no network at all (implies the cached advisory DB) |
| `--locked` / `--frozen` | Require an up-to-date `Cargo.lock`. Frozen mode also requires offline operation. |
| `--no-advisories` | Skip RustSec — version and maintenance only |
| `--no-fetch` | Use the cached advisory DB, no git pull |
| `--allow-incomplete` | Exit 0 even if some crates couldn't be checked |
| `--include-build` | Also check build-script (`build.rs`) dependencies |
| `--include-dev` | Also check dev-dependencies |

`explain` describes one crate. If you pass `--baseline`, `--write-baseline`
or `--top`, it exits with code 2 before analyzing dependencies.

Run `cargo depcheck explain --help` and `cargo depcheck upgrade --help` for
the per-command options. The upgrade command is intentionally local and
human-focused; the GitHub Action continues to analyze without modifying a
checkout.

`--json` output carries `schema_version` (currently `5`) plus
`tool_version`, `generated_at`, `project`, and `advisory_db_commit`, so a
stored report still makes sense when you read it back later. Schema 3
introduced exclusive `notices`, `not_applicable`, and `ignored` summary
buckets and reserved `healthy` for checked dependencies whose score is zero;
schema 4 adds an optional per-finding `baseline` field (`"new"` or `"known"`)
that appears only when a run compared against `--baseline`.

Each entry in the top-level `ignored` list includes the crate's `name`, its
configured `reason`, and `expires` as a `YYYY-MM-DD` date. Missing reasons and
dates are `null`. Active config rules supply these values even when the same
crate is passed to `--ignore`. Expired config rules are omitted.

### Source identity

JSON schema 5 identifies crates.io packages explicitly and uses a SHA-256
fingerprint for Git, alternative registry and path sources. Workspace paths
are relative to the workspace. External paths depend on the checkout location.
Only crates.io packages receive crates.io metadata and RustSec matches.
Older baseline entries without a source are assumed to come from crates.io.

<details>
<summary><b>Shell completions and man page</b></summary>

```sh
cargo depcheck completions bash > /usr/local/etc/bash_completion.d/cargo-depcheck
cargo depcheck completions zsh  > "${fpath[1]}/_cargo-depcheck"
cargo depcheck completions fish > ~/.config/fish/completions/cargo-depcheck.fish

cargo depcheck mangen > /usr/local/share/man/man1/cargo-depcheck.1
```

`elvish` and `powershell` work too. Every [release archive][releases] also
ships pre-generated copies of all five, alongside the man page.

[releases]: https://github.com/debrajrout/cargo-depcheck/releases

</details>

<details>
<summary><b>Building from source</b></summary>

```sh
git clone https://github.com/debrajrout/cargo-depcheck
cd cargo-depcheck
cargo install --path .
```

Needs Rust 1.91+.

</details>

## Compared to other tools

| | depcheck | audit | outdated | deny |
|---|:---:|:---:|:---:|:---:|
| Security advisories | ✓ | ✓ | | ✓ |
| Version lag | ✓ | | ✓ | |
| Maintenance age | ✓ | | | |
| **Ranked by graph impact** | ✓ | | | |
| Per-crate score breakdown | ✓ | | | |
| Baseline / fail only on new | ✓ | | | |
| JSON output | ✓ | ✓ | ✓ | ✓ |
| SARIF output | ✓ | ✓ | | ✓ |
| License / policy enforcement | | | | ✓ |

They are complementary: use **audit** to block known vulnerabilities,
**deny** for license and policy enforcement, and **depcheck** to prioritize
dependency maintenance.

## Contributing

Whether you fix a typo, add a test, or redesign scoring — there's a place
for your work.

| I want to… | Start here |
|------------|------------|
| Report a bug | [Bug report](https://github.com/debrajrout/cargo-depcheck/issues/new?template=bug_report.yml) |
| Suggest a feature | [Feature request](https://github.com/debrajrout/cargo-depcheck/issues/new?template=feature_request.yml) |
| Write code | [CONTRIBUTING.md](CONTRIBUTING.md) |
| Choose a task by skill | [Rust, Python and documentation tasks](https://github.com/debrajrout/cargo-depcheck/wiki/Pick-a-task) |
| Open my first pull request | [Worked example](https://github.com/debrajrout/cargo-depcheck/wiki/Your-first-contribution) |
| See work in progress | [Contributor board](https://github.com/users/debrajrout/projects/5) · [Milestones](https://github.com/debrajrout/cargo-depcheck/milestones) |
| Ask a question | [Discussions](https://github.com/debrajrout/cargo-depcheck/discussions) |

**Scoring feedback is especially welcome** — if a ranking feels wrong for
your project, that's a bug report worth filing.

[Governance](GOVERNANCE.md) · [Release process](RELEASING.md) · [Code of Conduct](CODE_OF_CONDUCT.md) · [Security policy](SECURITY.md)

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
