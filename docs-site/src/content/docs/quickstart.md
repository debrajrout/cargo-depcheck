---
title: Run your first check
description: Install cargo-depcheck 0.4.0 and inspect the highest-ranked dependencies in a Rust project.
---

Use Rust 1.91 or newer to install the CLI from crates.io. Check your toolchain first.

```sh
rustc --version
cargo install cargo-depcheck --version 0.4.0 --locked
cargo depcheck --version
```

You can also download a [prebuilt release](https://github.com/debrajrout/cargo-depcheck/releases/tag/v0.4.0). Extract the executable into a directory on your PATH.

## Check a project

Open a directory containing a Rust project with an up-to-date `Cargo.lock`. The first run needs network access to populate the registry and RustSec caches.

```sh
cargo depcheck --locked --top 5
```

If the project has no lockfile, omit `--locked` to let Cargo create one. To check a different project, pass `--manifest-path path/to/Cargo.toml`.

![Example terminal report with ranked dependencies](/cargo-depcheck/assets/demo-report.svg)

## Pick one finding

Choose a crate name from your report and replace `wasi` below.

```sh
cargo depcheck explain wasi
```

Look at the dependency paths to identify the direct dependency you control. Then compare the projected scores for compatible and breaking upgrades.

## If the report is empty

Run `cargo depcheck --threshold 0` to see lower scores. Check the summary for unknown dependencies before drawing conclusions. See [troubleshooting](/cargo-depcheck/troubleshooting/) for incomplete data.
