# Security policy

## Report a vulnerability privately

Use [GitHub private vulnerability reporting](https://github.com/debrajrout/cargo-depcheck/security/advisories/new) for a security issue in the CLI, GitHub Action, release archives or publishing process. Keep sensitive details out of public issues and discussions.

Include the affected version or commit, OS, steps to reproduce, expected behavior and potential impact. Use a minimal example with test data. Redact tokens, private registry URLs and proprietary manifests. If a credential was exposed, revoke it promptly.

We aim to acknowledge reports within seven days. Maintainers will coordinate investigation, fixes and disclosure with the reporter through the private advisory.

## Supported versions

The current stable release and main receive priority. Older releases are handled on a best-effort basis. Check the [latest release](https://github.com/debrajrout/cargo-depcheck/releases/latest) and [published advisories](https://github.com/debrajrout/cargo-depcheck/security/advisories).

## Scope

Report unsafe lockfile handling, credential disclosure, untrusted output injection or release integrity problems here. If cargo-depcheck reports an advisory in a dependency, follow that project's security policy or consult [RustSec](https://rustsec.org/). A health score alone cannot establish whether your application is exploitable.

## Running checks

Review manifests and Cargo configuration before working with an unfamiliar project. Use isolated runners without production credentials for untrusted changes. Upgrade verification runs Cargo builds, which can execute build scripts. Keep CI permissions read-only unless a specific integration needs more access.
