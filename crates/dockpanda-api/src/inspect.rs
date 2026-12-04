//! Site inspection for "install a site as an app": finds the Web App Manifest
//! (or falls back to the page title and favicon) and returns a name, colors and
//! an icon as a `data:` URL. The logic is a pure function over a [`Fetcher`],
//! so it is tested without a network; [`UreqFetcher`] is the real one.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use dockpanda_core::{validate_icon, validate_theme_color, validate_web_url};
use serde::{Deserialize, Serialize};
use std::{io::Read, time::Duration};
use ureq::ResponseExt;
use url::Url;

pub const FETCH_TIMEOUT: Duration = Duration::from_secs(5);
pub const MAX_REDIRECTS: u32 = 5;
pub const MAX_HTML_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_MANIFEST_BYTES: usize = 512 * 1024;
pub const MAX_ICON_FETCH_BYTES: usize = 256 * 1024;
const MIN_GOOD_ICON: u32 = 96;
const MAX_ICON_CANDIDATES: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    /// The URL after redirects.
    pub url: Url,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    TooLarge,
    Failed(String),
}

/// Fetches one http(s) URL, following redirects, refusing bodies over `limit`.
pub trait Fetcher {
    fn get(&self, url: &Url, limit: usize) -> Result<Fetched, FetchError>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum InspectError {
    InvalidUrl,
    Fetch(String),
}

impl std::fmt::Display for InspectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidUrl => f.write_str("URL must use HTTP or HTTPS"),
            Self::Fetch(message) => f.write_str(message),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppInspection {
    pub url: String,
    pub name: String,
    pub short_name: Option<String>,
    pub start_url: String,
    pub scope: Option<String>,
    pub display: Option<String>,
    pub theme_color: Option<String>,
    pub background_color: Option<String>,
    pub icon: Option<String>,
    pub has_manifest: bool,
}

pub struct UreqFetcher {
    agent: ureq::Agent,
}

impl Default for UreqFetcher {
    fn default() -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(FETCH_TIMEOUT))
            .max_redirects(MAX_REDIRECTS)
            .http_status_as_error(true)
            .user_agent("DockPanda/inspect")
            .build()
            .into();
        Self { agent }
    }
}

impl Fetcher for UreqFetcher {
    fn get(&self, url: &Url, limit: usize) -> Result<Fetched, FetchError> {
        let mut response = self
            .agent
            .get(url.as_str())
            .call()
            .map_err(|e| FetchError::Failed(e.to_string()))?;
        let final_url = response
            .get_uri()
            .to_string()
            .parse::<Url>()
            .map_err(|_| FetchError::Failed("redirect to an invalid address".into()))?;
        if !matches!(final_url.scheme(), "http" | "https") {
            return Err(FetchError::Failed("redirect to a non-web address".into()));
        }
        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        // Read one byte past the limit to tell "exactly at" from "over".
        let mut body = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(limit as u64 + 1)
            .read_to_end(&mut body)
            .map_err(|e| FetchError::Failed(e.to_string()))?;
        if body.len() > limit {
            return Err(FetchError::TooLarge);
        }
        Ok(Fetched {
            url: final_url,
            content_type,
            body,
        })
    }
}

/// Inspects a site with the real network fetcher. Blocking: call it from
/// `spawn_blocking` or a worker thread.
pub fn inspect_app(raw_url: &str) -> Result<AppInspection, InspectError> {
    inspect(&UreqFetcher::default(), raw_url)
}

pub fn inspect(fetcher: &dyn Fetcher, raw_url: &str) -> Result<AppInspection, InspectError> {
    let url = validate_web_url(raw_url.trim()).map_err(|_| InspectError::InvalidUrl)?;
    let page = fetcher
        .get(&url, MAX_HTML_BYTES)
        .map_err(|e| InspectError::Fetch(describe("page", e)))?;
    let html = String::from_utf8_lossy(&page.body);
    let head = scan_head(&html);
    let page_url = page.url.clone();

    let manifest = head
        .manifest
        .as_deref()
        .and_then(|href| page_url.join(href).ok())
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .and_then(|manifest_url| {
            let fetched = fetcher.get(&manifest_url, MAX_MANIFEST_BYTES).ok()?;
            let manifest = parse_manifest(&fetched.body)?;
            Some((fetched.url, manifest))
        });

    let host = page_url.host_str().unwrap_or_default().to_owned();
    let title = head.title.filter(|t| !t.is_empty());
    let mut candidates: Vec<Url> = Vec::new();
    let mut result = AppInspection {
        url: page_url.to_string(),
        name: title.clone().unwrap_or_else(|| host.clone()),
        short_name: None,
        start_url: page_url.to_string(),
        scope: None,
        display: None,
        theme_color: head.theme_color.as_deref().and_then(color),
        background_color: None,
        icon: None,
        has_manifest: false,
    };
    if let Some((manifest_url, manifest)) = &manifest {
        result.has_manifest = true;
        result.short_name = clean(manifest.short_name.as_deref());
        if let Some(name) = clean(manifest.name.as_deref()).or_else(|| result.short_name.clone()) {
            result.name = name;
        }
        if let Some(start) = manifest
            .start_url
            .as_deref()
            .and_then(|s| manifest_url.join(s).ok())
            .filter(|u| matches!(u.scheme(), "http" | "https"))
        {
            result.start_url = start.to_string();
        }
        result.scope = manifest
            .scope
            .as_deref()
            .and_then(|s| manifest_url.join(s).ok())
            .filter(|u| matches!(u.scheme(), "http" | "https"))
            .map(|u| u.to_string());
        result.display = clean(manifest.display.as_deref()).map(|d| d.to_ascii_lowercase());
        if let Some(c) = manifest.theme_color.as_deref().and_then(color) {
            result.theme_color = Some(c);
        }
        result.background_color = manifest.background_color.as_deref().and_then(color);
        candidates.extend(rank_manifest_icons(&manifest.icons, manifest_url));
    }
    for href in &head.touch_icons {
        candidates.extend(page_url.join(href).ok());
    }
    for href in &head.icons {
        candidates.extend(page_url.join(href).ok());
    }
    candidates.extend(page_url.join("/favicon.ico").ok());

    let mut tried: Vec<Url> = Vec::new();
    for candidate in candidates {
        if tried.len() >= MAX_ICON_CANDIDATES {
            break;
        }
        if !matches!(candidate.scheme(), "http" | "https") || tried.contains(&candidate) {
            continue;
        }
        tried.push(candidate.clone());
        if let Ok(fetched) = fetcher.get(&candidate, MAX_ICON_FETCH_BYTES) {
            if let Some(icon) = to_data_url(&fetched) {
                result.icon = Some(icon);
                break;
            }
        }
    }
    Ok(result)
}

fn describe(what: &str, error: FetchError) -> String {
    match error {
        FetchError::TooLarge => format!("the {what} is too large"),
        FetchError::Failed(message) => format!("could not load the {what}: {message}"),
    }
}

fn clean(value: Option<&str>) -> Option<String> {
    let value = value?.trim();
    (!value.is_empty() && value.len() <= 128 && !value.chars().any(char::is_control))
        .then(|| value.to_owned())
}

fn color(value: &str) -> Option<String> {
    validate_theme_color(value).ok()
}

/// Sniffs the image type (declared types lie, and servers often send
/// `text/html` for a missing icon) and builds a validated `data:` URL.
fn to_data_url(fetched: &Fetched) -> Option<String> {
    let body = &fetched.body;
    let mime = if body.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if body.len() > 12 && &body[..4] == b"RIFF" && &body[8..12] == b"WEBP" {
        "image/webp"
    } else if body.starts_with(&[0, 0, 1, 0]) {
        "image/x-icon"
    } else if looks_like_svg(body, fetched.content_type.as_deref()) {
        "image/svg+xml"
    } else {
        return None;
    };
    let url = format!("data:{mime};base64,{}", STANDARD.encode(body));
    validate_icon(&url).ok().map(str::to_owned)
}

fn looks_like_svg(body: &[u8], content_type: Option<&str>) -> bool {
    let head = String::from_utf8_lossy(&body[..body.len().min(1024)]).to_ascii_lowercase();
    head.contains("<svg")
        && (content_type.is_some_and(|c| c.to_ascii_lowercase().contains("svg"))
            || !head.contains("<html"))
}

/* ---------- manifest ---------- */

#[derive(Debug, Default, Deserialize)]
struct Manifest {
    name: Option<String>,
    short_name: Option<String>,
    start_url: Option<String>,
    scope: Option<String>,
    display: Option<String>,
    theme_color: Option<String>,
    background_color: Option<String>,
    #[serde(default, deserialize_with = "lenient_icons")]
    icons: Vec<ManifestIcon>,
}

#[derive(Debug, Default, Deserialize)]
struct ManifestIcon {
    src: Option<String>,
    sizes: Option<String>,
    #[serde(rename = "type")]
    mime: Option<String>,
    purpose: Option<String>,
}

/// A malformed `icons` entry must not discard the rest of the manifest.
fn lenient_icons<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<ManifestIcon>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(match value {
        serde_json::Value::Array(items) => items
            .into_iter()
            .filter_map(|v| serde_json::from_value(v).ok())
            .collect(),
        _ => Vec::new(),
    })
}

fn parse_manifest(body: &[u8]) -> Option<Manifest> {
    let text = String::from_utf8_lossy(body);
    let text = text.trim_start_matches('\u{feff}');
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    if !value.is_object() {
        return None;
    }
    // Fields of the wrong type are ignored one by one.
    let get = |key: &str| value.get(key).and_then(|v| v.as_str()).map(str::to_owned);
    Some(Manifest {
        name: get("name"),
        short_name: get("short_name"),
        start_url: get("start_url"),
        scope: get("scope"),
        display: get("display"),
        theme_color: get("theme_color"),
        background_color: get("background_color"),
        icons: value
            .get("icons")
            .map(|v| lenient_icons(v.clone()).unwrap_or_default())
            .unwrap_or_default(),
    })
}

/// Orders manifest icons best first: purpose `any` before others (monochrome
/// last), png before other formats, then 96 px or larger, largest first.
fn rank_manifest_icons(icons: &[ManifestIcon], base: &Url) -> Vec<Url> {
    let mut ranked: Vec<(u32, u32, Url)> = Vec::new();
    for icon in icons {
        let Some(url) = icon
            .src
            .as_deref()
            .and_then(|src| base.join(src.trim()).ok())
        else {
            continue;
        };
        let purposes: Vec<String> = icon
            .purpose
            .as_deref()
            .unwrap_or("any")
            .split_whitespace()
            .map(str::to_ascii_lowercase)
            .collect();
        let purpose_rank = if purposes.is_empty() || purposes.iter().any(|p| p == "any") {
            0
        } else if purposes.iter().any(|p| p == "maskable") {
            1
        } else {
            2
        };
        let size = largest_size(icon.sizes.as_deref());
        let mime = icon.mime.as_deref().unwrap_or("").to_ascii_lowercase();
        let path = url.path().to_ascii_lowercase();
        let png = mime == "image/png" || path.ends_with(".png");
        let svg = mime.contains("svg") || path.ends_with(".svg");
        // Scalable icons count as large; unknown sizes as "not good enough".
        let size = if svg && size == 0 { 512 } else { size };
        let tier = match (png, size >= MIN_GOOD_ICON) {
            (true, true) => 0,
            (false, true) => 1,
            (true, false) => 2,
            (false, false) => 3,
        };
        ranked.push((purpose_rank * 10 + tier, u32::MAX - size, url));
    }
    ranked.sort_by_key(|(a, b, _)| (*a, *b));
    ranked.into_iter().map(|(_, _, url)| url).collect()
}

fn largest_size(sizes: Option<&str>) -> u32 {
    sizes
        .unwrap_or("")
        .split_whitespace()
        .filter_map(|s| {
            let (w, h) = s
                .to_ascii_lowercase()
                .split_once('x')
                .map(|(w, h)| (w.to_owned(), h.to_owned()))?;
            Some(w.parse::<u32>().ok()?.min(h.parse::<u32>().ok()?))
        })
        .max()
        .unwrap_or(0)
}

/* ---------- html ---------- */

#[derive(Debug, Default)]
struct Head {
    title: Option<String>,
    manifest: Option<String>,
    touch_icons: Vec<String>,
    icons: Vec<String>,
    theme_color: Option<String>,
}

/// Walks the tags of the document up to `</head>` (or the first `<body`).
/// It is not an HTML parser: it skips comments, reads quoted and unquoted
/// attributes, and only looks at `title`, `link` and `meta`.
fn scan_head(html: &str) -> Head {
    let mut head = Head::default();
    let bytes = html.as_bytes();
    let lower = html.to_ascii_lowercase();
    let mut i = 0;
    while let Some(offset) = lower[i..].find('<') {
        let start = i + offset;
        let rest = &lower[start..];
        if rest.starts_with("<!--") {
            i = lower[start + 4..]
                .find("-->")
                .map_or(lower.len(), |e| start + 4 + e + 3);
            continue;
        }
        let after = &rest[1..];
        let name_end = 1 + after
            .char_indices()
            .find(|&(idx, c)| !(c.is_ascii_alphanumeric() || (idx == 0 && c == '/')))
            .map_or(after.len(), |(idx, _)| idx);
        let tag = &rest[1..name_end];
        let close = tag_end(bytes, start);
        match tag {
            "/head" | "body" => break,
            "title" => {
                let text_start = close;
                let text_end = lower[text_start..]
                    .find("</title")
                    .map_or(lower.len(), |e| text_start + e);
                if head.title.is_none() {
                    let text = decode_entities(&html[text_start..text_end]);
                    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    head.title = clean(Some(&text));
                }
                i = text_end;
                continue;
            }
            "link" | "meta" => {
                let end = if close > start + name_end && bytes[close - 1] == b'>' {
                    close - 1
                } else {
                    close
                };
                let attrs = parse_attrs(&html[start + name_end..end]);
                let get = |key: &str| {
                    attrs
                        .iter()
                        .find(|(k, _)| k == key)
                        .map(|(_, v)| v.as_str())
                };
                if tag == "link" {
                    let rels: Vec<String> = get("rel")
                        .unwrap_or("")
                        .split_whitespace()
                        .map(str::to_ascii_lowercase)
                        .collect();
                    if let Some(href) = get("href").map(str::trim).filter(|h| !h.is_empty()) {
                        if rels.iter().any(|r| r == "manifest") && head.manifest.is_none() {
                            head.manifest = Some(href.to_owned());
                        } else if rels.iter().any(|r| r.starts_with("apple-touch-icon")) {
                            head.touch_icons.push(href.to_owned());
                        } else if rels.iter().any(|r| r == "icon") {
                            head.icons.push(href.to_owned());
                        }
                    }
                } else if get("name").is_some_and(|n| n.eq_ignore_ascii_case("theme-color"))
                    && head.theme_color.is_none()
                {
                    head.theme_color = get("content").map(str::to_owned);
                }
            }
            _ => {}
        }
        i = close.max(start + 1);
    }
    head
}

/// Index just past the `>` closing the tag that starts at `start`, honoring
/// quotes so a `>` inside an attribute value does not end it.
fn tag_end(bytes: &[u8], start: usize) -> usize {
    let mut quote: Option<u8> = None;
    for (offset, &b) in bytes[start..].iter().enumerate() {
        match (quote, b) {
            (Some(q), _) if b == q => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(b),
            (None, b'>') => return start + offset + 1,
            _ => {}
        }
    }
    bytes.len()
}

fn parse_attrs(s: &str) -> Vec<(String, String)> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            i += 1;
        }
        let key_start = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'=' && b[i] != b'/' {
            i += 1;
        }
        if key_start == i {
            break;
        }
        let key = s[key_start..i].to_ascii_lowercase();
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < b.len() && b[i] == b'=' {
            i += 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
                let q = b[i];
                i += 1;
                let v_start = i;
                while i < b.len() && b[i] != q {
                    i += 1;
                }
                value = decode_entities(&s[v_start..i]);
                i += 1;
            } else {
                let v_start = i;
                while i < b.len() && !b[i].is_ascii_whitespace() {
                    i += 1;
                }
                value = decode_entities(&s[v_start..i]);
            }
        }
        out.push((key, value));
    }
    out
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nDATA";

    type Fixture = Result<(Vec<u8>, Option<&'static str>), FetchError>;

    #[derive(Default)]
    struct Fixtures(HashMap<String, Fixture>);

    impl Fixtures {
        fn page(mut self, url: &str, body: &str) -> Self {
            self.0.insert(
                url.into(),
                Ok((body.as_bytes().to_vec(), Some("text/html"))),
            );
            self
        }
        fn file(mut self, url: &str, body: &[u8]) -> Self {
            self.0.insert(url.into(), Ok((body.to_vec(), None)));
            self
        }
        fn failing(mut self, url: &str, error: FetchError) -> Self {
            self.0.insert(url.into(), Err(error));
            self
        }
    }

    impl Fetcher for Fixtures {
        fn get(&self, url: &Url, limit: usize) -> Result<Fetched, FetchError> {
            match self.0.get(url.as_str()) {
                Some(Ok((body, content_type))) if body.len() <= limit => Ok(Fetched {
                    url: url.clone(),
                    content_type: content_type.map(str::to_owned),
                    body: body.clone(),
                }),
                Some(Ok(_)) => Err(FetchError::TooLarge),
                Some(Err(e)) => Err(e.clone()),
                None => Err(FetchError::Failed("404".into())),
            }
        }
    }

    fn data(mime: &str, body: &[u8]) -> String {
        format!("data:{mime};base64,{}", STANDARD.encode(body))
    }

    #[test]
    fn reads_a_full_manifest_and_picks_the_best_icon() {
        let fixtures = Fixtures::default()
            .page(
                "https://app.example.com/",
                r#"<!doctype html><html><head><title>Fallback title</title>
                <link rel="manifest" href="/site.webmanifest"></head><body></body></html>"#,
            )
            .file(
                "https://app.example.com/site.webmanifest",
                br##"{"name":"Acme Mail","short_name":"Mail","start_url":"/inbox?src=pwa",
                "scope":"/","display":"standalone","theme_color":"#1A73E8","background_color":"white",
                "icons":[
                  {"src":"/i/mask-512.png","sizes":"512x512","type":"image/png","purpose":"maskable"},
                  {"src":"/i/small-48.png","sizes":"48x48","type":"image/png"},
                  {"src":"/i/any-192.png","sizes":"192x192","type":"image/png","purpose":"any"},
                  {"src":"/i/any-512.png","sizes":"512x512","type":"image/png","purpose":"any maskable"},
                  {"oops":true}]}"##,
            )
            .file("https://app.example.com/i/any-512.png", PNG);
        let out = inspect(&fixtures, "https://app.example.com/").unwrap();
        assert!(out.has_manifest);
        assert_eq!(out.name, "Acme Mail");
        assert_eq!(out.short_name.as_deref(), Some("Mail"));
        assert_eq!(out.start_url, "https://app.example.com/inbox?src=pwa");
        assert_eq!(out.scope.as_deref(), Some("https://app.example.com/"));
        assert_eq!(out.display.as_deref(), Some("standalone"));
        assert_eq!(out.theme_color.as_deref(), Some("#1a73e8"));
        assert_eq!(out.background_color, None, "named colors are dropped");
        assert_eq!(out.icon, Some(data("image/png", PNG)));
    }

    #[test]
    fn resolves_relative_urls_against_the_manifest_and_the_page() {
        let fixtures = Fixtures::default()
            .page(
                "https://example.com/docs/index.html",
                r#"<link rel='manifest' href='../meta/app.json'>"#,
            )
            .file(
                "https://example.com/meta/app.json",
                br#"{"short_name":"Docs","start_url":"./home","scope":"./","icons":[{"src":"icons/a.png","sizes":"128x128"}]}"#,
            )
            .file("https://example.com/meta/icons/a.png", PNG);
        let out = inspect(&fixtures, "https://example.com/docs/index.html").unwrap();
        assert_eq!(out.name, "Docs");
        assert_eq!(out.start_url, "https://example.com/meta/home");
        assert_eq!(out.scope.as_deref(), Some("https://example.com/meta/"));
        assert_eq!(out.icon, Some(data("image/png", PNG)));
    }

    #[test]
    fn without_a_manifest_it_uses_the_title_and_the_apple_touch_icon() {
        let fixtures = Fixtures::default()
            .page(
                "https://example.com/",
                "<html><HEAD><TITLE>\n  Plain &amp; Simple \n</TITLE>\
                 <meta name=\"theme-color\" content=\"#fff\">\
                 <!-- <link rel=\"manifest\" href=\"/commented.json\"> -->\
                 <link rel=icon href=/fav.png>\
                 <link rel=\"apple-touch-icon\" sizes=\"180x180\" href=\"/touch.png\"></head></html>",
            )
            .file("https://example.com/touch.png", PNG)
            .file("https://example.com/fav.png", b"\x89PNG\r\n\x1a\nOTHER");
        let out = inspect(&fixtures, "https://example.com/").unwrap();
        assert!(!out.has_manifest);
        assert_eq!(out.name, "Plain & Simple");
        assert_eq!(out.start_url, "https://example.com/");
        assert_eq!(out.theme_color.as_deref(), Some("#fff"));
        assert_eq!(out.icon, Some(data("image/png", PNG)));
    }

    #[test]
    fn falls_back_to_favicon_ico_and_then_to_no_icon() {
        let ico = [0u8, 0, 1, 0, 1, 0];
        let with_ico = Fixtures::default()
            .page("https://example.com/", "<title>x</title>")
            .file("https://example.com/favicon.ico", &ico);
        let out = inspect(&with_ico, "https://example.com/").unwrap();
        assert_eq!(out.icon, Some(data("image/x-icon", &ico)));
        let none = Fixtures::default().page("https://example.com/", "<p>no head</p>");
        let out = inspect(&none, "https://example.com/").unwrap();
        assert_eq!(out.icon, None);
        assert_eq!(out.name, "example.com");
    }

    #[test]
    fn an_oversized_or_fake_icon_is_skipped_for_the_next_candidate() {
        let big = [PNG, &vec![0u8; MAX_ICON_FETCH_BYTES]].concat();
        let html_as_icon = b"<html>not found</html>";
        let fixtures = Fixtures::default()
            .page(
                "https://example.com/",
                r#"<link rel="manifest" href="/m.json"><link rel="apple-touch-icon" href="/touch.png">"#,
            )
            .file(
                "https://example.com/m.json",
                br#"{"name":"A","icons":[{"src":"/huge.png","sizes":"512x512","type":"image/png"},{"src":"/fake.png","sizes":"256x256"}]}"#,
            )
            .file("https://example.com/huge.png", &big)
            .file("https://example.com/fake.png", html_as_icon)
            .file("https://example.com/touch.png", PNG);
        let out = inspect(&fixtures, "https://example.com/").unwrap();
        assert_eq!(out.icon, Some(data("image/png", PNG)));
        let only_huge = Fixtures::default()
            .page("https://example.com/", "<title>t</title>")
            .file(
                "https://example.com/favicon.ico",
                &[vec![0u8, 0, 1, 0], vec![1u8; MAX_ICON_FETCH_BYTES]].concat(),
            );
        assert_eq!(
            inspect(&only_huge, "https://example.com/").unwrap().icon,
            None
        );
        // Under the fetch limit but over the stored data: URL limit.
        let fat = [PNG, &vec![7u8; 200 * 1024]].concat();
        let fixtures = Fixtures::default()
            .page("https://example.com/", "<title>t</title>")
            .file("https://example.com/favicon.ico", &fat);
        assert_eq!(
            inspect(&fixtures, "https://example.com/").unwrap().icon,
            None
        );
    }

    #[test]
    fn svg_icons_are_accepted_but_html_pretending_to_be_svg_is_not() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><rect/></svg>"#;
        let fixtures = Fixtures::default()
            .page("https://example.com/", r#"<link rel="icon" href="/i.svg">"#)
            .file("https://example.com/i.svg", svg);
        let out = inspect(&fixtures, "https://example.com/").unwrap();
        assert_eq!(out.icon, Some(data("image/svg+xml", svg)));
        let page = br#"<html><body><svg></svg></body></html>"#;
        let fixtures = Fixtures::default()
            .page("https://example.com/", r#"<link rel="icon" href="/i.svg">"#)
            .file("https://example.com/i.svg", page);
        assert_eq!(
            inspect(&fixtures, "https://example.com/").unwrap().icon,
            None
        );
    }

    #[test]
    fn a_broken_manifest_falls_back_to_the_page() {
        let fixtures = Fixtures::default()
            .page(
                "https://example.com/",
                r#"<title>Page</title><link rel="manifest" href="/m.json">"#,
            )
            .file("https://example.com/m.json", b"{not json");
        let out = inspect(&fixtures, "https://example.com/").unwrap();
        assert!(!out.has_manifest);
        assert_eq!(out.name, "Page");
        let missing = Fixtures::default().page(
            "https://example.com/",
            r#"<title>Page</title><link rel="manifest" href="/gone.json">"#,
        );
        assert!(
            !inspect(&missing, "https://example.com/")
                .unwrap()
                .has_manifest
        );
    }

    #[test]
    fn rejects_bad_urls_and_reports_fetch_failures() {
        let none = Fixtures::default();
        for bad in [
            "",
            "example.com",
            "file:///etc/passwd",
            "ftp://example.com",
            "javascript:alert(1)",
        ] {
            assert_eq!(inspect(&none, bad), Err(InspectError::InvalidUrl), "{bad}");
        }
        let fixtures = Fixtures::default()
            .failing(
                "https://down.example.com/",
                FetchError::Failed("timed out".into()),
            )
            .failing("https://big.example.com/", FetchError::TooLarge);
        assert_eq!(
            inspect(&fixtures, "https://down.example.com/"),
            Err(InspectError::Fetch(
                "could not load the page: timed out".into()
            ))
        );
        assert_eq!(
            inspect(&fixtures, "https://big.example.com/"),
            Err(InspectError::Fetch("the page is too large".into()))
        );
    }

    #[test]
    fn the_scanner_survives_odd_html() {
        let html =
            "<link rel=\"manifest\" href=\"/a>b.json\"><title>é ü — long</title><link rel=\"icon\"";
        let head = scan_head(html);
        assert_eq!(head.manifest.as_deref(), Some("/a>b.json"));
        assert_eq!(head.title.as_deref(), Some("é ü — long"));
        let _ = scan_head("<");
        let _ = scan_head("<link");
        let _ = scan_head("<link rel=");
        let _ = scan_head("<title>unterminated é");
        let stop = scan_head("<head></head><link rel=\"manifest\" href=\"/late.json\">");
        assert!(stop.manifest.is_none());
    }
}
