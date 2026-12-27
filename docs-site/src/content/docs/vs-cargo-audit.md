---
title: Choose a dependency tool
description: Compare dependency prioritization, advisory checks, version updates and license policy.
---

## Choose by task

| Question | Tool |
| --- | --- |
| Which crate should I investigate first? | [cargo-depcheck](/cargo-depcheck/quickstart/) ranks findings by health and graph impact. |
| Does my lockfile contain known advisories? | [cargo-audit](https://github.com/rustsec/rustsec/tree/main/cargo-audit) checks RustSec advisories. |
| Which newer releases are available? | [cargo-outdated](https://github.com/kbknapp/cargo-outdated) compares current and available versions. |
| Which licenses or sources does our policy allow? | [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) checks project policy. |

## Combine checks

Keep your advisory and license checks in place. Use `cargo depcheck --top 5` to choose maintenance work and `cargo depcheck explain` to find the direct dependency behind a transitive finding.

A low health score does not guarantee the absence of vulnerabilities. Read the [scoring rules](/cargo-depcheck/scoring/) before choosing a threshold.
