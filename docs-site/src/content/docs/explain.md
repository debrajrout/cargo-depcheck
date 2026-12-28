---
title: Trace a dependency
description: Use cargo depcheck explain to trace paths and compare projected scores.
---

`explain` shows the whole derivation — each signal against its cap with the
evidence behind it, the graph multiplier and the count it came from, and the
arithmetic that produces the total:

```sh
cargo depcheck explain wasi
```

![Example score breakdown and paths for wasi](/cargo-depcheck/assets/demo-explain.svg)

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


## Inspect build and test dependencies

```sh
cargo depcheck explain wasi --include-dev --include-build --max-paths 10
```

Use a positive number for `--max-paths`. The default is five. The flags `--top`, `--baseline` and `--write-baseline` apply to ranked reports. Passing them to `explain` exits with code 2 before analysis.

For automation, use `cargo depcheck explain wasi --format json`. Diagnostic findings do not trigger the report's policy gate.
