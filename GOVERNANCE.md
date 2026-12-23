# Project governance

cargo-depcheck is an independent Rust project maintained by [Debaraj Rout](https://github.com/debrajrout). The [code owners](CODEOWNERS) maintain the CLI, GitHub Action, documentation and releases.

## How decisions are made

Small fixes can start with a pull request. For changes to scoring, upgrade behavior, the JSON schema, exit codes or the minimum supported Rust version, open a [discussion](https://github.com/debrajrout/cargo-depcheck/discussions) first. Include a concrete example, the effect on existing users and a migration path.

Maintainers weigh feedback, compatibility, test coverage and the cost of maintaining a change. Record the decision and its rationale on the issue or pull request. To revisit a decision, link the original discussion and explain what changed.

## Review and release

Changes to main go through pull requests. Main requires an approving review and resolution of conversations. New commits dismiss stale approvals. Maintainers should wait for relevant checks and investigate failures before merging.

Only maintainers with release access should publish tags or manage credentials. Follow [Releasing](RELEASING.md) for verification and recovery. The [roadmap](ROADMAP.md) describes priorities without promising delivery dates.

## Participation

Everyone follows the [Code of Conduct](CODE_OF_CONDUCT.md). Use the [security policy](SECURITY.md) to report a vulnerability privately. See [support](SUPPORT.md) for other questions.
