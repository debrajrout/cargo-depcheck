---
title: CI and exit codes
description: Set a failure threshold, publish a job summary and add pull request comments.
---

## Choose a failure threshold

Let the exit code enforce policy; there is no need to parse terminal output:

```sh
cargo depcheck --fail-on critical
```

| Exit code | Meaning |
|-----------|---------|
| `0` | Clean, or nothing reached your `--fail-on` level |
| `1` | Something at or above `--fail-on` was found |
| `2` | Usage error (bad flag, bad config) |
| `3` | Registry or advisory data was incomplete (`--allow-incomplete` to allow) |

In v0.4.0 some operational errors also exit with code 1. Read stderr to distinguish a failed analysis from a policy violation.

## GitHub Actions

Save this workflow as `.github/workflows/depcheck.yml` in a repository with a Cargo project.

```yaml
name: Dependency health
on: [pull_request]
permissions:
  contents: read
jobs:
  report:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: debrajrout/cargo-depcheck@v1
        with:
          version: v0.4.0
          fail-on: critical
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

## SARIF and comments

For SARIF uploads, give the job `security-events: write` alongside `contents: read` and set `sarif: true` on the action. The v0.4.0 report uses a health score that should not be interpreted as CVSS.

To update a pull request comment, add `pull-requests: write` and set `comment: true`. Forks may have read-only permissions. Use a separate `comment-key` for each report in a matrix.

See the [Action inputs and outputs](https://github.com/debrajrout/cargo-depcheck/blob/v0.4.0/action.yml).
