---
title: Configure project policy
description: Configure thresholds, CI policy and expiring exceptions in Cargo.toml.
---

Commit your policy so every developer and CI job uses the same settings:

```toml
[package.metadata.depcheck]
threshold = 30
fail_on = "critical"

[[package.metadata.depcheck.ignore]]
crate = "openssl"
reason = "vendored, patched internally"
expires = "2027-01-01"   # optional — omit for a permanent ignore
```

- CLI flags beat the config file. `CARGO_DEPCHECK_THRESHOLD` and
  `CARGO_DEPCHECK_FAIL_ON` work too.
- `--ignore` **adds to** the config's ignore list rather than replacing it.
- Once `expires` passes, the ignore stops applying and the crate is
  reported again, with a warning pointing at the stale entry — so muting
  something can't silently become permanent.
- A workspace can use `[workspace.metadata.depcheck]` as a fallback for
  members that don't define their own.

## Audit an exception

Run `cargo depcheck explain openssl` to inspect the suppressed crate. Record why the exception is necessary and set a review date. Removing the entry brings the crate back into the next report.
