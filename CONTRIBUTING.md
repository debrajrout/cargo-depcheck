# Contributing to cargo-depcheck

Thank you for considering a contribution. Every issue filed, doc fix, test
added, and PR reviewed makes this tool more useful for the Rust community.

## Start with a small change

1. [Pick a task by skill](https://github.com/debrajrout/cargo-depcheck/wiki/Pick-a-task) or browse [unassigned first issues](https://github.com/debrajrout/cargo-depcheck/issues?q=is%3Aissue+is%3Aopen+no%3Aassignee+label%3A%22good%20first%20issue%22). The documentation and Python tasks include options that don't require Rust.
2. Check recent comments and linked pull requests, then leave a note describing what you'd like to try. The [contributor board](https://github.com/users/debrajrout/projects/5) shows work across [milestones](https://github.com/debrajrout/cargo-depcheck/milestones).
3. Follow the [first PR walkthrough](https://github.com/debrajrout/cargo-depcheck/wiki/Your-first-contribution). Use the [code tour](https://github.com/debrajrout/cargo-depcheck/wiki/Code-tour) to find the right module and [run a focused test](https://github.com/debrajrout/cargo-depcheck/wiki/Testing-your-change).

**cargo-depcheck** is intentionally small and focused — you do not need to
understand the entire codebase to help. Many valuable contributions take less
than an hour.

---

## Which checks run on my pull request?

Open **Select CI checks** in the CI run to see why the Rust jobs ran or
were skipped. CI checks the whole pull request, including earlier commits.
Recognized documentation changes still get the package file-list check.
Changes under `docs/` or `docs-site/` also trigger the documentation build.
Mixed changes and unrecognized paths run the full suite.

## Table of contents

- [Community standards](#community-standards)
- [Roles in this project](#roles-in-this-project)
- [Ways to contribute (pick your path)](#ways-to-contribute-pick-your-path)
- [Development setup](#development-setup)
- [Project structure](#project-structure)
- [Coding guidelines](#coding-guidelines)
- [Submitting changes](#submitting-changes)
- [Issue guidelines](#issue-guidelines)
- [Review process](#review-process)
- [Recognition](#recognition)

---

## Community standards

This project follows our [Code of Conduct](CODE_OF_CONDUCT.md). By participating,
you agree to uphold it. Be kind, be direct, assume good intent.

---

## Roles in this project

You do not need permission to take on a role — just start at the level that
matches your comfort and time.

### 👤 User

**Who:** Anyone running `cargo depcheck` on their projects.

**You can:**
- Open issues when something is confusing, wrong, or missing
- Share example output (redact private crate names if needed)
- Suggest scoring tweaks with real-world reasoning
- Star the repo and recommend it if you find it useful

**You do not need to:** write code, know Rust, or understand the graph algorithm.

---

### 🐛 Reporter

**Who:** Users who turn problems into actionable GitHub issues.

**You can:**
- File [bug reports](https://github.com/debrajrout/cargo-depcheck/issues/new?template=bug_report.yml) with reproduction steps
- File [feature requests](https://github.com/debrajrout/cargo-depcheck/issues/new?template=feature_request.yml) explaining the use case
- Comment on existing issues with "+1", counter-examples, or extra context
- Verify fixes on `main` after a PR merges

**Good issue =** clear title, what you expected, what happened, version/OS, minimal repro.

---

### 🛠 Contributor

**Who:** Developers submitting code, tests, or docs via pull request.

**You can:**
- Fix bugs labeled `good first issue` or `help wanted`
- Add unit or integration tests
- Improve README, CONTRIBUTING, error messages, or CLI help text
- Implement features that have an approved issue (see below)

**Before a large PR:** open an issue first so design direction is agreed. Small
fixes (typos, clippy warnings, doc clarifications) do not need prior approval.

**Your PR should:**
- Pass CI (build, test, clippy, fmt on Linux/macOS/Windows)
- Stay focused — one logical change per PR
- Include a clear description linking to the issue (if any)

---

### 🔍 Triager

**Who:** Contributors who help organize issues without writing code.

**You can:**
- Reproduce bug reports and ask clarifying questions
- Label issues (bug, enhancement, good first issue, duplicate)
- Point newcomers to [good first issues](https://github.com/debrajrout/cargo-depcheck/labels/good%20first%20issue)
- Close stale issues with a friendly summary

Triagers earn trust over time; maintainers may grant triage permissions on GitHub
after consistent helpful participation.

---

### 🧭 Maintainer

**Who:** Core stewards with merge access (currently [@debrajrout](https://github.com/debrajrout)).

**Responsibilities:**
- Review PRs for correctness, scope, and project direction
- Follow the [release guide](RELEASING.md) for CLI and GitHub Action releases.
- Enforce Code of Conduct
- Make final calls on scoring formula changes and breaking JSON schema bumps
- Welcome new contributors and unblock stuck PRs

**Becoming a maintainer:** there is no application form. Long-term contributors
who review others' work, improve docs, and show good judgment may be invited.
Ask if you are interested after several merged contributions.

---

## Ways to contribute (pick your path)

| If you have… | Try this |
|--------------|----------|
| 5 minutes | Fix a typo in README, improve an error message |
| 30 minutes | Add a unit test in `score.rs` or `report.rs` |
| 1 hour | Reproduce and fix a `good first issue` bug |
| An afternoon | Vendor a trimmed OSV advisory-DB fixture so RustSec-related tests stop needing the live database (see [future work](#areas-we-especially-welcome-help-with)) |
| Ongoing interest | Become a triager; review open PRs |

### Areas we especially welcome help with

These are **not blockers** — the tool works today — but they would help the
project mature:

1. **Offline advisory fixtures** — `tests/fixtures/` already covers the dependency graph (see `graph.rs`'s tests) and CLI behavior with no live network; RustSec-specific scenarios (a known-vulnerable pin, a yanked version) still rely on the real cached advisory DB
2. **Scoring feedback** — real projects where ranking feels wrong; we tune weights together
3. **Docs & examples** — blog-style "how we use depcheck in CI" snippets
4. **Delta mode** — diff two reports (e.g. before/after a `cargo update`) — see open feature requests

Comment on an issue or open a new one before starting large work.

---

## Development setup

### Prerequisites

- Rust **1.91+** (`rustc --version`)
- `cargo` on your PATH
- Network access (first run fetches crates.io + RustSec advisory DB)

### Clone and build

```sh
git clone https://github.com/debrajrout/cargo-depcheck.git
cd cargo-depcheck
cargo build
```

### Run locally

```sh
# Against this repo
cargo run -- depcheck

# Against another project
cargo run -- depcheck --manifest-path /path/to/Cargo.toml

# Lower threshold to see more findings during development
cargo run -- depcheck --threshold 30
```

### Quality checks

Start with a focused regression such as `cargo test --locked --test cli analysis_scope`.
For changes across multiple areas, run the checks below or use `make check`
with Python 3.11+, Make and cargo-deny installed.

```sh
cargo test --all-features --locked
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo fmt --all -- --check
cargo deny check
```

CI runs tests on Linux, macOS and Windows. See the [site guide](docs-site/README.md)
for documentation checks and [governance](GOVERNANCE.md) for review expectations.

## Project structure

```
src/
├── main.rs         Command dispatch and report rendering
├── analyze.rs      Shared graph → metadata → advisory → scoring pipeline
├── baseline.rs     Saved baseline of known findings for later comparison
├── config.rs       Project configuration from Cargo.toml metadata
├── explain.rs      How one crate got its score, and what brings it in
├── markdown.rs     Markdown report output
├── cli.rs          Clap arguments + cargo plugin wrapper
├── graph.rs        cargo metadata, BFS, DependencyNode (unit tests here, against tests/fixtures/)
├── registry.rs     Sparse-index client and compatible-version selection
├── advisories.rs   RustSec database fetch and lookup
├── score.rs        RiskScore formula (unit tests here)
├── report.rs       Terminal boxes + JSON output (unit + snapshot tests here)
├── sarif.rs        SARIF 2.1.0 rendering
├── storage.rs      Atomic file replacement and exclusive backup creation
└── upgrade.rs      Transactional compatible Cargo.lock updates and rollback

tests/
├── cli.rs          End-to-end CLI behavior via the real binary (assert_cmd)
└── fixtures/       Local workspaces and registry examples requiring a cache warm-up
```

**Pipeline:** ([code tour](https://github.com/debrajrout/cargo-depcheck/wiki/Code-tour))
```
graph → registry + advisories → score → report
                                      ↘ explain (one crate)
                                      ↘ baseline comparison
                 ↘ compatible lockfile upgrade → verify/rollback
```

Read [README.md](README.md) for user-facing behavior and scoring tables.

---

## Coding guidelines

These match how the existing code is written:

1. **One module, one job** — keep logic in the right file; don't grow `main.rs`.
2. **`anyhow` for errors** — this is a binary, not a library crate.
3. **No careless `unwrap()`** — use `?` or `.expect("why this cannot fail")`.
4. **Pad before colorizing** — `colored` ANSI codes break format width specs.
   Always `format!("{:<32}", text)` then `.yellow()` / `.bold()`.
5. **Comments explain why**, not what — skip narration of obvious code.
6. **Minimal diffs** — don't refactor unrelated code in the same PR.
7. **Tests for real behavior** — scoring math and report helpers deserve tests;
   don't add tests that only assert `true == true`.

### Design decisions — please don't reverse without discussion

- Use `cargo_metadata`, not raw `Cargo.lock` parsing (need dependency edges)
- **Normal** dependency edges only for depth and `dependent_count` by
  default; `--include-build`/`--include-dev` opt into Build/Dev edges too
  (see `graph::KindOptions`), but the default graph never changes shape
  based on those flags being absent
- Keep registry concurrency bounded and preserve completed results on timeout.
- Registry fetch errors make the analysis incomplete; path/git dependencies
  are explicitly classified as not applicable
- Compatible upgrades are selected from stable, non-yanked sparse-index
  versions, but Cargo remains the authority: every exact update is preflighted
  before the lockfile transaction begins
- Keep RustSec compatible with current advisory records and the project's Rust 1.91 minimum.

---

## Submitting changes

### 1. Fork and branch

```sh
git switch main
git pull origin main
git checkout -b fix/my-change
```

Use branch names like `fix/…`, `feat/…`, or `docs/…`.

### 2. Make your change

Keep commits logical. Write a clear commit message:

```
Fix graph multiplier when max_dependents is zero

When the tree has no fan-in, avoid division edge cases and keep
multiplier at 1.0.
```

### 3. Open a pull request

- Fill in the [PR template](.github/PULL_REQUEST_TEMPLATE.md)
- Link the issue: `Fixes #123` or `Relates to #456`
- Ensure CI is green
- Respond to review feedback — we're here to help you get it merged

### 4. After merge

Your contribution will appear in the release notes when applicable. Thank you.

---

## Issue guidelines

### Bug reports

Include:
- `cargo-depcheck --version` (or commit hash)
- OS and Rust version
- Exact command you ran
- Expected vs actual output (paste terminal or JSON)
- Minimal `Cargo.toml` / lockfile snippet if possible

### Feature requests

Include:
- **Problem:** what pain point does this solve?
- **Proposal:** how should it work?
- **Alternatives:** what did you consider?
- **Willingness:** are you planning to implement it?

We prioritize features that improve **triage clarity** without duplicating
`cargo audit`, `cargo outdated`, or `cargo deny`.

### Good first issue

Look for the [`good first issue`](https://github.com/debrajrout/cargo-depcheck/labels/good%20first%20issue) label.
Maintainers add it to issues that are scoped, documented, and don't need deep
Rust async expertise.

---

## Review process

1. **Automated CI** must pass (build, test, clippy, fmt, MSRV).
2. **A maintainer** reviews for correctness, scope, and UX.
3. **Changes requested** are normal — not a rejection.
4. **Merge** when approved; we use squash merge for a clean history.

First-time contributors: say hello in the PR! We will be extra clear in review.

---

## Recognition

Contributors are credited through:

- Git commit history (your name on merged PRs)
- Release notes when your change is user-visible
- Future `CONTRIBUTORS` or GitHub contributors graph

There is no CLA — by contributing, you agree your work is licensed under the
same terms as the project ([MIT](LICENSE-MIT) / [Apache-2.0](LICENSE-APACHE)).

---

## Questions?

- **Usage questions:** open a [GitHub Discussion](https://github.com/debrajrout/cargo-depcheck/discussions) or an issue with the `question` label
- **Security:** see [SECURITY.md](SECURITY.md) — do not file public issues for vulns
- **Conduct concerns:** see the [Code of Conduct](CODE_OF_CONDUCT.md#enforcement)

We are glad you are here. Rust's ecosystem stays healthy when people show up —
even with a one-line doc fix.
