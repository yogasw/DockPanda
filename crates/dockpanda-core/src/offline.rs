//! Offline support: what a profile may cache for an app, how much, and what the
//! connection state is. Everything here is pure or works on a plain directory,
//! so it is unit tested without a webview.
//!
//! Why a host cache and not only service workers: whether a page's service worker
//! registers and survives restarts depends on the platform webview (WebView2 and
//! Android WebView support them, WKWebView only for app-bound domains, WebKitGTK
//! depends on its version) and on the page shipping one. DockPanda cannot install
//! a worker for a page it does not control, so it keeps its own small per-profile
//! cache of the app's start page and same-origin static files.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};
use url::Url;
use uuid::Uuid;

/// Default size cap of one profile's cache.
pub const DEFAULT_CACHE_BYTES: u64 = 32 * 1024 * 1024;
/// Largest single file that is cached.
pub const MAX_ENTRY_BYTES: u64 = 4 * 1024 * 1024;
/// Most files kept per profile.
pub const MAX_ENTRIES: usize = 400;
/// The host name WebView2 gives the offline copy's private scheme (`dpcache`);
/// the other webviews use `dpcache://localhost`.
pub const SNAPSHOT_SCHEME_HOST: &str = "dpcache.localhost";
/// Most remembered redirects of start pages per profile.
pub const MAX_ALIASES: usize = 64;

/// The key of one cached URL for one profile: the fragment never matters, the
/// query does (hashed asset URLs), and two profiles never share a key.
pub fn cache_key(profile: Uuid, url: &str) -> Option<String> {
    let mut parsed = Url::parse(url).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return None;
    }
    parsed.set_fragment(None);
    let mut hash = Sha256::new();
    hash.update(profile.as_bytes());
    hash.update([0]);
    hash.update(parsed.as_str().as_bytes());
    Some(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Content types worth keeping: the page itself and its static files. API
/// answers (`application/json`) are never cached, they would show stale data.
pub fn cacheable_type(content_type: &str) -> bool {
    let kind = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    matches!(
        kind.as_str(),
        "text/html"
            | "text/css"
            | "text/javascript"
            | "application/javascript"
            | "application/manifest+json"
            | "image/png"
            | "image/jpeg"
            | "image/gif"
            | "image/webp"
            | "image/svg+xml"
            | "image/x-icon"
            | "image/vnd.microsoft.icon"
            | "font/woff"
            | "font/woff2"
            | "font/ttf"
            | "font/otf"
    )
}

/// May this response be stored? Same origin as the app, a plain GET answer, a
/// static content type, and small.
pub fn should_cache(app_origin: &str, url: &str, content_type: &str, size: u64) -> bool {
    let Ok(parsed) = Url::parse(url) else {
        return false;
    };
    parsed.origin().ascii_serialization() == app_origin
        && matches!(parsed.scheme(), "http" | "https")
        && cacheable_type(content_type)
        && size > 0
        && size <= MAX_ENTRY_BYTES
}

/// One cached file's record.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CacheEntry {
    pub url: String,
    pub content_type: String,
    pub size: u64,
    /// Unix seconds of the last write or read, for eviction.
    pub used_at: u64,
}

/// The index of one profile's cache. It enforces the size and count caps by
/// evicting the least recently used files.
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CacheIndex {
    entries: BTreeMap<String, CacheEntry>,
    /// Where an address the app was opened from ended up (a start page that
    /// redirects), keyed like `entries`.
    #[serde(default)]
    aliases: BTreeMap<String, String>,
}

impl CacheIndex {
    pub fn total_bytes(&self) -> u64 {
        self.entries.values().map(|e| e.size).sum()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, key: &str) -> Option<&CacheEntry> {
        self.entries.get(key)
    }

    /// Adds or replaces an entry, then evicts until the caps hold. Returns the
    /// keys that were evicted so their files can be deleted.
    pub fn insert(&mut self, key: String, entry: CacheEntry, max_bytes: u64) -> Vec<String> {
        self.entries.insert(key.clone(), entry);
        let mut evicted = Vec::new();
        while (self.total_bytes() > max_bytes || self.entries.len() > MAX_ENTRIES)
            && self.entries.len() > 1
        {
            let oldest = self
                .entries
                .iter()
                .filter(|(k, _)| **k != key)
                .min_by_key(|(_, e)| e.used_at)
                .map(|(k, _)| k.clone());
            match oldest {
                Some(k) => {
                    self.entries.remove(&k);
                    evicted.push(k);
                }
                None => break,
            }
        }
        evicted
    }

    /// Marks a hit, so it is evicted later.
    pub fn touch(&mut self, key: &str, now: u64) {
        if let Some(entry) = self.entries.get_mut(key) {
            entry.used_at = now;
        }
    }
}

/// The cache of every profile, as files under one directory:
/// `<root>/<profile>/index.json` and one file per key.
#[derive(Debug, Clone)]
pub struct DiskCache {
    root: PathBuf,
    max_bytes: u64,
}

impl DiskCache {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            max_bytes: DEFAULT_CACHE_BYTES,
        }
    }

    pub fn with_max_bytes(mut self, max_bytes: u64) -> Self {
        self.max_bytes = max_bytes;
        self
    }

    fn dir(&self, profile: Uuid) -> PathBuf {
        self.root.join(profile.to_string())
    }

    fn load_index(&self, profile: Uuid) -> CacheIndex {
        fs::read(self.dir(profile).join("index.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn save_index(&self, profile: Uuid, index: &CacheIndex) -> io::Result<()> {
        let dir = self.dir(profile);
        fs::create_dir_all(&dir)?;
        let bytes = serde_json::to_vec(index).map_err(io::Error::other)?;
        fs::write(dir.join("index.json"), bytes)
    }

    /// Stores a response. Anything that fails the rules is refused with `Ok(false)`.
    pub fn store(
        &self,
        profile: Uuid,
        app_origin: &str,
        url: &str,
        content_type: &str,
        body: &[u8],
        now: u64,
    ) -> io::Result<bool> {
        let Some(key) = cache_key(profile, url) else {
            return Ok(false);
        };
        if !should_cache(app_origin, url, content_type, body.len() as u64) {
            return Ok(false);
        }
        let mut index = self.load_index(profile);
        fs::create_dir_all(self.dir(profile))?;
        fs::write(self.dir(profile).join(&key), body)?;
        let evicted = index.insert(
            key,
            CacheEntry {
                url: url.to_owned(),
                content_type: content_type.to_owned(),
                size: body.len() as u64,
                used_at: now,
            },
            self.max_bytes,
        );
        for key in evicted {
            let _ = fs::remove_file(self.dir(profile).join(key));
        }
        self.save_index(profile, &index)?;
        Ok(true)
    }

    /// The stored body and content type for a URL, if any.
    pub fn read(&self, profile: Uuid, url: &str, now: u64) -> Option<(Vec<u8>, String)> {
        let key = cache_key(profile, url)?;
        let mut index = self.load_index(profile);
        let entry = index.get(&key)?.clone();
        let body = fs::read(self.dir(profile).join(&key)).ok()?;
        index.touch(&key, now);
        let _ = self.save_index(profile, &index);
        Some((body, entry.content_type))
    }

    /// Remembers that opening `from` led to `to` (a start page that redirects to
    /// its real page), so the offline copy of `to` can stand in for `from`.
    pub fn set_alias(&self, profile: Uuid, from: &str, to: &str) -> io::Result<()> {
        let (Some(key), Some(_)) = (cache_key(profile, from), cache_key(profile, to)) else {
            return Ok(());
        };
        let mut index = self.load_index(profile);
        if !index.aliases.contains_key(&key) && index.aliases.len() >= MAX_ALIASES {
            if let Some(first) = index.aliases.keys().next().cloned() {
                index.aliases.remove(&first);
            }
        }
        index.aliases.insert(key, to.to_owned());
        self.save_index(profile, &index)
    }

    /// The address whose copy stands in for `url`: where an earlier visit of `url`
    /// ended up, or `url` itself.
    pub fn resolve(&self, profile: Uuid, url: &str) -> String {
        cache_key(profile, url)
            .and_then(|key| self.load_index(profile).aliases.get(&key).cloned())
            .unwrap_or_else(|| url.to_owned())
    }

    /// Is this URL cached? Unlike `read`, it does not count as a use.
    pub fn contains(&self, profile: Uuid, url: &str) -> bool {
        cache_key(profile, url).is_some_and(|key| {
            self.load_index(profile).get(&key).is_some() && self.dir(profile).join(key).is_file()
        })
    }

    /// Bytes this profile's cache holds.
    pub fn size(&self, profile: Uuid) -> u64 {
        self.load_index(profile).total_bytes()
    }

    /// The "clear cache" action: forgets everything one profile cached.
    pub fn clear(&self, profile: Uuid) -> io::Result<()> {
        match fs::remove_dir_all(self.dir(profile)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

/// Does a `Cache-Control` header allow keeping the response? `no-store` means
/// the server asked for no copy on disk, so none is made.
pub fn allows_storage(cache_control: Option<&str>) -> bool {
    !cache_control.is_some_and(|value| {
        value
            .split(',')
            .any(|directive| directive.trim().eq_ignore_ascii_case("no-store"))
    })
}

/// The URLs worth fetching for the offline copy after a page loaded: the start
/// page first, then the same-origin files the page reported (absolute or relative
/// to the start page), once each, never more than [`MAX_ENTRIES`].
pub fn fill_urls(app_origin: &str, start_url: &str, reported: &[String]) -> Vec<String> {
    let Ok(start) = Url::parse(start_url) else {
        return Vec::new();
    };
    let own = |url: &Url| {
        matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.origin().ascii_serialization() == app_origin
    };
    let mut start = start;
    start.set_fragment(None);
    if !own(&start) {
        return Vec::new();
    }
    let mut seen = std::collections::BTreeSet::new();
    seen.insert(start.to_string());
    let mut out = vec![start.to_string()];
    for raw in reported {
        if out.len() >= MAX_ENTRIES {
            break;
        }
        let Ok(mut url) = start.join(raw) else {
            continue;
        };
        url.set_fragment(None);
        if own(&url) && seen.insert(url.to_string()) {
            out.push(url.to_string());
        }
    }
    out
}

/// The address a page's offline copy is served from: `base` (the host's private
/// scheme root) plus the real URL's path and query, so root-relative and relative
/// references inside the copy resolve to the same files as on the real server.
pub fn snapshot_url(base: &str, real_url: &str) -> Option<String> {
    let real = Url::parse(real_url).ok()?;
    if !matches!(real.scheme(), "http" | "https") || real.host_str().is_none() {
        return None;
    }
    let mut out = Url::parse(base).ok()?;
    out.set_path(real.path());
    out.set_query(real.query());
    Some(out.to_string())
}

/// The real URL behind a request the offline copy received (`path_and_query` as the
/// webview sent it). A request that would leave the app's origin has no target.
pub fn snapshot_target(app_origin: &str, path_and_query: &str) -> Option<String> {
    if !path_and_query.starts_with('/') || path_and_query.starts_with("//") {
        return None;
    }
    let url = Url::parse(&format!("{app_origin}{path_and_query}")).ok()?;
    (url.origin().ascii_serialization() == app_origin).then(|| url.to_string())
}

/// Spaces fills out: one fill per app and profile at most once per `min_gap`
/// seconds, so a page that reloads often does not refetch its files each time.
#[derive(Debug, Default)]
pub struct FillThrottle {
    last: BTreeMap<String, u64>,
}

impl FillThrottle {
    /// True when a fill for `key` may start at `now` (seconds); records it.
    pub fn allow(&mut self, key: &str, now: u64, min_gap: u64) -> bool {
        if self
            .last
            .get(key)
            .is_some_and(|last| now < last.saturating_add(min_gap))
        {
            return false;
        }
        self.last.insert(key.to_owned(), now);
        true
    }
}

/// What the user sees about reaching an app's server.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Connectivity {
    /// The server answered.
    Online,
    /// The device is online but the server is not answering yet (VPN down, server
    /// restarting): keep the app open, say "Connecting…", retry on its own.
    Connecting,
    /// The device has no network at all.
    Offline,
}

impl Connectivity {
    /// The plain sentence the shell shows for this state.
    pub fn hint(self) -> &'static str {
        match self {
            Connectivity::Online => "",
            Connectivity::Connecting => "Check your VPN connection or the server.",
            Connectivity::Offline => {
                "You are offline. DockPanda reconnects when the network is back."
            }
        }
    }
}

/// Decides the state from two facts the host can know cheaply: does the device
/// have a network, and did the server answer.
pub fn classify(device_online: bool, server_answered: bool) -> Connectivity {
    match (device_online, server_answered) {
        (_, true) => Connectivity::Online,
        (true, false) => Connectivity::Connecting,
        (false, false) => Connectivity::Offline,
    }
}

/// Retry delays: 2 s, 4 s, 8 s ... capped at 30 s, back to 2 s after a success.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Backoff {
    failures: u32,
}

impl Backoff {
    pub fn success(&mut self) {
        self.failures = 0;
    }

    /// Records a failure and returns how long to wait before trying again.
    pub fn failure(&mut self) -> Duration {
        self.failures = self.failures.saturating_add(1);
        Duration::from_secs((2u64 << (self.failures - 1).min(4)).min(30))
    }

    pub fn failures(&self) -> u32 {
        self.failures
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "https://app.example.com";

    #[test]
    fn keys_are_per_profile_and_ignore_the_fragment() {
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let one = cache_key(a, "https://app.example.com/a.css?v=1#x").unwrap();
        assert_eq!(
            one,
            cache_key(a, "https://app.example.com/a.css?v=1").unwrap()
        );
        assert_ne!(
            one,
            cache_key(b, "https://app.example.com/a.css?v=1").unwrap()
        );
        assert_ne!(
            one,
            cache_key(a, "https://app.example.com/a.css?v=2").unwrap()
        );
        assert_eq!(cache_key(a, "file:///etc/passwd"), None);
        assert_eq!(cache_key(a, "not a url"), None);
        assert_eq!(one.len(), 64);
    }

    #[test]
    fn only_small_same_origin_static_files_are_cached() {
        assert!(should_cache(
            APP,
            "https://app.example.com/",
            "text/html; charset=utf-8",
            1000
        ));
        assert!(should_cache(
            APP,
            "https://app.example.com/a.woff2",
            "font/woff2",
            1000
        ));
        assert!(
            !should_cache(APP, "https://cdn.example.com/a.js", "text/javascript", 10),
            "other origin"
        );
        assert!(
            !should_cache(
                APP,
                "https://app.example.com/api/me",
                "application/json",
                10
            ),
            "api data"
        );
        assert!(!should_cache(
            APP,
            "https://app.example.com/big.png",
            "image/png",
            MAX_ENTRY_BYTES + 1
        ));
        assert!(!should_cache(
            APP,
            "https://app.example.com/empty.css",
            "text/css",
            0
        ));
        assert!(!should_cache(
            APP,
            "ftp://app.example.com/a.css",
            "text/css",
            10
        ));
    }

    #[test]
    fn the_size_cap_evicts_the_least_recently_used_file() {
        let mut index = CacheIndex::default();
        let entry = |used_at| CacheEntry {
            url: "u".into(),
            content_type: "text/css".into(),
            size: 40,
            used_at,
        };
        assert!(index.insert("a".into(), entry(1), 100).is_empty());
        assert!(index.insert("b".into(), entry(2), 100).is_empty());
        index.touch("a", 5);
        let evicted = index.insert("c".into(), entry(6), 100);
        assert_eq!(evicted, vec!["b".to_owned()]);
        assert!(index.get("a").is_some() && index.get("c").is_some());
        assert!(index.total_bytes() <= 100);
        // The file just written is never the one evicted, even when it alone exceeds the cap.
        let mut tiny = CacheIndex::default();
        assert!(tiny.insert("x".into(), entry(1), 10).is_empty());
        assert_eq!(tiny.len(), 1);
    }

    #[test]
    fn the_disk_cache_stores_reads_caps_and_clears_per_profile() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DiskCache::new(dir.path()).with_max_bytes(30);
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        assert!(cache
            .store(
                a,
                APP,
                "https://app.example.com/",
                "text/html",
                b"0123456789",
                1
            )
            .unwrap());
        assert!(!cache
            .store(
                a,
                APP,
                "https://app.example.com/api",
                "application/json",
                b"{}",
                1
            )
            .unwrap());
        assert!(!cache
            .store(
                a,
                APP,
                "https://evil.example.com/a.css",
                "text/css",
                b"x",
                1
            )
            .unwrap());
        let (body, kind) = cache.read(a, "https://app.example.com/#frag", 2).unwrap();
        assert_eq!(
            (body.as_slice(), kind.as_str()),
            (&b"0123456789"[..], "text/html")
        );
        assert!(
            cache.read(b, "https://app.example.com/", 2).is_none(),
            "another profile has nothing"
        );
        cache
            .store(
                a,
                APP,
                "https://app.example.com/a.css",
                "text/css",
                b"0123456789",
                3,
            )
            .unwrap();
        cache
            .store(
                a,
                APP,
                "https://app.example.com/b.css",
                "text/css",
                b"0123456789",
                4,
            )
            .unwrap();
        cache
            .store(
                a,
                APP,
                "https://app.example.com/c.css",
                "text/css",
                b"0123456789",
                5,
            )
            .unwrap();
        assert!(cache.size(a) <= 30);
        assert!(cache.read(a, "https://app.example.com/c.css", 6).is_some());
        cache.clear(a).unwrap();
        assert_eq!(cache.size(a), 0);
        assert!(cache.read(a, "https://app.example.com/c.css", 7).is_none());
        cache.clear(a).unwrap();
    }

    #[test]
    fn the_state_tells_apart_no_network_and_an_unreachable_server() {
        assert_eq!(classify(true, true), Connectivity::Online);
        assert_eq!(classify(false, true), Connectivity::Online);
        assert_eq!(classify(true, false), Connectivity::Connecting);
        assert_eq!(classify(false, false), Connectivity::Offline);
        assert!(Connectivity::Connecting.hint().contains("VPN"));
        assert!(Connectivity::Offline.hint().starts_with("You are offline"));
        assert_eq!(Connectivity::Online.hint(), "");
    }

    #[test]
    fn retries_back_off_to_a_cap_and_reset_after_a_success() {
        let mut backoff = Backoff::default();
        let waits: Vec<u64> = (0..7).map(|_| backoff.failure().as_secs()).collect();
        assert_eq!(waits, vec![2, 4, 8, 16, 30, 30, 30]);
        backoff.success();
        assert_eq!(backoff.failures(), 0);
        assert_eq!(backoff.failure().as_secs(), 2);
    }

    #[test]
    fn no_store_keeps_a_response_off_the_disk() {
        assert!(allows_storage(None));
        assert!(allows_storage(Some("max-age=60, private")));
        assert!(!allows_storage(Some("no-store")));
        assert!(!allows_storage(Some("private, No-Store, max-age=0")));
        assert!(allows_storage(Some("no-cache")));
    }

    #[test]
    fn a_fill_takes_the_start_page_first_and_only_the_apps_own_files_once() {
        let start = "https://app.example.com/home/index.html#top";
        let reported = vec![
            "/assets/app.js".to_owned(),
            "https://app.example.com/assets/app.js#again".to_owned(),
            "style.css".to_owned(),
            "https://cdn.example.com/lib.js".to_owned(),
            "http://app.example.com/insecure.js".to_owned(),
            "data:text/plain,hi".to_owned(),
            "javascript:alert(1)".to_owned(),
            "https://app.example.com/home/index.html".to_owned(),
        ];
        assert_eq!(
            fill_urls(APP, start, &reported),
            [
                "https://app.example.com/home/index.html",
                "https://app.example.com/assets/app.js",
                "https://app.example.com/home/style.css",
            ]
        );
        assert!(fill_urls(APP, "https://other.example.com/", &reported).is_empty());
        assert!(fill_urls(APP, "not a url", &reported).is_empty());
    }

    #[test]
    fn a_fill_never_asks_for_more_than_the_cache_keeps() {
        let many: Vec<String> = (0..MAX_ENTRIES + 50).map(|n| format!("/f{n}.js")).collect();
        assert_eq!(
            fill_urls(APP, "https://app.example.com/", &many).len(),
            MAX_ENTRIES
        );
    }

    #[test]
    fn the_copy_keeps_the_real_path_so_relative_references_resolve() {
        let real = "https://app.example.com/app/index.html?tab=1#x";
        let served = snapshot_url("dpcache://localhost", real).unwrap();
        assert_eq!(served, "dpcache://localhost/app/index.html?tab=1");
        assert_eq!(
            snapshot_url("http://dpcache.localhost", real).unwrap(),
            "http://dpcache.localhost/app/index.html?tab=1"
        );
        assert_eq!(
            snapshot_url("dpcache://localhost", "ftp://example.com/"),
            None
        );
        assert_eq!(
            snapshot_target(APP, "/app/index.html?tab=1").as_deref(),
            Some("https://app.example.com/app/index.html?tab=1")
        );
        assert_eq!(
            snapshot_target(APP, "/").as_deref(),
            Some("https://app.example.com/")
        );
    }

    #[test]
    fn a_request_cannot_steer_the_copy_to_another_origin() {
        assert_eq!(snapshot_target(APP, "//evil.example.net/x.js"), None);
        assert_eq!(snapshot_target(APP, "@evil.example.net/"), None);
        assert_eq!(snapshot_target(APP, "https://evil.example.net/"), None);
        assert_eq!(snapshot_target(APP, ""), None);
        // A backslash is a path character here: it stays on the app's origin.
        let target = snapshot_target(APP, "/\\evil.example.net/x").unwrap();
        assert!(target.starts_with("https://app.example.com/"));
    }

    #[test]
    fn contains_does_not_count_as_a_use_and_follows_clear() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DiskCache::new(dir.path());
        let profile = Uuid::from_u128(7);
        let url = "https://app.example.com/index.html";
        assert!(!cache.contains(profile, url));
        assert!(cache
            .store(profile, APP, url, "text/html", b"<p>hi</p>", 10)
            .unwrap());
        assert!(cache.contains(profile, url));
        assert!(!cache.contains(Uuid::from_u128(8), url), "another profile");
        cache.clear(profile).unwrap();
        assert!(!cache.contains(profile, url));
    }

    #[test]
    fn fills_are_spaced_per_key() {
        let mut gate = FillThrottle::default();
        assert!(gate.allow("a", 100, 60));
        assert!(!gate.allow("a", 130, 60));
        assert!(gate.allow("b", 130, 60), "another key");
        assert!(gate.allow("a", 160, 60));
    }

    #[test]
    fn a_start_page_that_redirects_is_served_from_where_it_ended_up() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DiskCache::new(dir.path());
        let profile = Uuid::from_u128(9);
        let (start, landed) = ("https://app.example.com/", "https://app.example.com/inbox/");
        assert_eq!(cache.resolve(profile, start), start, "nothing known yet");
        cache
            .store(profile, APP, landed, "text/html", b"<p>inbox</p>", 1)
            .unwrap();
        cache.set_alias(profile, start, landed).unwrap();
        assert_eq!(cache.resolve(profile, start), landed);
        assert_eq!(cache.resolve(profile, "https://app.example.com/#x"), landed);
        assert_eq!(cache.resolve(Uuid::from_u128(10), start), start);
        // Aliases survive the index being rewritten by a later store.
        cache
            .store(
                profile,
                APP,
                "https://app.example.com/a.js",
                "text/javascript",
                b"1",
                2,
            )
            .unwrap();
        assert_eq!(cache.resolve(profile, start), landed);
        cache.clear(profile).unwrap();
        assert_eq!(
            cache.resolve(profile, start),
            start,
            "clear forgets aliases too"
        );
        cache.set_alias(profile, "not a url", landed).unwrap();
    }

    #[test]
    fn aliases_are_capped() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DiskCache::new(dir.path());
        let profile = Uuid::from_u128(11);
        for n in 0..MAX_ALIASES + 5 {
            cache
                .set_alias(
                    profile,
                    &format!("https://app.example.com/{n}"),
                    "https://app.example.com/x",
                )
                .unwrap();
        }
        assert_eq!(cache.load_index(profile).aliases.len(), MAX_ALIASES);
    }
}
