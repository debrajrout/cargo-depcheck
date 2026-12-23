use anyhow::{Context, Result};
use rustsec::advisory::Advisory;
use rustsec::database::Query;
use rustsec::{Collection, Database, Repository};
use semver::Version;
use std::{path::Path, time::Duration};
use tame_index::{index::FileLock, utils::flock::LockOptions};

/// Fetch the RustSec advisory database from GitHub, refreshing the local cache when stale.
pub fn load() -> Result<Database> {
    Repository::fetch_default_repo().context("failed to fetch RustSec advisory database")?;
    load_cached()
}

// RustSec holds its exclusive lock during checkout but drops it before parsing.
// Hold the matching shared lock from repository open through the final read.
fn cache_read_lock(path: &Path) -> Result<Option<FileLock>> {
    let lock = tame_index::Path::from_path(path)
        .context("invalid advisory cache path")?
        .with_extension("lock");
    // A manually provisioned, read-only clone may have no RustSec lock file.
    if !lock.try_exists()? {
        return Ok(None);
    }
    LockOptions::new(&lock)
        .shared()
        .lock(|_| Some(Duration::from_secs(30)))
        .map(Some)
        .context("failed to acquire RustSec advisory cache read lock")
}

#[test]
fn advisory_readers_share_the_cache_but_exclude_refreshes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("advisory-db");
    assert!(cache_read_lock(&path).unwrap().is_none());
    let lock = tame_index::Path::from_path(&path)
        .unwrap()
        .with_extension("lock");
    let writer = LockOptions::new(&lock).exclusive(false);
    drop(writer.try_lock().unwrap());
    let first = cache_read_lock(&path).unwrap().unwrap();
    let second = cache_read_lock(&path).unwrap().unwrap();
    assert!(writer.try_lock().is_err());
    drop((first, second));
    assert!(writer.try_lock().is_ok());
}

/// Open the locally cached advisory database without contacting the network.
///
/// Goes through `Repository::open` + `Database::load_from_repo` rather than
/// the simpler `Database::open`, purely so `commit_hash()` below still has
/// something to report for `--no-fetch` runs — both read the same on-disk
/// checkout, neither touches the network.
pub fn load_cached() -> Result<Database> {
    let path = Repository::default_path();
    let _guard = cache_read_lock(&path)?;
    let repo = Repository::open(&path).with_context(|| {
        format!(
            "failed to open cached advisory database at {} — run without --no-fetch first",
            path.display()
        )
    })?;
    Database::load_from_repo(&repo).context("failed to load advisories from cached repository")
}

/// SHA-1 of the advisory database's HEAD commit, for provenance in JSON
/// output. `None` only if the underlying git metadata couldn't be read.
pub fn commit_hash(db: &Database) -> Option<String> {
    db.latest_commit()
        .map(|commit| commit.commit_id.to_string())
}

/// Query advisories affecting a specific crate name and resolved version.
///
/// Includes vulnerability advisories and informational ones (e.g. unmaintained).
pub fn lookup(db: &Database, name: &str, version: &Version) -> Vec<Advisory> {
    let Ok(package_name) = name.parse::<rustsec::package::Name>() else {
        return Vec::new();
    };

    let query = Query::new()
        .collection(Collection::Crates)
        .withdrawn(false)
        .package_name(package_name)
        .package_version(version.clone());

    db.query(&query).into_iter().cloned().collect()
}

pub fn meets_policy(
    severity: Option<rustsec::advisory::Severity>,
    minimum: crate::cli::SecurityLevel,
) -> bool {
    use crate::cli::SecurityLevel as Level;
    use rustsec::advisory::Severity;
    let level = match severity {
        Some(Severity::Critical) => Level::Critical,
        Some(Severity::High) => Level::High,
        Some(Severity::Medium) => Level::Medium,
        Some(Severity::Low) => Level::Low,
        Some(Severity::None) | None => return true,
    };
    level >= minimum
}

#[test]
fn security_gate_is_independent_of_health_score() {
    use crate::cli::SecurityLevel as Level;
    use rustsec::advisory::Severity;
    assert!(meets_policy(Some(Severity::Critical), Level::Critical));
    assert!(meets_policy(Some(Severity::High), Level::High));
    assert!(!meets_policy(Some(Severity::Medium), Level::High));
    assert!(meets_policy(None, Level::Critical));
}

pub fn age_seconds(db: &Database, now: jiff::Timestamp) -> Option<u64> {
    let committed = db.latest_commit()?.timestamp.unix_timestamp();
    u64::try_from(now.as_second().saturating_sub(committed)).ok()
}

pub fn fresh(age: Option<u64>, hours: u32) -> bool {
    age.is_some_and(|s| s <= u64::from(hours) * 3600)
}

#[test]
fn advisory_age_requires_a_known_timestamp_within_limit() {
    assert!(fresh(Some(3600), 1));
    assert!(!fresh(Some(3601), 1));
    assert!(!fresh(None, 1));
}
