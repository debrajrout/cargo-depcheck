# Releasing cargo-depcheck

The CLI and the GitHub Action have separate version lines. A stable CLI tag such as `v0.4.0` triggers the release workflow. The Action's `v1` reference is managed separately.

## Prepare a release pull request

1. Update the package version in Cargo.toml. Refresh Cargo.lock and inspect the diff. Move the relevant changelog entries into a dated section.
2. Update examples, the public guide, supported Rust version and any JSON schema fixtures affected by this release. Explain migrations for changed exit codes and report fields.
3. Run the following checks with Rust, Clippy, rustfmt, cargo-deny, Python 3.11+ and Node 24 installed. Use `python3` where needed.

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked --all-features
cargo deny check
python -m unittest discover -s tools -p "test_*.py"
cargo publish --locked --dry-run
npm --prefix docs-site ci
npm --prefix docs-site run build
```

Review the packaged file list with `cargo package --locked --list`. Check the three OS test jobs, minimum Rust build, both Action integrations and docs build. Confirm the repository's `CRATES_IO_TOKEN` is valid and scoped to this crate. Never print it in a log.

## Publish from reviewed main

After approval and merge, fetch main and check out the exact reviewed commit with a clean worktree. Substitute the new version for X.Y.Z. The final push starts public distribution.

```sh
git fetch origin main --tags
git switch --detach origin/main
git status --short
python tools/check_release.py vX.Y.Z
git tag -a vX.Y.Z -m "Release vX.Y.Z"
git push origin refs/tags/vX.Y.Z
```

The workflow checks ancestry, tag and manifest agreement, tests, crate packaging and dependency policy. It creates a draft and builds five locked archives. It downloads the assets, verifies their SHA-256 digests and checks for the binary, man page and five completions in each. It publishes the GitHub release before uploading the crate.

## Verify distribution

Download the published artifacts into a new directory and check them from the matching tag. Checksums detect changed files relative to the supplied digests. Both come from the same release.

```sh
gh release download vX.Y.Z --dir release-assets
python tools/check_release.py vX.Y.Z --assets release-assets
cargo install cargo-depcheck --version =X.Y.Z --locked --root ./release-smoke
```

Run the installed binary with `depcheck --version` and a sample project. Check crates.io, the documentation site and the Action with an explicit release version. Promote the Action reference only after testing consumer compatibility.

## When a release runner is unavailable

The tag triggers the full test suite on Ubuntu in preflight and on Windows and
macOS in parallel. All three must pass before GitHub creates the draft release.
Archive builds run later and cover all five distribution targets.

If a job is queued, leave the run in place. If GitHub reports that a hosted
runner could not acquire the job, open **Actions ? Release**, select the run
for the tag and verify its commit. Choose **Re-run jobs ? Re-run failed jobs**
when available. If the run was cancelled and no draft exists, rerun all jobs
on that same tag. Confirm all three test jobs pass before proceeding.
For an actual test failure, investigate the log before retrying. Never move
the tag to a different commit.

## Recover from failure

- Before publication, keep incomplete assets in draft. Inspect the failing job and rerun failed jobs where safe. Check for an existing draft before restarting release creation.
- If only crates.io failed, first check whether the exact version is already indexed. Retry the failed publish job only if it is absent.
- For a defective published release, document the impact and ship a corrected version. Consider a crate yank for serious failures. Never repoint a published CLI tag or replace its archives silently.
- Follow [SECURITY.md](SECURITY.md) for a suspected compromise.
