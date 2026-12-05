//! The host side of the offline copy: reading the page's report of the files it
//! loaded, and fetching them into the profile's cache. The rules (what may be
//! stored, how much) live in `dockpanda_core::offline`; nothing here touches a
//! webview, so it is tested against a local server.

use dockpanda_core::offline::{allows_storage, fill_urls, DiskCache, MAX_ENTRIES, MAX_ENTRY_BYTES};
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    },
    time::Duration,
};
use uuid::Uuid;

/// Script injected into the top frame of a panel that keeps an offline copy.
pub const OFFLINE_REPORT_SCRIPT: &str = include_str!("offline-report.js");

const REPORT_SCHEME: &str = "dockpanda-offline";
const MAX_REPORT_URL: usize = 300_000;
const FETCH_TIMEOUT: Duration = Duration::from_secs(15);
const WORKERS: usize = 4;

/// The URLs from the report the injected script passes to `window.open`.
/// `None` for any other URL.
pub fn parse_offline_report(url: &str) -> Option<Vec<String>> {
    if url.len() > MAX_REPORT_URL {
        return None;
    }
    let url = url::Url::parse(url).ok()?;
    if url.scheme() != REPORT_SCHEME {
        return None;
    }
    let (_, raw) = url.query_pairs().find(|(key, _)| key == "urls")?;
    let mut urls: Vec<String> = serde_json::from_str(&raw).ok()?;
    urls.retain(|u| u.len() <= 2048);
    urls.truncate(MAX_ENTRIES);
    Some(urls)
}

/// What one fill did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FillReport {
    pub stored: usize,
    /// Answered, but not allowed to be kept (wrong type, too big, `no-store`, not a 200).
    pub skipped: usize,
    /// No answer.
    pub failed: usize,
}

/// Fetches `start_url` and the reported same-origin files and stores what the rules
/// allow. `cookie` is the page's own cookie header for this origin, so the start
/// page is what the signed-in user sees. Redirects are never followed: a redirect
/// is usually a login page, which must not become the offline copy, and it keeps
/// the cookie on the app's origin.
pub fn fill(
    cache: &DiskCache,
    profile: Uuid,
    start_url: &str,
    reported: &[String],
    cookie: Option<&str>,
    now: u64,
) -> FillReport {
    let Ok(origin) = url::Url::parse(start_url).map(|u| u.origin().ascii_serialization()) else {
        return FillReport::default();
    };
    let urls = fill_urls(&origin, start_url, reported);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(FETCH_TIMEOUT))
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent("DockPanda/offline")
        .build()
        .into();
    let next = AtomicUsize::new(0);
    let report = Mutex::new(FillReport::default());
    // One writer at a time: the cache keeps a single index file per profile.
    let store = Mutex::new(());
    std::thread::scope(|scope| {
        for _ in 0..WORKERS.min(urls.len()) {
            scope.spawn(|| loop {
                let at = next.fetch_add(1, Ordering::SeqCst);
                let Some(url) = urls.get(at) else { break };
                let outcome = fetch_one(&agent, url, cookie).map(|(kind, body)| {
                    let _guard = store.lock().unwrap_or_else(|e| e.into_inner());
                    cache.store(profile, &origin, url, &kind, &body, now)
                });
                let mut report = report.lock().unwrap_or_else(|e| e.into_inner());
                match outcome {
                    Some(Ok(true)) => report.stored += 1,
                    Some(_) => report.skipped += 1,
                    None => report.failed += 1,
                }
            });
        }
    });
    report.into_inner().unwrap_or_else(|e| e.into_inner())
}

/// The content type and body of an answer worth storing. `None` when there was no
/// usable answer at all; a refused answer comes back as a body the rules reject.
fn fetch_one(agent: &ureq::Agent, url: &str, cookie: Option<&str>) -> Option<(String, Vec<u8>)> {
    let mut request = agent.get(url);
    if let Some(cookie) = cookie.filter(|c| !c.is_empty()) {
        request = request.header("Cookie", cookie);
    }
    let mut response = request.call().ok()?;
    let refused = || Some((String::new(), Vec::new()));
    if response.status().as_u16() != 200 {
        return refused();
    }
    let header = |name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    if !allows_storage(header("cache-control").as_deref()) {
        return refused();
    }
    let kind = header("content-type").unwrap_or_default();
    if !dockpanda_core::offline::cacheable_type(&kind) {
        return refused();
    }
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_ENTRY_BYTES + 1)
        .read_to_vec()
        .ok()?;
    Some((kind, body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    /// A tiny server: `routes` maps a path to (status line, extra headers, body).
    fn serve(
        routes: Vec<(&'static str, &'static str, &'static str, Vec<u8>)>,
    ) -> (String, std::sync::Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let text = String::from_utf8_lossy(&buf[..n]).to_string();
                log.lock().unwrap().push(text.clone());
                let path = text.split_whitespace().nth(1).unwrap_or("/").to_owned();
                let (status, headers, body) = routes
                    .iter()
                    .find(|(p, ..)| *p == path)
                    .map(|(_, s, h, b)| (*s, *h, b.clone()))
                    .unwrap_or((
                        "404 Not Found",
                        "Content-Type: text/plain\r\n",
                        b"no".to_vec(),
                    ));
                let head = format!(
                    "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        (base, seen)
    }

    #[test]
    fn the_report_carries_urls_and_nothing_else_is_taken() {
        let url = format!(
            "dockpanda-offline:?urls={}",
            "%5B%22https%3A%2F%2Fa.example.com%2Fx.js%22%2C%22%2Fy.css%22%5D"
        );
        assert_eq!(
            parse_offline_report(&url).unwrap(),
            ["https://a.example.com/x.js", "/y.css"]
        );
        assert!(parse_offline_report("dockpanda-notification:?title=a").is_none());
        assert!(parse_offline_report("https://a.example.com/").is_none());
        assert!(parse_offline_report("dockpanda-offline:?urls=notjson").is_none());
        assert!(parse_offline_report("dockpanda-offline:?other=1").is_none());
    }

    #[test]
    fn only_allowed_static_files_are_stored_and_redirects_are_not_followed() {
        let (base, seen) = serve(vec![
            (
                "/",
                "200 OK",
                "Content-Type: text/html\r\n",
                b"<script src=/app.js></script>".to_vec(),
            ),
            (
                "/app.js",
                "200 OK",
                "Content-Type: text/javascript\r\n",
                b"1".to_vec(),
            ),
            (
                "/api",
                "200 OK",
                "Content-Type: application/json\r\n",
                b"{}".to_vec(),
            ),
            (
                "/private.html",
                "200 OK",
                "Content-Type: text/html\r\nCache-Control: no-store\r\n",
                b"x".to_vec(),
            ),
            ("/login", "302 Found", "Location: /signin\r\n", Vec::new()),
            (
                "/big.js",
                "200 OK",
                "Content-Type: text/javascript\r\n",
                vec![b'a'; (MAX_ENTRY_BYTES + 10) as usize],
            ),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let cache = DiskCache::new(dir.path());
        let profile = Uuid::from_u128(1);
        let reported: Vec<String> = [
            "/app.js",
            "/api",
            "/private.html",
            "/login",
            "/big.js",
            "/gone.js",
        ]
        .map(String::from)
        .to_vec();
        let report = fill(
            &cache,
            profile,
            &format!("{base}/"),
            &reported,
            Some("session=abc"),
            5,
        );
        assert_eq!(report.stored, 2, "{report:?}");
        // Refused: the API answer, no-store, the redirect and the 404. Failed: the oversized body.
        assert_eq!((report.skipped, report.failed), (4, 1), "{report:?}");
        assert!(cache.contains(profile, &format!("{base}/")));
        assert!(cache.contains(profile, &format!("{base}/app.js")));
        for refused in ["/api", "/private.html", "/login", "/big.js", "/gone.js"] {
            assert!(
                !cache.contains(profile, &format!("{base}{refused}")),
                "{refused}"
            );
        }
        assert!(
            !cache.contains(Uuid::from_u128(2), &format!("{base}/app.js")),
            "another profile sees nothing"
        );
        let requests = seen.lock().unwrap().clone();
        assert!(
            requests
                .iter()
                .all(|r| r.to_lowercase().contains("cookie: session=abc")),
            "the app's own cookie went along with every request"
        );
        assert!(
            !requests.iter().any(|r| r.contains("/signin")),
            "the redirect was not followed"
        );
    }

    #[test]
    fn a_server_that_is_down_stores_nothing_and_a_foreign_start_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DiskCache::new(dir.path());
        let profile = Uuid::from_u128(3);
        let port = {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let report = fill(
            &cache,
            profile,
            &format!("http://127.0.0.1:{port}/"),
            &[],
            None,
            1,
        );
        assert_eq!((report.stored, report.failed), (0, 1));
        assert_eq!(
            fill(&cache, profile, "not a url", &[], None, 1),
            FillReport::default()
        );
        assert_eq!(cache.size(profile), 0);
    }
}
