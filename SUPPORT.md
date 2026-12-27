# Getting help

Start with the [published guide](https://debrajrout.github.io/cargo-depcheck/) for the released CLI. The README on main may describe changes that have not shipped yet.

| Need | Where to go |
| --- | --- |
| Installation, cache or exit code trouble | [Troubleshooting](https://debrajrout.github.io/cargo-depcheck/troubleshooting/) |
| A score or dependency path looks surprising | Run `cargo depcheck explain NAME` and read the [scoring guide](https://debrajrout.github.io/cargo-depcheck/scoring/) |
| Usage or design question | [Discussions](https://github.com/debrajrout/cargo-depcheck/discussions) |
| Reproducible failure | [Bug report](https://github.com/debrajrout/cargo-depcheck/issues/new?template=bug_report.yml) |
| Missing capability | [Feature request](https://github.com/debrajrout/cargo-depcheck/issues/new?template=feature_request.yml) |
| Vulnerability in this project | [Private reporting](SECURITY.md) |

## What to include

Share your OS, `cargo depcheck --version`, `cargo --version`, the exact command, the exit code and a minimal example. If a CI run differs from a local run, include the Action version, working directory and cache settings.

Review output before posting. Remove tokens, private registry URLs, internal crate names, local paths and proprietary manifests. Prefer a tiny public reproduction over a full lockfile. Community support is best effort.
