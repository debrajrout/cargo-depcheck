# Frequently asked questions

cargo-depcheck ranks Rust dependency health by combining RustSec advisories, version lag and maintenance age, weighted by how much of your dependency graph relies on each crate.

## How is this different from cargo audit?

cargo audit reports known advisories. cargo-depcheck adds a ranked score that also reflects version lag, maintenance age and graph weight, so you can see which dependency to fix first.

## How do I run it?

Install the tool as described in the README, then run `cargo depcheck` in a Rust workspace. Use the JSON, SARIF or Markdown output options when you need a machine readable report or a pull request comment.

## Can I use it in CI?

Yes. The README documents GitHub Action usage and score based failure thresholds. Start with a threshold that matches your current baseline, then tighten it as dependencies improve.

## Does it change my Cargo files?

A normal scan only reports health information and suggested actions, but `cargo depcheck upgrade --compatible` does write `Cargo.lock`. Use `--dry-run` with the upgrade command to preview the changes first, and add `--locked` to a scan when the lockfile must be preserved exactly as it is.

## How do I get support?

Read `SUPPORT.md` and search existing issues first. Include your cargo-depcheck version, Rust version, operating system, the command you ran, and a small redacted report excerpt. Remove private crate names and registry tokens before posting.

## Troubleshooting

### The report is empty

Run the command from a directory with a valid `Cargo.toml`, confirm the workspace builds metadata with `cargo metadata`, and check whether filters or thresholds hid every row.

### A crate score looks wrong

Include the crate name, locked version, latest version shown, advisory identifier if any, and the score breakdown. Scores depend on graph weight, so a small example workspace helps.

### CI fails when local runs pass

Compare the tool version, Rust toolchain, lockfile and threshold settings between local and CI runs. Pin the action version if you need identical behaviour.

### Network or registry errors appear

Check whether the runner can reach crates.io and the RustSec advisory database, and note any proxy or offline mirror configuration.

### SARIF or JSON output is rejected by another tool

Save the exact output file, the command that produced it, and the error from the consuming tool. Format bugs are easier to fix with a minimal sample.
