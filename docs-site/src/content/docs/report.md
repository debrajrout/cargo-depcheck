---
title: Read a report
description: Interpret scores, severity tags, direct dependencies and summary counts.
---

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
