use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use anyhow::{Context, Result};
use futures_util::{stream, StreamExt};
use jiff::Timestamp;
use reqwest::Client;
use semver::Version;
use tame_index::index::{AsyncRemoteSparseIndex, FileLock};
use tame_index::utils::flock::{LockError, LockOptions};
use tame_index::{IndexKrate, IndexLocation, IndexUrl, SparseIndex};

/// Derived from `Cargo.toml`'s `repository` field so the contact URL can
/// never drift from the real repo.
const USER_AGENT: &str = concat!(
    "cargo-depcheck/",
    env!("CARGO_PKG_VERSION"),
    " (+",
    env!("CARGO_PKG_REPOSITORY"),
    ")"
);

/// A single request to the sparse index gets every version at once, so a
/// generous per-crate timeout still keeps a stuck request from hanging the
/// whole run.
const PER_CRATE_TIMEOUT: Duration = Duration::from_secs(20);

/// Deadline for the whole queue including requests waiting for a slot.
const BATCH_TIMEOUT: Duration = Duration::from_secs(60);

/// Reads `BATCH_TIMEOUT`, unless overridden for tests. A hardcoded 60s bound
/// makes any test that deliberately breaks the network take a full minute;
/// this override lets those tests exercise the exact same timeout path in a
/// few seconds without weakening the production default at all.
fn batch_timeout() -> Duration {
    std::env::var("CARGO_DEPCHECK_TEST_BATCH_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .map(Duration::from_millis)
        .unwrap_or(BATCH_TIMEOUT)
}

#[derive(Debug, Clone)]
pub struct Metadata {
    /// Highest version in the index, including yanked and pre-release.
    pub newest_version: Version,
    /// Highest non-yanked, non-prerelease version — the upgrade target.
    pub max_stable_version: Option<Version>,
    /// All non-yanked, non-prerelease releases, sorted ascending. Retained so
    /// lockfile upgrades can select the newest release without crossing the
    /// currently resolved version's Cargo compatibility boundary.
    pub stable_versions: Vec<Version>,
    /// The most recent publish time across every version of the crate — the
    /// maintenance signal. Sourced per-version from the sparse index's
    /// `pubtime` field, unlike the old crates.io JSON API's crate-level
    /// `updated_at`, which was bumped by yanks and metadata edits and
    /// couldn't distinguish "abandoned" from "stable and old."
    pub updated_at: Option<Timestamp>,
    /// Every version of this crate that has been yanked.
    pub yanked_versions: Vec<Version>,
}

impl Metadata {
    /// The version a user should be on: stable if available, otherwise newest.
    pub fn latest_stable(&self) -> &Version {
        self.max_stable_version
            .as_ref()
            .unwrap_or(&self.newest_version)
    }

    pub fn is_yanked(&self, version: &Version) -> bool {
        self.yanked_versions.contains(version)
    }

    pub fn latest_compatible(&self, have: &Version) -> Option<&Version> {
        self.stable_versions
            .iter()
            .rev()
            .find(|candidate| cargo_compatible(have, candidate))
    }
}

pub(crate) fn cargo_compatible(have: &Version, candidate: &Version) -> bool {
    if candidate <= have {
        return false;
    }
    if have.major > 0 {
        candidate.major == have.major
    } else if have.minor > 0 {
        candidate.major == 0 && candidate.minor == have.minor
    } else {
        // Under Cargo's caret rules every 0.0.z patch is its own
        // compatibility line, so no distinct version is eligible.
        false
    }
}

/// Per-crate fetch results, keyed by crate name.
pub type FetchResults = BTreeMap<String, Result<Option<Metadata>>>;

/// Abstracts "fetch registry metadata for a set of crate names" so callers
/// don't depend on `tame_index` directly, and so a fixture-backed
/// implementation can stand in for tests without HTTP mocking.
pub trait IndexSource: Send + Sync {
    fn fetch<'a>(
        &'a self,
        names: BTreeSet<String>,
    ) -> Pin<Box<dyn Future<Output = FetchResults> + Send + 'a>>;
}

/// The real registry: cargo's sparse index, sharing the same on-disk cache
/// as the user's own `~/.cargo` installation. No crates.io rate limit
/// applies to the sparse index — see https://crates.io/data-access, which
/// lists it first and states plainly that no rate limits are required.
pub struct SparseRegistry {
    remote: AsyncRemoteSparseIndex,
    offline: bool,
}

impl SparseRegistry {
    pub fn new(offline: bool) -> Result<Self> {
        let url = IndexUrl::crates_io(None, None, None)
            .context("failed to resolve the crates.io index URL")?;
        let index = SparseIndex::new(IndexLocation::new(url))
            .context("failed to open the local sparse index cache")?;
        let client = build_client()?;
        Ok(Self {
            remote: AsyncRemoteSparseIndex::new(index, client),
            offline,
        })
    }

    // Cargo metadata briefly takes the exclusive lock. Give concurrent
    // commands a chance to finish without blocking a Tokio worker.
    async fn lock(options: LockOptions<'_>, budget: Duration) -> Result<FileLock> {
        let shared = options.shared();
        let deadline = tokio::time::Instant::now() + budget;
        let mut delay = Duration::from_millis(25);
        loop {
            match shared.try_lock() {
                Err(tame_index::Error::Lock(err))
                    if matches!(err.source, LockError::Contested)
                        && tokio::time::Instant::now() < deadline =>
                {
                    tokio::time::sleep_until(deadline.min(tokio::time::Instant::now() + delay))
                        .await;
                    delay = (delay * 2).min(Duration::from_millis(250));
                }
                result => return result.context("failed to lock cargo's package cache"),
            }
        }
    }

    async fn package_lock(&self) -> Result<FileLock> {
        let options = LockOptions::cargo_package_lock(None)
            .context("failed to configure cargo's package cache lock")?;
        Self::lock(options, Duration::from_secs(2)).await
    }
}

impl IndexSource for SparseRegistry {
    fn fetch<'a>(
        &'a self,
        names: BTreeSet<String>,
    ) -> Pin<Box<dyn Future<Output = FetchResults> + Send + 'a>> {
        Box::pin(async move {
            if names.is_empty() {
                return BTreeMap::new();
            }
            let lock = match self.package_lock().await {
                Ok(lock) => lock,
                Err(err) => {
                    return names
                        .into_iter()
                        .map(|name| {
                            (
                                name,
                                Err(anyhow::anyhow!("{err:#}").context("cache lock unavailable")),
                            )
                        })
                        .collect();
                }
            };

            if self.offline {
                return names
                    .into_iter()
                    .map(|name| {
                        let result = fetch_cached(&self.remote, &name, &lock);
                        (name, result)
                    })
                    .collect();
            }

            let lock = &lock;
            collect_batch(names, batch_timeout(), |name| async move {
                let krate = self
                    .remote
                    .krate_async(name.as_str().try_into()?, true, lock)
                    .await
                    .context("sparse index request failed")?;
                krate.as_ref().map(to_metadata).transpose()
            })
            .await
        })
    }
}

// Drop outstanding requests at the deadline while preserving every completed result.
async fn collect_batch<F, Fut>(names: BTreeSet<String>, timeout: Duration, fetch: F) -> FetchResults
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Result<Option<Metadata>>>,
{
    let mut pending = names.clone();
    let mut results = FetchResults::new();
    let requests = stream::iter(names)
        .map(|name| {
            let request = fetch(name.clone());
            async move {
                let result = tokio::time::timeout(PER_CRATE_TIMEOUT, request)
                    .await
                    .context("registry request timed out")
                    .and_then(|v| v);
                (name, result)
            }
        })
        .buffer_unordered(16);
    tokio::pin!(requests);
    let deadline = tokio::time::Instant::now() + timeout;
    while let Ok(Some((name, result))) = tokio::time::timeout_at(deadline, requests.next()).await {
        pending.remove(&name);
        results.insert(name, result);
    }
    for name in pending {
        results.insert(
            name,
            Err(anyhow::anyhow!(
                "sparse index request did not complete within {timeout:?}"
            )),
        );
    }
    results
}

#[tokio::test]
async fn partial_batch_preserves_completed_work_and_marks_only_slow_requests() {
    let names = BTreeSet::from(["slow".into(), "fast".into(), "failed".into()]);
    let results = collect_batch(names, Duration::from_millis(50), |name| async move {
        match name.as_str() {
            "slow" => std::future::pending().await,
            "failed" => anyhow::bail!("original error"),
            _ => Ok(None),
        }
    })
    .await;
    assert!(matches!(results["fast"], Ok(None)));
    assert_eq!(
        results["failed"].as_ref().unwrap_err().to_string(),
        "original error"
    );
    assert!(results["slow"]
        .as_ref()
        .unwrap_err()
        .to_string()
        .contains("did not complete"));
}

fn fetch_cached(
    remote: &AsyncRemoteSparseIndex,
    name: &str,
    lock: &FileLock,
) -> Result<Option<Metadata>> {
    let krate_name = name
        .try_into()
        .map_err(|err| anyhow::anyhow!("{err}"))
        .context("invalid crate name")?;
    let krate = remote
        .cached_krate(krate_name, lock)
        .map_err(|err| anyhow::anyhow!("{err}"))
        .context("failed to read the local index cache")?;

    // A cache miss offline is *missing data*, not "this crate isn't
    // published". Online, `Ok(None)` genuinely means the index returned 404;
    // offline it only means we have never fetched this crate here. Returning
    // `Ok(None)` for both made every uncached crate look successfully
    // checked-and-clean: no degraded warning, exit 0, and a years-stale
    // dependency scored as healthy because version-lag and maintenance both
    // fall back to zero without metadata. An empty index cache would report
    // an entire tree as perfect.
    let Some(krate) = krate else {
        anyhow::bail!(
            "{name} is not in the local index cache — run without --offline once to populate it"
        );
    };
    to_metadata(&krate).map(Some)
}

fn to_metadata(krate: &IndexKrate) -> Result<Metadata> {
    let newest_version = Version::parse(krate.highest_version().version.as_str())
        .context("invalid version in index")?;

    let mut stable_versions: Vec<Version> = krate
        .versions
        .iter()
        .filter(|v| !v.is_yanked())
        .map(|v| Version::parse(v.version.as_str()).context("invalid stable version in index"))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .filter(|v| v.pre.is_empty())
        .collect();
    stable_versions.sort();
    stable_versions.dedup();
    let max_stable_version = stable_versions.last().cloned();

    // Most recent publish across every version, not just the highest-semver
    // one — a patch release on an old branch can be the most recent activity.
    let updated_at = krate
        .versions
        .iter()
        .filter_map(|v| v.pubtime.as_deref())
        .filter_map(|t| t.parse::<Timestamp>().ok())
        .max();

    let yanked_versions = krate
        .versions
        .iter()
        .filter(|v| v.is_yanked())
        .filter_map(|v| Version::parse(v.version.as_str()).ok())
        .collect();

    Ok(Metadata {
        newest_version,
        max_stable_version,
        stable_versions,
        updated_at,
        yanked_versions,
    })
}

fn build_client() -> Result<Client> {
    Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .context("failed to build HTTP client")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn cache_lock_waits_for_short_contention_but_gives_up_when_busy() {
        let dir = tempfile::tempdir().unwrap();
        let root = tame_index::PathBuf::from_path_buf(dir.path().to_owned()).unwrap();
        let options = || LockOptions::cargo_package_lock(Some(root.clone())).unwrap();
        let writer = options().exclusive(false).try_lock().unwrap();
        assert!(SparseRegistry::lock(options(), Duration::from_millis(30))
            .await
            .is_err());
        let (reader, ()) = tokio::join!(
            SparseRegistry::lock(options(), Duration::from_secs(2)),
            async {
                tokio::time::sleep(Duration::from_millis(10)).await;
                drop(writer);
            }
        );
        assert!(reader.is_ok());
    }

    #[test]
    fn user_agent_matches_the_real_repository() {
        assert!(USER_AGENT.contains(env!("CARGO_PKG_REPOSITORY")));
        assert!(!USER_AGENT.contains("debarajrout"));
    }

    /// An offline lookup for a crate with no local cache entry must come
    /// back as an *error*, not as `Ok(None)`.
    ///
    /// `Ok(None)` is how the online path reports a real 404, and `main.rs`
    /// treats it as "checked, nothing to report". Reusing it for an offline
    /// cache miss made every uncached crate look clean: no degraded warning,
    /// exit 0, and — because `score::compute` falls back to zero for both
    /// version lag and maintenance without metadata — a stale dependency
    /// scored as healthy. Against a cold cache that turns an entire
    /// dependency tree into a false all-clear.
    ///
    /// Uses the real `CARGO_HOME` (so cargo's package-cache lock behaves as
    /// in production) with a name no cache will ever hold. Needs no network:
    /// the offline path only reads local files.
    #[tokio::test]
    async fn offline_cache_miss_is_an_error_not_a_silent_success() {
        let name = "cargo-depcheck-nonexistent-crate-for-offline-cache-test";
        let index = SparseRegistry::new(true).unwrap();
        let names: std::collections::BTreeSet<String> = [name.to_string()].into_iter().collect();

        let (returned, outcome) = index
            .fetch(names)
            .await
            .into_iter()
            .next()
            .expect("one result");

        assert_eq!(returned, name);
        assert!(
            outcome.is_err(),
            "an uncached crate must degrade the run, not report as checked-and-absent: {outcome:?}"
        );
    }

    #[test]
    fn latest_stable_prefers_stable_over_newest() {
        let meta = Metadata {
            newest_version: Version::new(2, 0, 0),
            max_stable_version: Some(Version::new(1, 5, 0)),
            stable_versions: vec![Version::new(1, 5, 0)],
            updated_at: Some(Timestamp::now()),
            yanked_versions: Vec::new(),
        };
        assert_eq!(meta.latest_stable(), &Version::new(1, 5, 0));
    }

    #[test]
    fn latest_stable_falls_back_to_newest_when_no_stable_exists() {
        let meta = Metadata {
            newest_version: Version::new(2, 0, 0),
            max_stable_version: None,
            stable_versions: Vec::new(),
            updated_at: Some(Timestamp::now()),
            yanked_versions: Vec::new(),
        };
        assert_eq!(meta.latest_stable(), &Version::new(2, 0, 0));
    }

    #[test]
    fn is_yanked_checks_the_yanked_list() {
        let meta = Metadata {
            newest_version: Version::new(1, 0, 0),
            max_stable_version: None,
            stable_versions: Vec::new(),
            updated_at: Some(Timestamp::now()),
            yanked_versions: vec![Version::new(0, 9, 0)],
        };
        assert!(meta.is_yanked(&Version::new(0, 9, 0)));
        assert!(!meta.is_yanked(&Version::new(1, 0, 0)));
    }

    #[test]
    fn latest_compatible_obeys_cargo_caret_lines() {
        let meta = Metadata {
            newest_version: Version::new(2, 0, 0),
            max_stable_version: Some(Version::new(2, 0, 0)),
            stable_versions: vec![
                Version::new(0, 2, 1),
                Version::new(0, 2, 9),
                Version::new(0, 3, 0),
                Version::new(1, 0, 0),
                Version::new(1, 9, 0),
                Version::new(2, 0, 0),
            ],
            updated_at: Some(Timestamp::now()),
            yanked_versions: Vec::new(),
        };
        assert_eq!(
            meta.latest_compatible(&Version::new(1, 0, 0)),
            Some(&Version::new(1, 9, 0))
        );
        assert_eq!(
            meta.latest_compatible(&Version::new(0, 2, 1)),
            Some(&Version::new(0, 2, 9))
        );
        assert_eq!(meta.latest_compatible(&Version::new(0, 0, 1)), None);
    }

    #[test]
    fn to_metadata_picks_max_pubtime_not_highest_semver_version() {
        let mut old_but_recent = IndexKrate {
            versions: vec![
                fake_version("1.0.0", "2020-01-01T00:00:00Z", false),
                fake_version("0.9.0", "2026-01-01T00:00:00Z", false),
            ],
        };
        old_but_recent
            .versions
            .sort_by(|a, b| a.version.cmp(&b.version));

        let meta = to_metadata(&old_but_recent).unwrap();
        assert_eq!(meta.updated_at.unwrap().to_string(), "2026-01-01T00:00:00Z");
    }

    #[test]
    fn missing_publish_dates_are_unknown() {
        let mut version = fake_version("1.2.3", "invalid", false);
        version.pubtime = None;
        let data = IndexKrate {
            versions: vec![version, fake_version("1.2.4", "invalid", false)],
        };
        assert!(to_metadata(&data).unwrap().updated_at.is_none());
    }
    #[test]
    fn to_metadata_excludes_yanked_from_max_stable_version() {
        let krate = IndexKrate {
            versions: vec![
                fake_version("1.0.0", "2020-01-01T00:00:00Z", false),
                fake_version("2.0.0", "2021-01-01T00:00:00Z", true),
            ],
        };
        let meta = to_metadata(&krate).unwrap();
        assert_eq!(meta.max_stable_version, Some(Version::new(1, 0, 0)));
        assert_eq!(meta.newest_version, Version::new(2, 0, 0));
        assert!(meta.is_yanked(&Version::new(2, 0, 0)));
    }

    fn fake_version(version: &str, pubtime: &str, yanked: bool) -> tame_index::IndexVersion {
        let mut v = tame_index::IndexVersion::fake("test-crate", version);
        v.yanked = yanked;
        v.pubtime = Some(pubtime.into());
        v
    }
}
