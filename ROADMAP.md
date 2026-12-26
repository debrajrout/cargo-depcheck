# Roadmap

cargo-depcheck answers one question: which dependency deserves attention first? Work belongs here when it makes that answer easier to trust, act on or automate.

The [latest release](https://github.com/debrajrout/cargo-depcheck/releases/latest) and [changelog](CHANGELOG.md) describe what is available today. The order below comes from problems we reproduced and from requests made to similar tools. It is not a delivery schedule, and it can change when users report something more important.

Every item links to an issue. Issues labeled [good first issue](https://github.com/debrajrout/cargo-depcheck/issues?q=is%3Aopen+label%3A%22good+first+issue%22) are small and ready to start. Those labeled [blocked](https://github.com/debrajrout/cargo-depcheck/issues?q=is%3Aopen+label%3Ablocked) wait for another change. The [project board](https://github.com/users/debrajrout/projects/5) shows everything in one place.

## First: finish the work under review

[#68](https://github.com/debrajrout/cargo-depcheck/pull/68) brings together reliability fixes, package source identity, new exit codes, analysis scope and the documentation site. Several themes below build on it.

## 1. Safer upgrades

`upgrade` edits a lockfile, so it has to be predictable. It should respect the manifest, the declared Rust version and [Cargo's minimum publish age](https://doc.rust-lang.org/cargo/reference/config.html#registryglobal-min-publish-age).

- Keep going when one update has already moved the next crate ([#94](https://github.com/debrajrout/cargo-depcheck/issues/94))
- Stay within the project's Rust version ([#91](https://github.com/debrajrout/cargo-depcheck/issues/91))
- Try an older compatible release when Cargo refuses the newest ([#89](https://github.com/debrajrout/cargo-depcheck/issues/89)) and print Cargo's real reason ([#102](https://github.com/debrajrout/cargo-depcheck/issues/102))
- Show which advisories an upgrade clears ([#113](https://github.com/debrajrout/cargo-depcheck/issues/113))

Not planned: editing version requirements in `Cargo.toml`, or automatic breaking upgrades.

## 2. Findings you can act on

A finding should say what is wrong, which direct dependency to change and whether a fix exists.

- Show the ID of every advisory ([#88](https://github.com/debrajrout/cargo-depcheck/issues/88)), then its title, link and fixed versions ([#106](https://github.com/debrajrout/cargo-depcheck/issues/106))
- List the direct dependencies behind each finding ([#93](https://github.com/debrajrout/cargo-depcheck/issues/93)) and name them in reports ([#105](https://github.com/debrajrout/cargo-depcheck/issues/105))
- Count real releases when measuring how far behind a crate is ([#95](https://github.com/debrajrout/cargo-depcheck/issues/95))

Not planned: call graph or reachability analysis.

## 3. Narrow, reviewable exceptions

Accepting one reviewed risk should not hide the next one.

- Warn about ignore rules that match nothing ([#103](https://github.com/debrajrout/cargo-depcheck/issues/103))
- Limit a rule to selected versions ([#104](https://github.com/debrajrout/cargo-depcheck/issues/104)) or to one advisory ([#92](https://github.com/debrajrout/cargo-depcheck/issues/92))
- Say clearly when a project setting is wrong ([#117](https://github.com/debrajrout/cargo-depcheck/issues/117)) or unused ([#116](https://github.com/debrajrout/cargo-depcheck/issues/116))

Not planned: license, source and ban policy, which [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) covers well.

## 4. Rust version awareness

- Show the Rust version an upgrade needs ([#90](https://github.com/debrajrout/cargo-depcheck/issues/90)) and the one each locked crate declares ([#127](https://github.com/debrajrout/cargo-depcheck/issues/127))
- Point out dependencies that need a newer Rust than a workspace member promises ([#160](https://github.com/debrajrout/cargo-depcheck/issues/160))

An undeclared version stays "unknown". It is never treated as compatible.

## 5. One analysis, every report

CI often needs SARIF, Markdown and JSON together. Today that means three scans.

- Build each format from one result ([#155](https://github.com/debrajrout/cargo-depcheck/issues/155)), then write several in one run ([#156](https://github.com/debrajrout/cargo-depcheck/issues/156))
- Say what was missing from an incomplete scan in JSON ([#107](https://github.com/debrajrout/cargo-depcheck/issues/107)) and SARIF ([#124](https://github.com/debrajrout/cargo-depcheck/issues/124))
- Bring the CLI's options to the GitHub Action ([#99](https://github.com/debrajrout/cargo-depcheck/issues/99), [#157](https://github.com/debrajrout/cargo-depcheck/issues/157), [#165](https://github.com/debrajrout/cargo-depcheck/issues/165))
- Diagnose setup problems with a `doctor` command ([#161](https://github.com/debrajrout/cargo-depcheck/issues/161))

## 6. Compare revisions

- Notice when a locked package changes source ([#108](https://github.com/debrajrout/cargo-depcheck/issues/108))
- Compare two lockfiles and score what was added or updated ([#109](https://github.com/debrajrout/cargo-depcheck/issues/109))
- Say why a finding is new ([#129](https://github.com/debrajrout/cargo-depcheck/issues/129)) and which old ones have gone ([#130](https://github.com/debrajrout/cargo-depcheck/issues/130))

## 7. Compatibility for 1.0

- Publish a JSON Schema for the report ([#162](https://github.com/debrajrout/cargo-depcheck/issues/162))
- Document what stays stable across flags, exit codes, reports and the Action ([#163](https://github.com/debrajrout/cargo-depcheck/issues/163))
- Measure large graphs ([#78](https://github.com/debrajrout/cargo-depcheck/issues/78)) and speed up dependent counting ([#135](https://github.com/debrajrout/cargo-depcheck/issues/135))

Not planned: a stable Rust library API, or promises about terminal layout and error wording.

## Left to other tools

SBOM output, publisher identity, code audits, unsafe code counts and unused dependency detection already have good tools. Repository stars and download counts would need new data sources and do not say much about risk.

If your use case is missing, please describe it in [Discussions](https://github.com/debrajrout/cargo-depcheck/discussions).
