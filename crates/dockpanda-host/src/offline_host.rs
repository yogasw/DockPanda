//! The desktop host's offline copy of an app.
//!
//! While an app's page loads from the network, the page reports the static files
//! it loaded and the host fetches them itself (with the page's own cookies) into a
//! small per-profile cache (`dockpanda_core::offline` holds the rules,
//! `dockpanda_api::offline` the fetching). When the app's server is unreachable the
//! panel opens a *snapshot* instead: a private URL scheme served from that cache,
//! while a background loop probes the server and swaps the live page back in as soon
//! as it answers.
//!
//! A snapshot is a copy served from another origin than the app, so the page's
//! cookies and storage are not there and its calls to the server fail. It shows
//! what the app looked like; it is not the app running offline.

use dockpanda_core::offline::{
    self, Backoff, Connectivity, DiskCache, FillThrottle, SNAPSHOT_SCHEME_HOST,
};
use std::{collections::HashMap, sync::Mutex};
use tauri::{Emitter, Manager};
use uuid::Uuid;

/// The private scheme the copy is served under. WebView2 serves it as
/// `http://dpcache.localhost`, the other webviews as `dpcache://localhost`.
pub(super) const SNAPSHOT_SCHEME: &str = "dpcache";
#[cfg(windows)]
const SNAPSHOT_BASE: &str = "http://dpcache.localhost";
#[cfg(not(windows))]
const SNAPSHOT_BASE: &str = "dpcache://localhost";
/// One fill per page and profile at most this often (seconds).
const FILL_GAP_SECONDS: u64 = 600;

struct Snapshot {
    profile: Uuid,
    origin: String,
    /// The address the app was opened from; the panel goes back to it when the server answers.
    requested: tauri::Url,
}

#[derive(Default)]
pub(super) struct OfflineHost {
    /// Panels currently showing an offline copy, by webview label.
    snapshots: Mutex<HashMap<String, Snapshot>>,
    /// Live panels that keep a copy: label to (opened address, profile).
    live: Mutex<HashMap<String, (String, Uuid)>>,
    throttle: Mutex<FillThrottle>,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub(super) fn cache(app: &tauri::AppHandle) -> Result<DiskCache, String> {
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(DiskCache::new(root.join("offline-cache")))
}

/// Is this one of the copy's own addresses?
pub(super) fn is_snapshot_url(url: &tauri::Url) -> bool {
    url.scheme() == SNAPSHOT_SCHEME || url.host_str() == Some(SNAPSHOT_SCHEME_HOST)
}

/// The address to show and report for a page: a copy's private address becomes the
/// real address it stands for; any other address stays.
pub(super) fn shown_url(app: &tauri::AppHandle, label: &str, url: &tauri::Url) -> tauri::Url {
    if !is_snapshot_url(url) {
        return url.clone();
    }
    let Some(host) = app.try_state::<OfflineHost>() else {
        return url.clone();
    };
    let origin = host
        .snapshots
        .lock()
        .ok()
        .and_then(|map| map.get(label).map(|s| s.origin.clone()));
    let path_and_query = match url.query() {
        Some(query) => format!("{}?{query}", url.path()),
        None => url.path().to_owned(),
    };
    origin
        .and_then(|origin| offline::snapshot_target(&origin, &path_and_query))
        .and_then(|real| tauri::Url::parse(&real).ok())
        .unwrap_or_else(|| url.clone())
}

fn response(status: u16, content_type: &str, body: Vec<u8>) -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder()
        .status(status)
        .header("Content-Type", content_type)
        .header("Cache-Control", "no-store")
        .header("X-Content-Type-Options", "nosniff")
        .body(body)
        .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
}

/// Answers a request from a panel that shows an offline copy.
pub(super) fn serve(
    app: &tauri::AppHandle,
    label: &str,
    request: &tauri::http::Request<Vec<u8>>,
) -> tauri::http::Response<Vec<u8>> {
    let not_found = || {
        response(
            404,
            "text/plain; charset=utf-8",
            b"This file is not part of the offline copy.".to_vec(),
        )
    };
    let Some(host) = app.try_state::<OfflineHost>() else {
        return not_found();
    };
    let session = host
        .snapshots
        .lock()
        .ok()
        .and_then(|map| map.get(label).map(|s| (s.profile, s.origin.clone())));
    let Some((profile, origin)) = session else {
        return not_found();
    };
    let path_and_query = request
        .uri()
        .path_and_query()
        .map_or("/", |value| value.as_str());
    let Some(real) = offline::snapshot_target(&origin, path_and_query) else {
        return not_found();
    };
    let Ok(cache) = cache(app) else {
        return not_found();
    };
    match cache.read(profile, &real, now()) {
        Some((body, content_type)) => response(200, &content_type, body),
        None => not_found(),
    }
}

/// An offline copy to open instead of the live page, when there is one.
pub(super) struct OpenCopy {
    pub(super) url: tauri::Url,
    pub(super) origin: String,
}

/// Decides how a panel for `requested` opens. The shell probed the server just
/// before asking to open the app, so a state other than `Online` means the server
/// did not answer. A copy opens only when the app keeps one (`enabled`) and the
/// profile has its start page cached.
pub(super) fn plan_open(
    app: &tauri::AppHandle,
    requested: &tauri::Url,
    profile: Uuid,
    enabled: bool,
) -> Option<OpenCopy> {
    if !enabled {
        return None;
    }
    let api = app.try_state::<dockpanda_api::ApiServer>()?;
    if api.connectivity() == Connectivity::Online {
        return None;
    }
    let cache = cache(app).ok()?;
    let start = cache.resolve(profile, requested.as_str());
    if !cache.contains(profile, &start) {
        return None;
    }
    let start = tauri::Url::parse(&start).ok()?;
    let url = offline::snapshot_url(SNAPSHOT_BASE, start.as_str())?;
    Some(OpenCopy {
        url: tauri::Url::parse(&url).ok()?,
        origin: start.origin().ascii_serialization(),
    })
}

/// Is the app's start page cached for this profile (and would it open as a copy)?
pub(super) fn has_copy(app: &tauri::AppHandle, requested: &tauri::Url, profile: Uuid) -> bool {
    cache(app).is_ok_and(|cache| {
        let start = cache.resolve(profile, requested.as_str());
        cache.contains(profile, &start)
    })
}

/// A live panel that keeps a copy: remembered so the page's report can be filled.
pub(super) fn note_live(app: &tauri::AppHandle, label: &str, requested: &str, profile: Uuid) {
    if let Some(host) = app.try_state::<OfflineHost>() {
        if let Ok(mut live) = host.live.lock() {
            live.insert(label.to_owned(), (requested.to_owned(), profile));
        }
    }
}

/// Registers a panel that opens as an offline copy and starts the loop that brings
/// the live page back. Call before the webview exists, so its first request finds it.
pub(super) fn begin_snapshot(
    app: &tauri::AppHandle,
    label: &str,
    profile: Uuid,
    origin: &str,
    requested: &tauri::Url,
) {
    let Some(host) = app.try_state::<OfflineHost>() else {
        return;
    };
    if let Ok(mut map) = host.snapshots.lock() {
        map.insert(
            label.to_owned(),
            Snapshot {
                profile,
                origin: origin.to_owned(),
                requested: requested.clone(),
            },
        );
    }
    announce(app, label);
}

/// Drops a registration whose webview could not be created.
pub(super) fn cancel_snapshot(app: &tauri::AppHandle, label: &str) {
    if let Some(host) = app.try_state::<OfflineHost>() {
        if let Ok(mut map) = host.snapshots.lock() {
            map.remove(label);
        }
    }
}

/// Starts the reconnect loop once the panel exists.
pub(super) fn watch_snapshot(app: &tauri::AppHandle, label: &str) {
    let (app, label) = (app.clone(), label.to_owned());
    std::thread::spawn(move || {
        let mut backoff = Backoff::default();
        loop {
            std::thread::sleep(backoff.failure());
            if app.get_webview(&label).is_none() {
                cancel_snapshot(&app, &label);
                return;
            }
            match check(&app, &label) {
                Check::Gone | Check::Live => return,
                Check::Still => {}
            }
        }
    });
}

enum Check {
    /// The panel no longer shows a copy.
    Gone,
    /// The server answered and the live page is loading.
    Live,
    /// Still not answering.
    Still,
}

/// Probes the server of the app behind a copy; when it answers, the panel goes back
/// to the live page. Blocks while probing.
fn check(app: &tauri::AppHandle, label: &str) -> Check {
    let requested = app.try_state::<OfflineHost>().and_then(|host| {
        host.snapshots
            .lock()
            .ok()
            .and_then(|map| map.get(label).map(|s| s.requested.clone()))
    });
    let Some(requested) = requested else {
        return Check::Gone;
    };
    let state = dockpanda_api::probe::probe(requested.as_str());
    if let Some(api) = app.try_state::<dockpanda_api::ApiServer>() {
        api.set_connectivity(state);
    }
    if state == Connectivity::Online {
        return if leave(app, label) {
            Check::Live
        } else {
            Check::Gone
        };
    }
    let _ = app.emit_to(
        "main",
        "panel-snapshot",
        serde_json::json!({ "windowId": label, "state": state, "hint": state.hint() }),
    );
    Check::Still
}

/// Tells the shell a panel shows an offline copy ("Connecting…" on top of it).
fn announce(app: &tauri::AppHandle, label: &str) {
    let state = app
        .try_state::<dockpanda_api::ApiServer>()
        .map_or(Connectivity::Connecting, |api| api.connectivity());
    let _ = app.emit_to(
        "main",
        "panel-snapshot",
        serde_json::json!({ "windowId": label, "state": state, "hint": state.hint() }),
    );
}

/// Replaces the offline copy with the live page. False when the panel shows no copy.
fn leave(app: &tauri::AppHandle, label: &str) -> bool {
    let Some(host) = app.try_state::<OfflineHost>() else {
        return false;
    };
    let snapshot = host
        .snapshots
        .lock()
        .ok()
        .and_then(|mut map| map.remove(label));
    let Some(snapshot) = snapshot else {
        return false;
    };
    note_live(app, label, snapshot.requested.as_str(), snapshot.profile);
    if let Some(webview) = app.get_webview(label) {
        let _ = webview.navigate(snapshot.requested);
    }
    let _ = app.emit_to(
        "main",
        "panel-live",
        serde_json::json!({ "windowId": label }),
    );
    true
}

/// The shell's "try now" (Retry, or the system reporting the network is back).
/// Returns whether the live page is loading.
pub(super) fn reconnect_now(app: &tauri::AppHandle, label: &str) -> bool {
    matches!(check(app, label), Check::Live)
}

/// Does this panel show an offline copy right now?
pub(super) fn is_snapshot_panel(app: &tauri::AppHandle, label: &str) -> bool {
    app.try_state::<OfflineHost>().is_some_and(|host| {
        host.snapshots
            .lock()
            .is_ok_and(|map| map.contains_key(label))
    })
}

/// A page's report of the files it loaded: fetch them into the cache. Runs on a
/// worker thread; never blocks the page.
pub(super) fn handle_report(app: &tauri::AppHandle, label: &str, urls: Vec<String>) {
    let (app, label) = (app.clone(), label.to_owned());
    tauri::async_runtime::spawn_blocking(move || fill_now(&app, &label, &urls));
}

fn fill_now(app: &tauri::AppHandle, label: &str, urls: &[String]) {
    let Some(host) = app.try_state::<OfflineHost>() else {
        return;
    };
    let entry = host
        .live
        .lock()
        .ok()
        .and_then(|live| live.get(label).cloned());
    let Some((requested, profile)) = entry else {
        return;
    };
    let (Some(webview), Ok(requested)) = (app.get_webview(label), tauri::Url::parse(&requested))
    else {
        return;
    };
    let Ok(current) = webview.url() else {
        return;
    };
    // Only the app's own pages: a page it navigated away to is not its copy.
    if is_snapshot_url(&current)
        || current.origin().ascii_serialization() != requested.origin().ascii_serialization()
    {
        return;
    }
    // The setting may have changed since the panel opened.
    let Ok(root) = app.path().app_data_dir() else {
        return;
    };
    let Ok(state) = dockpanda_core::Store::new(root.join("state.json")).load() else {
        return;
    };
    if !state.offline_cache_for(requested.as_str(), profile) {
        return;
    }
    let key = format!("{profile}|{current}");
    let allowed = host
        .throttle
        .lock()
        .is_ok_and(|mut gate| gate.allow(&key, now(), FILL_GAP_SECONDS));
    if !allowed {
        return;
    }
    let Ok(cache) = cache(app) else {
        return;
    };
    let cookie = webview
        .cookies_for_url(current.clone())
        .ok()
        .map(|cookies| {
            cookies
                .iter()
                .map(|c| format!("{}={}", c.name(), c.value()))
                .collect::<Vec<_>>()
                .join("; ")
        });
    let report = dockpanda_api::offline::fill(
        &cache,
        profile,
        current.as_str(),
        urls,
        cookie.as_deref(),
        now(),
    );
    if report.stored > 0 && requested != current && cache.contains(profile, current.as_str()) {
        let _ = cache.set_alias(profile, requested.as_str(), current.as_str());
    }
}

/// "Clear offline cache": forgets everything this profile cached. Returns the bytes freed.
pub(super) fn clear(app: &tauri::AppHandle, profile: Uuid) -> Result<u64, String> {
    let cache = cache(app)?;
    let freed = cache.size(profile);
    cache.clear(profile).map_err(|e| e.to_string())?;
    Ok(freed)
}
