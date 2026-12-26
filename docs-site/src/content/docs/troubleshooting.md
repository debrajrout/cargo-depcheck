---
title: Troubleshooting
description: Resolve cache misses, stale lockfiles, missing crates and unexpected CI failures.
---

## Cargo cannot find depcheck

Check `cargo install --list` and confirm the Cargo bin directory is on PATH. Run `cargo depcheck --version` in a new terminal.

## Offline analysis exits with code 3

Run `cargo depcheck` once with network access in the same environment. Persist the Cargo registry and RustSec advisory caches between CI jobs. Retry with `cargo depcheck --offline`. In v0.4.0 use `--offline --locked` together to prevent network access and lockfile updates.

`--no-fetch` only skips the advisory database refresh. With `--no-advisories` you lose the advisory signal entirely. Treat unknown results as incomplete coverage.

## Cargo wants to update the lockfile

Make sure you are using the intended manifest. Resolve changes locally, review the lockfile diff and commit it if appropriate. Retry CI with `--locked`.

## A crate is missing

Try `cargo depcheck --threshold 0 --include-dev --include-build`. Remove any `--top` restriction and check [ignore rules](/cargo-depcheck/configuration/). Use `cargo tree -i NAME` with the actual crate name to inspect the resolved paths.

## CI fails despite an empty table

The display threshold and `--top` can hide a finding that still trips `--fail-on`. Inspect stderr, run without display filters and check the [exit codes](/cargo-depcheck/ci/).
