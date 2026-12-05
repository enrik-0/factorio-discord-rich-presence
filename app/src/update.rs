//! Checks whether a newer version of the app has been published.
//!
//! The mod updates itself through Factorio's mod manager, but the app
//! doesn't: without this, people stay on old versions without ever knowing.
//!
//! The check asks GitHub's Releases API at most once a day (the answer is
//! cached in the app data folder), runs on its own thread with a short
//! timeout, and fails silently: being offline must never affect the card.
//! It can be turned off with `check_updates = false` in `config.toml`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use crate::config::Config;
use crate::presence::discord::unix_now;
use crate::status::Shared;

/// Version of this build.
const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// App releases are tagged `app-vX.Y.Z`; anything else isn't the app.
const TAG_PREFIX: &str = "app-v";

/// How long a previous answer is trusted before asking GitHub again.
const CACHE_TTL_SECS: i64 = 24 * 3600;

const TIMEOUT: Duration = Duration::from_secs(10);

const CACHE_FILE: &str = "update-check.json";

/// Last version a notification was shown for: one toast per version, not
/// one per startup. Kept apart from the cache, which is rewritten daily.
const NOTIFIED_FILE: &str = "update-notified.txt";

/// A newer version than the one running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    /// Release page, where the installer is downloaded from.
    pub url: String,
}

/// Checks in the background and leaves the result in `shared` (and in the
/// log). Never blocks the caller.
pub fn spawn_check(config: &Config, shared: &std::sync::Arc<Shared>) {
    if !config.check_updates {
        debug!("update check disabled in config.toml");
        return;
    }
    let shared = std::sync::Arc::clone(shared);
    let spawned = std::thread::Builder::new()
        .name("update-check".into())
        .spawn(move || match check(cache_path().as_deref()) {
            Ok(Some(update)) => {
                info!(
                    current = CURRENT,
                    latest = %update.version,
                    url = %update.url,
                    "a new version of the app is available"
                );
                #[cfg(windows)]
                notify_once(&update, notified_path().as_deref());
                shared.update(|status| status.update = Some(update));
            }
            Ok(None) => debug!(current = CURRENT, "the app is up to date"),
            // Offline, GitHub down, rate-limited...: not worth bothering anyone.
            Err(err) => debug!(%err, "could not check for updates"),
        });
    if let Err(err) = spawned {
        debug!(%err, "could not spawn the update-check thread");
    }
}

/// Shows the Windows notification unless this version was already announced.
#[cfg(windows)]
fn notify_once(update: &UpdateInfo, notified: Option<&Path>) {
    if let Some(path) = notified {
        if !should_notify(path, &update.version) {
            debug!(version = %update.version, "update already notified");
            return;
        }
    }
    match crate::notify::update_available(update) {
        Ok(()) => {
            if let Some(path) = notified {
                if let Err(err) = std::fs::write(path, &update.version) {
                    debug!(%err, "could not remember the notified version");
                }
            }
        }
        // The tray entry is still there, so this isn't worth more than a line.
        Err(err) => info!(%err, "could not show the update notification"),
    }
}

/// `false` only if this exact version was already notified.
#[cfg_attr(
    unix,
    allow(dead_code, reason = "notifications are Windows-only for now")
)]
fn should_notify(path: &Path, version: &str) -> bool {
    std::fs::read_to_string(path)
        .map(|seen| seen.trim() != version)
        .unwrap_or(true)
}

/// Newest published version, if it's newer than this one. Uses the cached
/// answer while it's fresh.
pub fn check(cache: Option<&Path>) -> Result<Option<UpdateInfo>> {
    let now = unix_now();
    let cached = cache.and_then(read_cache);

    let latest = match cached {
        Some(entry) if now - entry.checked_at < CACHE_TTL_SECS && now >= entry.checked_at => {
            debug!("using the cached update check");
            entry.latest
        }
        _ => {
            let latest = fetch_latest()?;
            if let Some(path) = cache {
                write_cache(
                    path,
                    &CacheEntry {
                        checked_at: now,
                        latest: latest.clone(),
                    },
                );
            }
            latest
        }
    };

    Ok(latest.and_then(|release| newer_than_current(release, CURRENT)))
}

/// One line for `--check`: asks GitHub right away, skipping the cache, so it
/// also works as a test of the connection.
pub fn describe_for_check(config: &Config) -> String {
    if !config.check_updates {
        return format!("{CURRENT} (update check disabled in config.toml)");
    }
    match fetch_latest() {
        Ok(Some(latest)) => match newer_than_current(latest.clone(), CURRENT) {
            Some(update) => format!(
                "{CURRENT}, UPDATE AVAILABLE: {} → {}",
                update.version, update.url
            ),
            None => format!(
                "{CURRENT} (up to date; latest published is {})",
                latest.version
            ),
        },
        Ok(None) => format!("{CURRENT} (no app release published yet)"),
        Err(err) => format!("{CURRENT} (could not check for updates: {err:#})"),
    }
}

fn newer_than_current(release: Release, current: &str) -> Option<UpdateInfo> {
    let latest = parse_version(&release.version)?;
    let current = parse_version(current)?;
    (latest > current).then_some(UpdateInfo {
        version: release.version,
        url: release.url,
    })
}

//------------------------------------------------------------------------------
// GitHub
//------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Release {
    version: String,
    url: String,
}

/// Just the fields of GitHub's release object that matter here.
#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// `https://api.github.com/repos/<owner>/<repo>/releases`, derived from the
/// `repository` field of `Cargo.toml` so forks point at themselves.
fn releases_url() -> String {
    let repo = env!("CARGO_PKG_REPOSITORY")
        .trim_end_matches('/')
        .trim_start_matches("https://github.com/");
    format!("https://api.github.com/repos/{repo}/releases?per_page=20")
}

fn fetch_latest() -> Result<Option<Release>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();

    let body = agent
        .get(&releases_url())
        // GitHub rejects requests without a User-Agent.
        .header(
            "User-Agent",
            concat!("factorio-discord-rp/", env!("CARGO_PKG_VERSION")),
        )
        .header("Accept", "application/vnd.github+json")
        .call()
        .context("request to GitHub failed")?
        .body_mut()
        .read_to_string()
        .context("could not read GitHub's answer")?;

    let releases: Vec<GithubRelease> =
        serde_json::from_str(&body).context("unexpected answer from GitHub")?;
    Ok(pick_latest(releases))
}

/// The highest published app version. Drafts, pre-releases and tags that
/// aren't the app's are skipped.
fn pick_latest(releases: Vec<GithubRelease>) -> Option<Release> {
    releases
        .into_iter()
        .filter(|release| !release.draft && !release.prerelease)
        .filter_map(|release| {
            let version = release.tag_name.strip_prefix(TAG_PREFIX)?.to_string();
            let parsed = parse_version(&version)?;
            Some((
                parsed,
                Release {
                    version,
                    url: release.html_url,
                },
            ))
        })
        .max_by_key(|(parsed, _)| *parsed)
        .map(|(_, release)| release)
}

/// `X.Y.Z` → comparable tuple. Anything with a suffix (`-beta`...) isn't a
/// final release and doesn't parse.
fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.trim().split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

//------------------------------------------------------------------------------
// Cache
//------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize)]
struct CacheEntry {
    /// Unix seconds.
    checked_at: i64,
    /// `None` when GitHub answered but there was no app release at all.
    latest: Option<Release>,
}

fn cache_path() -> Option<PathBuf> {
    crate::paths::app_dir().ok().map(|dir| dir.join(CACHE_FILE))
}

#[cfg_attr(
    unix,
    allow(dead_code, reason = "notifications are Windows-only for now")
)]
fn notified_path() -> Option<PathBuf> {
    crate::paths::app_dir()
        .ok()
        .map(|dir| dir.join(NOTIFIED_FILE))
}

fn read_cache(path: &Path) -> Option<CacheEntry> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_cache(path: &Path, entry: &CacheEntry) {
    if let Ok(text) = serde_json::to_string(entry) {
        if let Err(err) = std::fs::write(path, text) {
            debug!(%err, "could not save the update check");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn github(tag: &str) -> GithubRelease {
        GithubRelease {
            tag_name: tag.into(),
            html_url: format!("https://github.com/x/y/releases/tag/{tag}"),
            draft: false,
            prerelease: false,
        }
    }

    fn release(version: &str) -> Release {
        Release {
            version: version.into(),
            url: format!("https://github.com/x/y/releases/tag/app-v{version}"),
        }
    }

    #[test]
    fn versions_compare_numerically_not_as_text() {
        assert!(parse_version("0.10.0") > parse_version("0.9.9"));
        assert_eq!(parse_version("1.2.3"), Some((1, 2, 3)));
    }

    #[test]
    fn suffixed_or_malformed_versions_are_ignored() {
        assert_eq!(parse_version("0.8.0-beta"), None);
        assert_eq!(parse_version("0.8"), None);
        assert_eq!(parse_version("0.8.0.1"), None);
        assert_eq!(parse_version("latest"), None);
    }

    #[test]
    fn the_highest_app_release_wins_whatever_the_order() {
        let latest = pick_latest(vec![
            github("app-v0.7.0"),
            github("app-v0.10.1"),
            github("app-v0.9.0"),
        ]);
        assert_eq!(latest.map(|r| r.version), Some("0.10.1".into()));
    }

    #[test]
    fn mod_tags_drafts_and_prereleases_are_skipped() {
        let mut draft = github("app-v9.0.0");
        draft.draft = true;
        let mut pre = github("app-v8.0.0");
        pre.prerelease = true;
        let latest = pick_latest(vec![github("v5.0.0"), draft, pre, github("app-v0.7.0")]);
        assert_eq!(latest.map(|r| r.version), Some("0.7.0".into()));
    }

    #[test]
    fn no_app_release_means_nothing_to_offer() {
        assert_eq!(pick_latest(vec![github("v0.6.0")]), None);
    }

    #[test]
    fn only_a_strictly_newer_version_is_offered() {
        assert!(newer_than_current(release("0.8.0"), "0.7.0").is_some());
        assert!(newer_than_current(release("0.7.0"), "0.7.0").is_none());
        assert!(newer_than_current(release("0.6.9"), "0.7.0").is_none());
    }

    #[test]
    fn a_fresh_cache_answers_without_the_network() {
        let dir = std::env::temp_dir().join(format!("fdrp-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(CACHE_FILE);
        write_cache(
            &path,
            &CacheEntry {
                checked_at: unix_now(),
                latest: Some(release("999.0.0")),
            },
        );

        // A fresh entry is trusted, so this never touches the network.
        let update = check(Some(&path)).unwrap().unwrap();
        assert_eq!(update.version, "999.0.0");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_version_is_notified_only_once() {
        let dir = std::env::temp_dir().join(format!("fdrp-notified-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(NOTIFIED_FILE);

        // Never notified → yes.
        assert!(should_notify(&path, "0.8.0"));
        std::fs::write(&path, "0.8.0").unwrap();
        // Same version again → no; a newer one → yes.
        assert!(!should_notify(&path, "0.8.0"));
        assert!(should_notify(&path, "0.9.0"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_releases_url_comes_from_the_repository() {
        assert!(releases_url().starts_with("https://api.github.com/repos/"));
        assert!(releases_url().ends_with("/releases?per_page=20"));
        assert!(!releases_url().contains("github.com/https"));
    }
}
