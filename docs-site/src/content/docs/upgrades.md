---
title: Review compatible upgrades
description: Preview Cargo.lock changes, verify the build and review the resulting diff.
---

Commit an up-to-date Cargo.lock before starting. Both preview and apply require a current lockfile. If rollback fails, preserve the backup and recover the original lockfile before retrying.

## Preview and apply

After reviewing the report, ask Cargo to apply only upgrades that stay on
each resolved crate's current compatibility line:

```sh
cargo depcheck upgrade --compatible --dry-run
cargo depcheck upgrade --compatible
```

The first command asks Cargo to check each candidate. The second command applies the plan and verifies the workspace.

## What changes

The upgrade command follows these rules.

- It considers non-ignored registry findings visible at the configured threshold.
- It allows compatible security and yanked-version fixes, regardless of severity.
- It changes `Cargo.lock` only — never `Cargo.toml`.
- It runs `cargo check --workspace`.
- It restores the original lockfile if an update or verification fails.

Cargo's compatibility rules are followed exactly: `1.x` stays on the same
major, `0.y` stays on the same minor, and `0.0.z` does not move automatically.
Breaking-only and manifest-blocked updates are skipped with guidance. Use
`--no-verify` only when you intend to verify the workspace yourself.
`--locked`, `--frozen`, `--offline`, JSON, and SARIF are intentionally
rejected for this mutating workflow.

## Review the result

```sh
git diff -- Cargo.lock
cargo test --workspace --locked
cargo depcheck --locked
```

Review any transitive changes before committing. If a compatible release cannot fix the finding, use [explain](/cargo-depcheck/explain/) to identify the parent dependency.
