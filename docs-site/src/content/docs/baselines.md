---
title: Adopt a baseline
description: Keep a backlog visible while failing CI only on new findings.
---

## Record the current backlog

A project with an existing backlog fails `--fail-on warn` on day one, for
reasons nobody in this PR introduced. A baseline separates the two:

```sh
cargo depcheck --threshold 40 --write-baseline depcheck-baseline.json   # once, then commit it
cargo depcheck --threshold 40 --baseline depcheck-baseline.json --fail-on warn
```

## How comparisons work

The full report is still shown, with each finding marked `known` or `new`, and
only the new ones can fail the build. A finding is new if the baseline has no
entry for that crate **at that version**, if it carries an advisory the
baseline didn't, or if it has crossed into a higher severity.

Score drift alone never counts as new: maintenance points grow every day a
crate isn't republished, so matching on exact scores would report every
untouched dependency as new on the next run.

## Refresh the baseline

Generate it with the same threshold and dependency kinds used in CI. For v0.4.0, keep the threshold at 40 or lower to include warnings. Avoid `--top` and review the diff before committing. If the scan reports incomplete data, discard that new baseline and retry after restoring access to both data sources.
