use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;

use anyhow::{Context, Result};
use cargo_metadata::{DependencyKind, MetadataCommand, PackageId};

#[derive(Debug, Clone)]
pub struct DependencyNode {
    pub name: String,
    pub version: semver::Version,
    /// True for an immediate dependency of a selected workspace root.
    pub is_direct: bool,
    /// Shortest path length from any selected root to this node.
    pub depth: usize,
    /// Number of packages in the tree that directly depend on this one.
    pub dependent_count: usize,
    /// Number of DISTINCT packages that depend on this one directly OR
    /// transitively — the true "blast radius" if this crate broke.
    /// `dependent_count` alone understates impact for a crate whose direct
    /// dependents are themselves widely depended upon further up the tree.
    pub transitive_dependent_count: usize,
    /// Public source label or opaque identifier for a non-crates.io origin.
    pub source: String,
    /// How this crate is used. `Normal` if it ships with the built crate
    /// (via any path); otherwise the strongest reason it appears at all —
    /// see `NodeKind`'s ordering.
    pub kind: NodeKind,
}

impl DependencyNode {
    pub fn is_registry(&self) -> bool {
        self.source == "crates.io"
    }
    pub fn registry_metadata<'a>(
        &self,
        map: &'a HashMap<String, crate::registry::Metadata>,
    ) -> Option<&'a crate::registry::Metadata> {
        if self.is_registry() {
            map.get(&self.name)
        } else {
            None
        }
    }
}

// Keep credentials and absolute private registry URLs out of reports.
fn source_identity(pkg: &cargo_metadata::Package, metadata: &cargo_metadata::Metadata) -> String {
    use sha2::{Digest, Sha256};
    let (kind, identity) = match &pkg.source {
        Some(s) if s.is_crates_io() => return "crates.io".into(),
        Some(s) => (
            if s.repr.starts_with("git+") {
                "git"
            } else {
                "registry"
            },
            s.repr.clone(),
        ),
        None => (
            "path",
            pkg.manifest_path
                .strip_prefix(&metadata.workspace_root)
                .unwrap_or(&pkg.manifest_path)
                .as_str()
                .replace('\\', "/"),
        ),
    };
    format!("{kind}:{:x}", Sha256::digest(identity.as_bytes()))
}

/// Why a dependency appears in the graph. A single crate can be pulled in
/// multiple ways (e.g. a normal dep of one package and a dev-dep of
/// another); `Normal` always wins that classification since it's the
/// strictly broader risk (ships with the built crate, not just at
/// build/test time), then `Build` over `Dev` since a build script runs
/// arbitrary code on every build, not just during `cargo test`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeKind {
    Dev,
    Build,
    Normal,
}

impl NodeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            NodeKind::Normal => "normal",
            NodeKind::Build => "build",
            NodeKind::Dev => "dev",
        }
    }
}

/// Which non-`Normal` dependency kinds to additionally include. `Normal`
/// (runtime) dependencies are always followed regardless of these flags.
#[derive(Debug, Clone, Copy, Default)]
pub struct KindOptions {
    pub include_build: bool,
    pub include_dev: bool,
}

/// Cargo resolution options for the underlying `cargo metadata` call.
#[derive(Debug, Clone, Copy, Default)]
pub struct LoadOptions<'a> {
    pub packages: &'a [String],
    pub features: &'a [String],
    pub all_features: bool,
    pub no_default_features: bool,
    pub target: Option<&'a str>,
    pub offline: bool,
    pub locked: bool,
    pub frozen: bool,
}

fn selected_roots<'a>(
    metadata: &'a cargo_metadata::Metadata,
    packages: &[String],
) -> Result<HashSet<&'a PackageId>> {
    if packages.is_empty() {
        return Ok(metadata.workspace_members.iter().collect());
    }
    let members: HashMap<_, _> = metadata
        .workspace_packages()
        .into_iter()
        .map(|p| (p.name.as_str(), &p.id))
        .collect();
    packages
        .iter()
        .map(|name| {
            members
                .get(name.as_str())
                .copied()
                .with_context(|| format!("no workspace member named `{name}`"))
        })
        .collect()
}

/// One hop on a dependency path, ordered from a workspace member down to the
/// crate being explained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathStep {
    pub name: String,
    pub version: semver::Version,
    /// The kind of the edge that reaches this hop — so a path that crosses a
    /// build-script or dev-only edge says so at the hop where it happens,
    /// rather than only in the final node's classification.
    pub kind: NodeKind,
}

/// Every dependency path from a workspace member to `target`, shortest first,
/// capped at `max_paths`.
///
/// This answers the question the report itself can't: a crate's graph weight
/// says *how many* crates rely on it, not *which* of your own dependencies
/// dragged it in — the thing you actually need to know to act on a finding.
/// Only edges the current `KindOptions` would traverse are followed, so the
/// paths shown are exactly the ones that produced the score.
pub fn dependency_paths(
    metadata: &cargo_metadata::Metadata,
    kinds: KindOptions,
    packages: &[String],
    target: &str,
    max_paths: usize,
) -> Result<Vec<Vec<PathStep>>> {
    let resolve = metadata
        .resolve
        .as_ref()
        .context("no dependency resolution found — is this a valid Cargo project?")?;
    let roots = selected_roots(metadata, packages)?;
    let children = included_edges(resolve, kinds);

    // Reverse edges, carrying the kind of the edge that was traversed, so a
    // reconstructed path can label each hop.
    let mut parents: HashMap<&PackageId, Vec<(&PackageId, NodeKind)>> = HashMap::new();
    for (source, deps) in &children {
        for (dep_id, kind) in deps {
            parents.entry(dep_id).or_default().push((source, *kind));
        }
    }

    let package_map: HashMap<&PackageId, &cargo_metadata::Package> =
        metadata.packages.iter().map(|p| (&p.id, p)).collect();

    // `parents` was built by walking a `HashMap`, whose iteration order is
    // randomised per process, so equal-length paths would otherwise come
    // out in a different order on every run — and with `max_paths` cutting
    // the list, a different set of paths could survive each time. Give ties
    // a fixed order before the search starts: sorting only the finished
    // list would be too late, since the limit has already dropped paths by
    // then. Breadth-first expansion still guarantees shortest paths first.
    let package_order = |a: &PackageId, b: &PackageId| {
        let a_pkg = package_map.get(a);
        let b_pkg = package_map.get(b);
        a_pkg
            .map(|pkg| pkg.name.as_str())
            .cmp(&b_pkg.map(|pkg| pkg.name.as_str()))
            .then_with(|| {
                a_pkg
                    .map(|pkg| &pkg.version)
                    .cmp(&b_pkg.map(|pkg| &pkg.version))
            })
            .then_with(|| a.repr.cmp(&b.repr))
    };
    for parent_list in parents.values_mut() {
        parent_list.sort_by(|(a, a_kind), (b, b_kind)| {
            package_order(a, b).then_with(|| a_kind.cmp(b_kind))
        });
    }

    // A crate can be present in several versions, so the starting targets
    // need the same fixed order as the parent lists.
    let mut targets: Vec<&PackageId> = resolve
        .nodes
        .iter()
        .map(|n| &n.id)
        .filter(|id| {
            package_map
                .get(*id)
                .is_some_and(|pkg| pkg.name.as_str() == target)
        })
        .collect();
    targets.sort_by(|a, b| package_order(a, b));

    // Breadth-first over reverse edges, so completed paths come out shortest
    // first. Each queue entry is a whole path (leaf-first) rather than a bare
    // node, since the same node can sit on many distinct paths and a single
    // predecessor map could only ever reconstruct one of them.
    let mut found: Vec<Vec<PathStep>> = Vec::new();
    let mut queue: VecDeque<Vec<(&PackageId, NodeKind)>> = targets
        .iter()
        .map(|id| vec![(*id, NodeKind::Normal)])
        .collect();

    // Bounds so a pathological graph can't turn `explain` into a hang: paths
    // longer than this aren't actionable to read anyway, and the expansion
    // budget caps total work independently of shape.
    const MAX_DEPTH: usize = 24;
    let mut budget = 50_000usize;

    while let Some(path) = queue.pop_front() {
        if found.len() >= max_paths || budget == 0 {
            break;
        }
        budget -= 1;

        let (head, _) = path[0];
        if roots.contains(head) {
            found.push(
                path.iter()
                    .filter_map(|(id, kind)| {
                        let pkg = package_map.get(id)?;
                        Some(PathStep {
                            name: pkg.name.to_string(),
                            version: pkg.version.clone(),
                            kind: *kind,
                        })
                    })
                    .collect(),
            );
            continue;
        }

        if path.len() >= MAX_DEPTH {
            continue;
        }

        for (parent, edge_kind) in parents.get(head).into_iter().flatten() {
            // A path must never revisit a node it already contains: cyclic
            // dev-dependency edges are legal in Cargo, and without this the
            // walk would loop forever inside one.
            if path.iter().any(|(id, _)| id == parent) {
                continue;
            }
            let mut next = Vec::with_capacity(path.len() + 1);
            next.push((*parent, *edge_kind));
            next.extend_from_slice(&path);
            queue.push_back(next);
        }
    }

    Ok(found)
}

/// Forward edges the current `KindOptions` allow traversing, each tagged with
/// the kind of edge it is. Shared by the node builder and the path search so
/// both agree on exactly which edges exist — a path that included an edge
/// scoring never followed (or vice versa) would explain a number the report
/// didn't produce.
fn included_edges(
    resolve: &cargo_metadata::Resolve,
    kinds: KindOptions,
) -> HashMap<&PackageId, Vec<(&PackageId, NodeKind)>> {
    let mut children: HashMap<&PackageId, Vec<(&PackageId, NodeKind)>> = HashMap::new();

    for node in &resolve.nodes {
        let mut included: Vec<(&PackageId, NodeKind)> = Vec::new();

        for dep in &node.deps {
            let dep_kind = if dep
                .dep_kinds
                .iter()
                .any(|k| k.kind == DependencyKind::Normal)
            {
                Some(NodeKind::Normal)
            } else if kinds.include_build
                && dep
                    .dep_kinds
                    .iter()
                    .any(|k| k.kind == DependencyKind::Build)
            {
                Some(NodeKind::Build)
            } else if kinds.include_dev
                && dep
                    .dep_kinds
                    .iter()
                    .any(|k| k.kind == DependencyKind::Development)
            {
                Some(NodeKind::Dev)
            } else {
                None
            };

            let Some(dep_kind) = dep_kind else { continue };
            included.push((&dep.pkg, dep_kind));
        }

        children.insert(&node.id, included);
    }

    children
}

/// Returns the dependency nodes and the full resolved `cargo_metadata`
/// output — the caller needs more than just the nodes: the workspace root
/// (where `Cargo.lock` lives, for `--format sarif`'s `locations[]`) and the
/// package/workspace `[metadata]` tables (for `[package.metadata.depcheck]`
/// config, P2-5).
pub fn load(
    manifest_path: Option<&Path>,
    options: LoadOptions<'_>,
    kinds: KindOptions,
) -> Result<(Vec<DependencyNode>, cargo_metadata::Metadata)> {
    let mut cmd = MetadataCommand::new();
    if let Some(path) = manifest_path {
        cmd.manifest_path(path);
    }

    let mut extra = Vec::new();
    for features in options.features {
        extra.push(format!("--features={features}"));
    }
    if options.all_features {
        extra.push("--all-features".into());
    }
    if options.no_default_features {
        extra.push("--no-default-features".into());
    }
    if let Some(target) = options.target {
        extra.push(format!("--filter-platform={target}"));
    }
    if options.frozen {
        extra.push("--frozen".to_string());
    } else {
        if options.offline {
            extra.push("--offline".to_string());
        }
        if options.locked {
            extra.push("--locked".to_string());
        }
    }
    if !extra.is_empty() {
        cmd.other_options(extra);
    }

    let metadata = cmd.exec().context("failed to run `cargo metadata`")?;
    let nodes = from_metadata_scoped(&metadata, kinds, options.packages)?;
    Ok((nodes, metadata))
}

/// Pure transformation from a resolved `cargo metadata` graph to our own
/// `DependencyNode`s — split out from `load()` so it can be exercised
/// directly against fixture JSON in tests, with no `cargo metadata`
/// subprocess (and therefore no network) involved.
fn from_metadata_scoped(
    metadata: &cargo_metadata::Metadata,
    kinds: KindOptions,
    packages: &[String],
) -> Result<Vec<DependencyNode>> {
    let resolve = metadata
        .resolve
        .as_ref()
        .context("no dependency resolution found — is this a valid Cargo project?")?;

    let workspace_ids: HashSet<&PackageId> = metadata.workspace_members.iter().collect();
    let roots = selected_roots(metadata, packages)?;

    // Forward edges, each tagged with the kind of edge it is. Normal edges
    // are always followed; Build and Dev edges only when explicitly
    // requested, since neither ships with the built crate.
    let children = included_edges(resolve, kinds);

    // Only selected roots start at depth zero. Other members can still be
    // intermediate hops, but are never reported as external dependencies.
    let mut depth_map: HashMap<&PackageId, usize> = HashMap::new();
    let mut queue: VecDeque<(&PackageId, usize)> = VecDeque::new();

    for id in &roots {
        depth_map.insert(id, 0);
        queue.push_back((id, 0));
    }

    while let Some((id, depth)) = queue.pop_front() {
        for (dep_id, _) in children.get(id).into_iter().flatten() {
            let slot = depth_map.entry(dep_id).or_insert(usize::MAX);
            if depth + 1 < *slot {
                *slot = depth + 1;
                queue.push_back((dep_id, depth + 1));
            }
        }
    }

    // Propagate "how does this crate reach us" down from the workspace
    // roots. A package's kind is the *best* it achieves over any path, where
    // a path is only as strong as its weakest edge: reaching a crate through
    // a build-dependency makes it build-time no matter how many plain
    // `[dependencies]` edges follow, because the whole subtree hangs off a
    // build script.
    //
    // Classifying from the incoming edge alone (the previous approach) got
    // this wrong for exactly the case `--include-build` exists to surface:
    // a build-dep's own dependencies were labelled `Normal`, i.e. "ships in
    // your binary", when they only ever run at build time.
    let mut kind_map: HashMap<&PackageId, NodeKind> = HashMap::new();
    let mut kind_queue: VecDeque<&PackageId> = VecDeque::new();
    for id in &roots {
        kind_map.insert(id, NodeKind::Normal);
        kind_queue.push_back(id);
    }
    while let Some(id) = kind_queue.pop_front() {
        let reaching = kind_map[id];
        for (dep_id, edge_kind) in children.get(id).into_iter().flatten() {
            // Weakest link along this path.
            let candidate = reaching.min(*edge_kind);
            let improved = match kind_map.get(dep_id) {
                Some(existing) => candidate > *existing,
                None => true,
            };
            if improved {
                kind_map.insert(dep_id, candidate);
                kind_queue.push_back(dep_id);
            }
        }
    }

    // Reverse edges, built only from packages the BFS above actually reached.
    //
    // Building these alongside `children` (before the BFS) also counted
    // packages the kind filter excluded and `nodes.retain` later deletes: a
    // dev-only crate is dropped from the report, but its own Normal edges
    // still voted on other crates' dependent counts. That inflated both the
    // "relied on by N crates" line and the graph multiplier derived from it
    // — on this repo's own graph, for roughly half the nodes. A package
    // that isn't in the report can't be one of the dependents it counts.
    let mut parents: HashMap<&PackageId, Vec<&PackageId>> = HashMap::new();
    for (source, deps) in &children {
        let reachable = depth_map.get(source).is_some_and(|d| *d != usize::MAX);
        if !reachable {
            continue;
        }
        for (dep_id, _) in deps {
            parents.entry(dep_id).or_default().push(source);
        }
    }

    // Transitive reverse-dependency closure: for each package, every other
    // package reachable by walking `parents` upward. This is an O(V*(V+E))
    // pass, which is fine at the scale a dependency graph actually reaches
    // (hundreds, occasionally low thousands, of nodes).
    let mut transitive_dependents: HashMap<&PackageId, usize> = HashMap::new();
    for id in resolve.nodes.iter().map(|n| &n.id) {
        let mut seen: HashSet<&PackageId> = HashSet::new();
        let mut queue: VecDeque<&PackageId> =
            parents.get(id).into_iter().flatten().copied().collect();
        while let Some(p) = queue.pop_front() {
            // A dev-dependency can close a cycle. A crate is not its own
            // dependent, and its parents are already in the queue.
            if p != id && seen.insert(p) {
                queue.extend(parents.get(p).into_iter().flatten().copied());
            }
        }
        transitive_dependents.insert(id, seen.len());
    }

    let package_map: HashMap<&PackageId, &cargo_metadata::Package> =
        metadata.packages.iter().map(|p| (&p.id, p)).collect();

    let mut nodes: Vec<DependencyNode> = resolve
        .nodes
        .iter()
        .filter(|n| !workspace_ids.contains(&n.id))
        .filter_map(|n| {
            let pkg = package_map.get(&n.id)?;
            let depth = *depth_map.get(&n.id).unwrap_or(&usize::MAX);

            Some(DependencyNode {
                name: pkg.name.to_string(),
                version: pkg.version.clone(),
                is_direct: depth == 1,
                depth,
                dependent_count: parents.get(&n.id).map_or(0, |v| v.len()),
                transitive_dependent_count: transitive_dependents.get(&n.id).copied().unwrap_or(0),
                source: source_identity(pkg, metadata),
                kind: kind_map.get(&n.id).copied().unwrap_or(NodeKind::Normal),
            })
        })
        .collect();

    // Drop crates with no reachable depth — these are build-script-only deps (autocfg, cc, etc.)
    // that don't appear in the normal runtime dependency graph and aren't relevant to health scoring.
    nodes.retain(|n| n.depth != usize::MAX);

    // Sort by depth first (most foundational crates first), then alphabetically within each depth.
    nodes.sort_by(|a, b| a.depth.cmp(&b.depth).then(a.name.cmp(&b.name)));

    Ok(nodes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from_metadata(
        metadata: &cargo_metadata::Metadata,
        kinds: KindOptions,
    ) -> Result<Vec<DependencyNode>> {
        from_metadata_scoped(metadata, kinds, &[])
    }

    /// Loads a fixture workspace under `tests/fixtures/` via a real (but
    /// network-free — every dependency is a local path) `cargo metadata`
    /// invocation, so these tests exercise the exact same parsing path as
    /// production, not a hand-serialized stand-in that could drift from the
    /// real schema.
    fn load_fixture(name: &str) -> cargo_metadata::Metadata {
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
            .join("Cargo.toml");
        cargo_metadata::MetadataCommand::new()
            .manifest_path(&manifest)
            .exec()
            .unwrap_or_else(|e| panic!("fixture {name} failed to resolve: {e}"))
    }

    fn find<'a>(nodes: &'a [DependencyNode], name: &str) -> &'a DependencyNode {
        nodes
            .iter()
            .find(|n| n.name == name)
            .unwrap_or_else(|| panic!("{name} missing from graph output: {nodes:?}"))
    }

    #[test]
    fn bfs_assigns_increasing_depth_along_a_chain() {
        let metadata = load_fixture("chain");
        let nodes = from_metadata(&metadata, KindOptions::default()).unwrap();

        // The workspace member itself (chain-root) is depth 0 and is never
        // emitted — only its dependencies are.
        assert!(nodes.iter().all(|n| n.name != "chain-root"));

        let mid = find(&nodes, "chain-mid");
        let leaf = find(&nodes, "chain-leaf");
        assert_eq!(mid.depth, 1);
        assert_eq!(leaf.depth, 2);
    }

    #[test]
    fn transitive_dependent_count_includes_the_whole_upward_chain() {
        // chain-leaf's only direct parent is chain-mid, but chain-mid is
        // itself depended on by the workspace root — so breaking chain-leaf
        // has a larger blast radius (2: mid + root) than its direct count
        // (1) suggests. This is exactly the gap dependent_count alone
        // can't see, and why the graph multiplier now uses this instead.
        let metadata = load_fixture("chain");
        let nodes = from_metadata(&metadata, KindOptions::default()).unwrap();

        let mid = find(&nodes, "chain-mid");
        let leaf = find(&nodes, "chain-leaf");
        assert_eq!(mid.dependent_count, 1);
        assert_eq!(mid.transitive_dependent_count, 1);
        assert_eq!(leaf.dependent_count, 1);
        assert_eq!(
            leaf.transitive_dependent_count, 2,
            "leaf's blast radius must include both mid and the root that depends on mid"
        );
    }

    #[test]
    fn transitive_dependent_count_is_never_less_than_direct() {
        for fixture in ["chain", "dep-kinds", "multi-member"] {
            let metadata = load_fixture(fixture);
            let nodes = from_metadata(&metadata, KindOptions::default()).unwrap();
            for n in &nodes {
                assert!(
                    n.transitive_dependent_count >= n.dependent_count,
                    "{} in {fixture}: transitive {} < direct {}",
                    n.name,
                    n.transitive_dependent_count,
                    n.dependent_count
                );
            }
        }
    }

    #[test]
    fn a_crate_in_a_dev_cycle_is_not_its_own_dependent() {
        // root has a dev-dependency on helper, and helper depends on root.
        let metadata = load_fixture("dev-cycle");
        let with_dev = KindOptions {
            include_dev: true,
            ..KindOptions::default()
        };
        let nodes = from_metadata(&metadata, with_dev).unwrap();

        let helper = find(&nodes, "cycle-helper");
        assert_eq!(helper.dependent_count, 1);
        assert_eq!(helper.transitive_dependent_count, 1);

        let nodes = from_metadata(&metadata, KindOptions::default()).unwrap();
        assert!(nodes.iter().all(|n| n.name != "cycle-helper"));
    }

    #[test]
    fn direct_vs_transitive_matches_depth_one() {
        let metadata = load_fixture("chain");
        let nodes = from_metadata(&metadata, KindOptions::default()).unwrap();

        let mid = find(&nodes, "chain-mid");
        let leaf = find(&nodes, "chain-leaf");
        assert!(mid.is_direct, "depth-1 dependency must be direct");
        assert!(!leaf.is_direct, "depth-2 dependency must not be direct");
    }

    #[test]
    fn dependent_count_reflects_direct_parents_in_the_resolved_graph() {
        let metadata = load_fixture("chain");
        let nodes = from_metadata(&metadata, KindOptions::default()).unwrap();

        // chain-leaf has exactly one parent in the graph: chain-mid.
        let leaf = find(&nodes, "chain-leaf");
        assert_eq!(leaf.dependent_count, 1);
    }

    #[test]
    fn dev_and_build_only_dependencies_are_excluded() {
        let metadata = load_fixture("dep-kinds");
        let nodes = from_metadata(&metadata, KindOptions::default()).unwrap();

        assert!(
            nodes.iter().any(|n| n.name == "normal-dep"),
            "a normal dependency must be present"
        );
        assert!(
            nodes.iter().all(|n| n.name != "dev-only-dep"),
            "a dev-only dependency must not appear in the graph: {nodes:?}"
        );
        assert!(
            nodes.iter().all(|n| n.name != "build-only-dep"),
            "a build-only dependency must not appear in the graph: {nodes:?}"
        );
    }

    #[test]
    fn normal_dep_is_always_classified_normal() {
        let metadata = load_fixture("dep-kinds");
        let nodes = from_metadata(&metadata, KindOptions::default()).unwrap();
        assert_eq!(find(&nodes, "normal-dep").kind, NodeKind::Normal);
    }

    #[test]
    fn include_build_surfaces_build_only_dep_classified_as_build() {
        let metadata = load_fixture("dep-kinds");
        let nodes = from_metadata(
            &metadata,
            KindOptions {
                include_build: true,
                include_dev: false,
            },
        )
        .unwrap();

        assert_eq!(find(&nodes, "build-only-dep").kind, NodeKind::Build);
        assert!(
            nodes.iter().all(|n| n.name != "dev-only-dep"),
            "--include-build alone must not pull in dev-only deps: {nodes:?}"
        );
    }

    #[test]
    fn include_dev_surfaces_dev_only_dep_classified_as_dev() {
        let metadata = load_fixture("dep-kinds");
        let nodes = from_metadata(
            &metadata,
            KindOptions {
                include_build: false,
                include_dev: true,
            },
        )
        .unwrap();

        assert_eq!(find(&nodes, "dev-only-dep").kind, NodeKind::Dev);
        assert!(
            nodes.iter().all(|n| n.name != "build-only-dep"),
            "--include-dev alone must not pull in build-only deps: {nodes:?}"
        );
    }

    #[test]
    fn include_build_and_dev_surface_both_with_correct_kinds() {
        let metadata = load_fixture("dep-kinds");
        let nodes = from_metadata(
            &metadata,
            KindOptions {
                include_build: true,
                include_dev: true,
            },
        )
        .unwrap();

        assert_eq!(find(&nodes, "normal-dep").kind, NodeKind::Normal);
        assert_eq!(find(&nodes, "build-only-dep").kind, NodeKind::Build);
        assert_eq!(find(&nodes, "dev-only-dep").kind, NodeKind::Dev);
    }

    #[test]
    fn build_kind_propagates_to_the_whole_subtree() {
        // `bs-root --[build]--> bs-bd --[normal]--> bs-sub`
        //
        // `bs-sub` is reached by a plain `[dependencies]` edge, but the path
        // to it crosses a build-dependency, so it only ever runs at build
        // time — it does not ship in the binary. Classifying from the
        // incoming edge alone reported it as `Normal`, which is exactly
        // backwards for the supply-chain question `--include-build` exists
        // to answer.
        let metadata = load_fixture("build-subdep");
        let nodes = from_metadata(
            &metadata,
            KindOptions {
                include_build: true,
                include_dev: false,
            },
        )
        .unwrap();

        assert_eq!(find(&nodes, "bs-bd").kind, NodeKind::Build);
        assert_eq!(
            find(&nodes, "bs-sub").kind,
            NodeKind::Build,
            "a crate reached only through a build edge never ships, however \
             many normal edges follow it"
        );
    }

    #[test]
    fn a_crate_reachable_both_ways_is_classified_normal() {
        // The counterpart to the propagation test: `Normal` must still win
        // when *any* path qualifies. In `dep-kinds`, `normal-dep` hangs off
        // a plain dependency edge, so enabling build/dev traversal must not
        // downgrade it.
        let metadata = load_fixture("dep-kinds");
        let nodes = from_metadata(
            &metadata,
            KindOptions {
                include_build: true,
                include_dev: true,
            },
        )
        .unwrap();

        assert_eq!(find(&nodes, "normal-dep").kind, NodeKind::Normal);
    }

    #[test]
    fn excluded_packages_do_not_inflate_dependent_counts() {
        // `ph-dev` is a dev-only dependency of the root, so with default
        // options it is correctly excluded from the output — but it also has
        // its own Normal edge to `ph-shared`. That edge must not vote:
        // `ph-shared` has exactly one dependent in the reported graph
        // (`ph-root`), and a package absent from the report cannot be one of
        // the dependents the report counts.
        //
        // Before this was fixed, reverse edges were built from every package
        // in `resolve.nodes` rather than only the reachable ones, so
        // `ph-shared` reported 2 — inflating both the displayed count and
        // the graph multiplier derived from it.
        let metadata = load_fixture("phantom-dep");
        let nodes = from_metadata(&metadata, KindOptions::default()).unwrap();

        assert!(
            nodes.iter().all(|n| n.name != "ph-dev"),
            "dev-only dep must be excluded by default: {nodes:?}"
        );
        let shared = find(&nodes, "ph-shared");
        assert_eq!(
            shared.dependent_count, 1,
            "only ph-root is a real dependent; ph-dev is not in the graph"
        );
        assert_eq!(shared.transitive_dependent_count, 1);
    }

    #[test]
    fn including_dev_lets_the_previously_excluded_dependent_count_again() {
        // The mirror of the test above: once `--include-dev` puts `ph-dev`
        // into the graph, its edge to `ph-shared` is legitimate and must be
        // counted. This is what keeps the fix above from over-correcting
        // into simply dropping real edges.
        let metadata = load_fixture("phantom-dep");
        let nodes = from_metadata(
            &metadata,
            KindOptions {
                include_build: false,
                include_dev: true,
            },
        )
        .unwrap();

        assert!(nodes.iter().any(|n| n.name == "ph-dev"));
        let shared = find(&nodes, "ph-shared");
        assert_eq!(
            shared.dependent_count, 2,
            "ph-root and ph-dev both depend on it once dev deps are included"
        );
    }

    #[test]
    fn unreachable_packages_are_dropped_not_left_at_max_depth() {
        // dev-only-dep and build-only-dep both resolve to depth == usize::MAX
        // internally (never reached by the Normal-edges-only BFS) and must be
        // filtered out of the final output entirely, not emitted with a
        // nonsensical depth.
        let metadata = load_fixture("dep-kinds");
        let nodes = from_metadata(&metadata, KindOptions::default()).unwrap();
        assert!(nodes.iter().all(|n| n.depth != usize::MAX));
    }

    #[test]
    fn bfs_starts_from_every_workspace_member_not_just_one() {
        // Two workspace members (member-a, member-b) both depend on the
        // same path crate (mm-shared). BFS must seed from every workspace
        // root, not just the first one — otherwise mm-shared's depth or
        // dependent_count would silently miss the edge from whichever
        // member isn't treated as a root.
        let metadata = load_fixture("multi-member");
        let nodes = from_metadata(&metadata, KindOptions::default()).unwrap();

        assert!(nodes
            .iter()
            .all(|n| n.name != "member-a" && n.name != "member-b"));

        let shared = find(&nodes, "mm-shared");
        assert_eq!(shared.depth, 1, "reachable at depth 1 from either member");
        assert_eq!(
            shared.dependent_count, 2,
            "both member-a and member-b depend on it directly"
        );
        assert!(shared.is_direct);
    }

    #[test]
    fn duplicate_resolved_versions_of_the_same_crate_both_survive() {
        // graph.rs keys everything by PackageId, never by name, so two
        // versions of the same crate name must both appear as independent
        // nodes rather than one clobbering the other. Constructed by cloning
        // a real resolved graph and duplicating one package's entry at a
        // different version under a synthetic id, since a genuine
        // same-name-two-versions graph normally only arises via the crates.io
        // registry, which these fixtures deliberately avoid.
        let mut metadata = load_fixture("chain");
        let resolve = metadata.resolve.as_mut().unwrap();

        let leaf_pkg = metadata
            .packages
            .iter()
            .find(|p| p.name.as_str() == "chain-leaf")
            .unwrap()
            .clone();
        let leaf_node = resolve
            .nodes
            .iter()
            .find(|n| n.id == leaf_pkg.id)
            .unwrap()
            .clone();

        let mut dup_pkg = leaf_pkg.clone();
        let dup_id = cargo_metadata::PackageId {
            repr: format!("{}+duplicate", leaf_pkg.id.repr),
        };
        dup_pkg.id = dup_id.clone();
        dup_pkg.version = semver::Version::new(9, 9, 9);

        let mut dup_node = leaf_node.clone();
        dup_node.id = dup_id.clone();

        // Wire chain-root -> the duplicate too, so it's reachable at depth 1
        // (distinct from the original chain-leaf's depth 2), proving depth
        // and dependent_count are tracked per-PackageId, not merged by name.
        let root_id = metadata.workspace_members[0].clone();
        let root_node = resolve.nodes.iter_mut().find(|n| n.id == root_id).unwrap();
        let mut dup_dep = root_node
            .deps
            .iter()
            .find(|d| d.pkg == leaf_pkg.id)
            .cloned()
            .unwrap_or_else(|| root_node.deps[0].clone());
        dup_dep.pkg = dup_id.clone();
        root_node.deps.push(dup_dep);
        root_node.dependencies.push(dup_id);

        metadata.packages.push(dup_pkg);
        resolve.nodes.push(dup_node);

        let nodes = from_metadata(&metadata, KindOptions::default()).unwrap();
        let leaf_nodes: Vec<&DependencyNode> =
            nodes.iter().filter(|n| n.name == "chain-leaf").collect();

        assert_eq!(
            leaf_nodes.len(),
            2,
            "both versions must survive as independent nodes: {nodes:?}"
        );
        assert!(leaf_nodes
            .iter()
            .any(|n| n.version == semver::Version::new(9, 9, 9)));
        assert!(leaf_nodes
            .iter()
            .any(|n| n.version != semver::Version::new(9, 9, 9)));
    }

    #[test]
    fn dependency_paths_order_is_deterministic_when_limit_cuts_equal_length_paths() {
        // Four equal-length paths reach chain-leaf:
        //   chain-root -> {a-parent, b-parent, c-parent, chain-mid} -> chain-leaf
        // Asking for only two of them must always return the same two, in
        // the same order, however the parent lists happened to be built.
        // The extra parents are synthetic clones of chain-mid (the same
        // trick as the duplicate-version test above), inserted in
        // non-sorted order so insertion order cannot produce the result.
        let mut metadata = load_fixture("chain");

        let mid_pkg = metadata
            .packages
            .iter()
            .find(|p| p.name.as_str() == "chain-mid")
            .unwrap()
            .clone();
        let resolve = metadata.resolve.as_ref().unwrap();
        let mid_node = resolve
            .nodes
            .iter()
            .find(|n| n.id == mid_pkg.id)
            .unwrap()
            .clone();
        let root_id = metadata.workspace_members[0].clone();
        let root_dep = resolve
            .nodes
            .iter()
            .find(|n| n.id == root_id)
            .unwrap()
            .deps
            .iter()
            .find(|d| d.pkg == mid_pkg.id)
            .cloned()
            .expect("chain-root must depend on chain-mid in the fixture");

        for name in ["c-parent", "a-parent", "b-parent"] {
            let id = cargo_metadata::PackageId {
                repr: format!("{}+{name}", mid_pkg.id.repr),
            };
            let mut pkg = mid_pkg.clone();
            pkg.id = id.clone();
            pkg.name = name.parse().expect("synthetic parent name is valid");
            metadata.packages.push(pkg);

            // The cloned node already depends on chain-leaf, exactly like
            // chain-mid does; it only needs wiring under the root.
            let mut node = mid_node.clone();
            node.id = id.clone();
            let resolve = metadata.resolve.as_mut().unwrap();
            resolve.nodes.push(node);
            let root_node = resolve.nodes.iter_mut().find(|n| n.id == root_id).unwrap();
            let mut dep = root_dep.clone();
            dep.pkg = id.clone();
            dep.name = name.to_string();
            root_node.deps.push(dep);
            root_node.dependencies.push(id);
        }

        // `dependency_paths` builds fresh HashMaps on every call, and each
        // new map gets its own random iteration order, so repeating the
        // call is what would expose any remaining nondeterminism.
        for _ in 0..25 {
            let paths =
                dependency_paths(&metadata, KindOptions::default(), &[], "chain-leaf", 2).unwrap();
            let names: Vec<Vec<&str>> = paths
                .iter()
                .map(|path| path.iter().map(|step| step.name.as_str()).collect())
                .collect();
            assert_eq!(
                names,
                vec![
                    vec!["chain-root", "a-parent", "chain-leaf"],
                    vec!["chain-root", "b-parent", "chain-leaf"],
                ]
            );
        }
    }
}
