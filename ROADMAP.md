# Roadmap

The [latest release](https://github.com/debrajrout/cargo-depcheck/releases/latest) and [changelog](CHANGELOG.md) describe what is available. These priorities can change as users report problems.

## Under review

- [Reliability](https://github.com/debrajrout/cargo-depcheck/pull/64) protects lockfiles and makes offline runs and baselines more predictable.
- [Data integrity](https://github.com/debrajrout/cargo-depcheck/pull/65) distinguishes package sources, handles partial results and separates security policy from health scores.
- [Analysis scope](https://github.com/debrajrout/cargo-depcheck/pull/66) selects Cargo features, target platforms and workspace members.
- [Documentation](https://github.com/debrajrout/cargo-depcheck/pull/67) brings the published site's source and automation into the repository.

## Next priorities

1. Compare declared Rust version requirements with the selected workspace members. Show unknown requirements explicitly.
2. Compare resolved dependencies across revisions and explain additions, removals and changed versions.
3. Scope exceptions by package version or advisory, with a reason and expiry.
4. Diagnose missing caches, toolchain problems and incomplete scans. Produce several report formats from one analysis.

## Before 1.0

Measure large workspaces and slow registries, exercise interrupted upgrades, and document compatibility guarantees for CLI flags, exit codes, reports and the GitHub Action. Use [Discussions](https://github.com/debrajrout/cargo-depcheck/discussions) to propose a use case or share a reproducible benchmark.
