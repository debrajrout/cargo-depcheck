# Test fixtures

Each directory here is a small Cargo project used by the graph tests in [`src/graph.rs`](../../src/graph.rs) or the command line tests in [`tests/cli.rs`](../cli.rs). Most fixtures use local path dependencies, so they work offline with no registry access. The two registry fixtures are marked below and may need a populated Cargo cache.

| Fixture | What it demonstrates | Source | Relevant test |
| --- | --- | --- | --- |
| [`build-subdep`](build-subdep/) | A build dependency that itself pulls in another crate, so build edges are followed past the first level. | Local path | [`tests/cli.rs`](../cli.rs) |
| [`chain`](chain/) | A simple transitive chain: the root depends on `chain-mid`, which depends on `chain-leaf`. | Local path | [`src/graph.rs`](../../src/graph.rs) |
| [`dep-kinds`](dep-kinds/) | Normal, dev and build dependency kinds in one manifest, for kind filtering. | Local path | [`src/graph.rs`](../../src/graph.rs) |
| [`multi-member`](multi-member/) | A workspace with more than one member, so member packages are not reported as external dependencies. | Local path | [`src/graph.rs`](../../src/graph.rs) |
| [`no-deps`](no-deps/) | A package with no dependencies at all, for the empty report case. | Local path | [`tests/cli.rs`](../cli.rs) |
| [`one-registry-dep`](one-registry-dep/) | A single dependency from the crates.io registry. May need a populated Cargo cache. | Registry | [`tests/cli.rs`](../cli.rs) |
| [`phantom-dep`](phantom-dep/) | A lockfile entry that is not reachable from the root package, so it should not be reported. | Local path | [`src/graph.rs`](../../src/graph.rs) |
| [`yanked-dep`](yanked-dep/) | A registry dependency whose locked version has been yanked. May need a populated Cargo cache. | Registry | [`tests/cli.rs`](../cli.rs) |

## The chain fixture

```text
chain (root)
  -> chain-mid
       -> chain-leaf
```

`chain-mid` is a direct dependency of the root. `chain-leaf` only appears because `chain-mid` depends on it, which makes this the smallest fixture for checking transitive reporting.
