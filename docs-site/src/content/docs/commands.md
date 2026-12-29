---
title: CLI reference
description: Look up cargo depcheck flags, output formats, JSON schema and shell completions.
---

## Report options

Run `cargo depcheck --help` for the version installed on your machine.

| Flag | What it does |
|------|--------------|
| `-p NAME`, `--package NAME` | Start at a workspace member. Repeat to select more members. |
| `--threshold N` | Display crates scoring ≥ N (default: 40); does not weaken `--fail-on` |
| `--top N` | Display only the N highest-scoring crates; does not weaken `--fail-on` |
| `--ignore CRATE` | Skip a crate — repeat for multiple |
| `--fail-on LEVEL` | Fail on `warn` or `critical`. The default `none` disables the policy gate. |
| `--baseline PATH` | Compare against a stored report; `--fail-on` sees only new findings |
| `--write-baseline PATH` | Write this run's report for a later `--baseline` to compare against |
| `--format FORMAT` | `human` \| `json` \| `sarif` \| `markdown` |
| `--json` | Alias for `--format json` |
| `--quiet` | Summary line only |
| `--manifest-path PATH` | Point at another project |
| `--color WHEN` | `auto` \| `always` \| `never` (respects `NO_COLOR`) |
| `--offline` | Local caches only, no network at all (implies the cached advisory DB) |
| `--locked` / `--frozen` | Require an up-to-date `Cargo.lock` |
| `--no-advisories` | Skip RustSec — version and maintenance only |
| `--no-fetch` | Use the cached advisory DB, no git pull |
| `--allow-incomplete` | Allow incomplete data while retaining the policy gate |
| `--include-build` | Also check build-script (`build.rs`) dependencies |
| `--include-dev` | Also check dev-dependencies |

Run `cargo depcheck explain --help` and `cargo depcheck upgrade --help` for
the per-command options. The upgrade command is intentionally local and
human-focused; the GitHub Action continues to analyze without modifying a
checkout.

## Workspace selection

Cargo resolves features across the workspace before depcheck selects packages.
For example, if only `admin` enables logging on a library shared with `client`,
`cargo depcheck -p client` can still list the logging dependency. Compare with
`cargo tree -p client` to check the selected build. See [issue #209](https://github.com/debrajrout/cargo-depcheck/issues/209).

## JSON reports

`--json` output carries `schema_version` (currently `5`) plus
`tool_version`, `generated_at`, `project`, and `advisory_db_commit`, so a
stored report still makes sense when you read it back later. Schema 3
introduced exclusive `notices`, `not_applicable`, and `ignored` summary
buckets and reserved `healthy` for checked dependencies whose score is zero;
schema 4 adds an optional per-finding `baseline` field (`"new"` or `"known"`)
that appears only when a run compared against `--baseline`. Schema 5
identifies where each package comes from and reports the age of the advisory
database.

Each entry in the top-level `ignored` list includes the crate's `name`, its
configured `reason`, and `expires` as a `YYYY-MM-DD` date. Missing reasons and
dates are `null`. Active config rules supply these values even when the same
crate is passed to `--ignore`. Expired config rules are omitted.

## Shell completions and manual

```sh
cargo depcheck completions bash > /usr/local/etc/bash_completion.d/cargo-depcheck
cargo depcheck completions zsh  > "${fpath[1]}/_cargo-depcheck"
cargo depcheck completions fish > ~/.config/fish/completions/cargo-depcheck.fish

cargo depcheck mangen > /usr/local/share/man/man1/cargo-depcheck.1
```

`elvish` and `powershell` work too. Every [release archive][releases] also
ships pre-generated copies of all five, alongside the man page.

[releases]: https://github.com/debrajrout/cargo-depcheck/releases

See [CI and exit codes](/cargo-depcheck/ci/) for process status and [troubleshooting](/cargo-depcheck/troubleshooting/) for cache problems.
