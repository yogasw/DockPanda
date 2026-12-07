//! The in-process command layer behind `window.dockpanda`.
//!
//! A page opened inside DockPanda calls named operations through the host's
//! IPC bridge; there is no server and no token. The host passes the page's
//! real origin (read from the webview, never from the page) and this module
//! does three things: it checks the origin's permission, asks the user once
//! (Allow / Don't allow) the first time an origin uses the SDK, and runs the operation against the same handlers the
//! shell uses.

use super::{lock_and_load, ApiServer};
use axum::{
    body::{to_bytes, Body},
    extract::ConnectInfo,
    http::{header, Method, Request},
};
use dockpanda_core::{unix_now, Access, Connectivity, DomainError, Policy, Store};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::watch;
use tower::ServiceExt;
use uuid::Uuid;

/// A card nobody answers expires after this long and reads as not allowed.
pub const ASK_TTL: Duration = Duration::from_secs(180);
const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;
/// Longest an `events.poll` call waits for the first event.
const MAX_POLL_WAIT_MS: u64 = 30_000;
const MAX_POLL_EVENTS: usize = 64;

/// One operation: its HTTP-free name, and the handler it runs. `{name}` in the
/// path is filled from the argument of the same name; the other arguments are
/// the JSON body.
struct Op {
    name: &'static str,
    method: Method,
    path: &'static str,
}

const fn op(name: &'static str, method: Method, path: &'static str) -> Op {
    Op { name, method, path }
}

fn ops() -> Vec<Op> {
    vec![
        op("capabilities.get", Method::GET, "/v1/capabilities"),
        op("profiles.list", Method::GET, "/v1/profiles"),
        op("profiles.create", Method::POST, "/v1/profiles"),
        op("windows.open", Method::POST, "/v1/windows"),
        op("shortcuts.list", Method::GET, "/v1/shortcuts"),
        op("shortcuts.create", Method::POST, "/v1/shortcuts"),
        op("shortcuts.update", Method::PATCH, "/v1/shortcuts/{id}"),
        op("shortcuts.remove", Method::DELETE, "/v1/shortcuts/{id}"),
        op("shortcuts.open", Method::POST, "/v1/shortcuts/{id}/open"),
        op(
            "shortcuts.addProfile",
            Method::POST,
            "/v1/shortcuts/{id}/profiles",
        ),
        op(
            "shortcuts.removeProfile",
            Method::DELETE,
            "/v1/shortcuts/{id}/profiles/{profileId}",
        ),
        op(
            "shortcuts.createFromTemplate",
            Method::POST,
            "/v1/shortcuts/from-template",
        ),
        op(
            "shortcuts.createDesktopShortcut",
            Method::POST,
            "/v1/shortcuts/{id}/desktop-shortcut",
        ),
        op("settings.get", Method::GET, "/v1/settings"),
        op("settings.set", Method::PUT, "/v1/settings"),
        op("manifest.get", Method::GET, "/v1/shortcuts/{id}/manifest"),
        op("manifest.set", Method::PUT, "/v1/shortcuts/{id}/manifest"),
        op(
            "manifest.patch",
            Method::PATCH,
            "/v1/shortcuts/{id}/manifest",
        ),
        op("manifest.validate", Method::POST, "/v1/manifests/validate"),
        op("manifest.schema", Method::GET, "/v1/manifest/schema"),
        op("templates.list", Method::GET, "/v1/templates"),
        op("theme.get", Method::GET, "/v1/theme"),
        op("theme.set", Method::PUT, "/v1/theme"),
        op("theme.reset", Method::DELETE, "/v1/theme"),
        op("apps.list", Method::GET, "/v1/apps"),
        op("apps.inspect", Method::POST, "/v1/apps/inspect"),
        op("apps.windows", Method::GET, "/v1/apps/{id}/windows"),
        op("installedApps.list", Method::GET, "/v1/installed-apps"),
        op(
            "installedApps.launch",
            Method::POST,
            "/v1/installed-apps/{id}/launch",
        ),
        op("panels.list", Method::GET, "/v1/panels"),
        op("panels.open", Method::POST, "/v1/panels"),
        op("panels.action", Method::POST, "/v1/panels/{id}/actions"),
        op(
            "panels.beginGesture",
            Method::POST,
            "/v1/panels/gesture/begin",
        ),
        op("panels.endGesture", Method::POST, "/v1/panels/gesture/end"),
        op("panels.getLayout", Method::GET, "/v1/panels/layout"),
        op("panels.setLayout", Method::PATCH, "/v1/panels/layout"),
        op("window.get", Method::GET, "/v1/window"),
        op("window.action", Method::POST, "/v1/window/actions"),
        op(
            "window.setAlwaysOnTop",
            Method::PUT,
            "/v1/window/always-on-top",
        ),
        op("window.setSize", Method::PUT, "/v1/window/size"),
        op("window.setPosition", Method::PUT, "/v1/window/position"),
        op("window.setFullscreen", Method::PUT, "/v1/window/fullscreen"),
        op(
            "notifications.getPermission",
            Method::GET,
            "/v1/panels/{id}/notification-permission",
        ),
        op(
            "notifications.requestPermission",
            Method::POST,
            "/v1/panels/{id}/notification-permission",
        ),
        op(
            "notifications.setPolicy",
            Method::PUT,
            "/v1/panels/{id}/notification-policy",
        ),
        op("audio.setMuted", Method::PUT, "/v1/panels/{id}/audio"),
        op("audio.playCue", Method::POST, "/v1/audio/cues/{id}/play"),
        // Answered by the event bus itself, so it has no handler path.
        op("events.poll", Method::GET, ""),
        // Answered from the connection state the host keeps.
        op("network.get", Method::GET, ""),
    ]
}

/// Every operation name a page may call.
pub fn operation_names() -> Vec<&'static str> {
    ops().iter().map(|o| o.name).collect()
}

/// A failed bridge call. `code` is stable: pages switch on it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BridgeError {
    pub status: u16,
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

impl BridgeError {
    fn new(status: u16, code: &str, message: impl Into<String>) -> Self {
        Self {
            status,
            code: code.to_owned(),
            message: message.into(),
            details: None,
        }
    }
}

impl std::fmt::Display for BridgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

/// The Allow / Don't allow card the shell shows once per origin.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OriginPrompt {
    pub request_id: String,
    pub origin: String,
}

type AskNotifier = Arc<dyn Fn(OriginPrompt) + Send + Sync>;

struct AskEntry {
    prompt: OriginPrompt,
    answer: watch::Sender<Option<bool>>,
}

/// Cards waiting for the user. Memory only: a restart forgets them (and the
/// page's call has failed by then).
#[derive(Default)]
pub(crate) struct Asks {
    entries: Mutex<Vec<AskEntry>>,
    notifier: Mutex<Option<AskNotifier>>,
    ttl: Mutex<Option<Duration>>,
}

enum AskOutcome {
    Allowed,
    Denied,
    TimedOut,
}

impl Asks {
    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<AskEntry>> {
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Shows the card (or joins the one already showing for the same origin
    /// origin) and waits for the answer.
    async fn ask(&self, origin: &str) -> AskOutcome {
        let (mut receiver, id, fresh) = {
            let mut entries = self.lock();
            match entries.iter().find(|e| e.prompt.origin == origin) {
                Some(entry) => (
                    entry.answer.subscribe(),
                    entry.prompt.request_id.clone(),
                    None,
                ),
                None => {
                    let (answer, receiver) = watch::channel(None);
                    let prompt = OriginPrompt {
                        request_id: Uuid::new_v4().to_string(),
                        origin: origin.to_owned(),
                    };
                    entries.push(AskEntry {
                        prompt: prompt.clone(),
                        answer,
                    });
                    (receiver, prompt.request_id.clone(), Some(prompt))
                }
            }
        };
        if let Some(prompt) = fresh {
            let callback = self.notifier.lock().ok().and_then(|n| n.clone());
            if let Some(callback) = callback {
                callback(prompt);
            }
        }
        let ttl = self.ttl.lock().ok().and_then(|t| *t).unwrap_or(ASK_TTL);
        let waited = tokio::time::timeout(ttl, receiver.wait_for(|v| v.is_some())).await;
        match waited {
            Ok(Ok(value)) => match *value {
                Some(true) => AskOutcome::Allowed,
                _ => AskOutcome::Denied,
            },
            _ => {
                self.lock().retain(|e| e.prompt.request_id != id);
                AskOutcome::TimedOut
            }
        }
    }

    fn pending(&self) -> Option<OriginPrompt> {
        self.lock().first().map(|e| e.prompt.clone())
    }

    fn take(&self, request_id: &str) -> Option<AskEntry> {
        let mut entries = self.lock();
        let index = entries
            .iter()
            .position(|e| e.prompt.request_id == request_id)?;
        Some(entries.remove(index))
    }
}

impl ApiServer {
    /// Called with every new card, so the host can tell the shell.
    pub fn set_ask_notifier(&self, notifier: impl Fn(OriginPrompt) + Send + Sync + 'static) {
        if let Ok(mut slot) = self.asks.notifier.lock() {
            *slot = Some(Arc::new(notifier));
        }
    }

    /// Shortens the card's lifetime (tests only).
    #[doc(hidden)]
    pub fn with_ask_ttl(self, ttl: Duration) -> Self {
        if let Ok(mut slot) = self.asks.ttl.lock() {
            *slot = Some(ttl);
        }
        self
    }

    /// The card waiting for the user, if any (the shell asks when it starts).
    pub fn pending_ask(&self) -> Option<OriginPrompt> {
        self.asks.pending()
    }

    /// Allow or Deny from the shell. The answer is stored for the origin
    /// before the waiting page call continues.
    pub fn resolve_ask(&self, request_id: &str, allow: bool) -> Result<OriginPrompt, String> {
        let store = self.store.get().ok_or("DockPanda is not ready")?;
        let entry = self
            .asks
            .take(request_id)
            .ok_or_else(|| "unknown request".to_owned())?;
        let policy = if allow { Policy::Allow } else { Policy::Block };
        let saved = self.save_with(store, |state| {
            state
                .set_origin_policy(&entry.prompt.origin, policy)
                .map(|_| ())
        });
        // Wake the page even when saving failed; it then asks again next time.
        let _ = entry.answer.send(Some(allow && saved.is_ok()));
        saved?;
        Ok(entry.prompt)
    }

    /// The remembered decision for a page's origin, for the "This site" toggle.
    pub fn origin_policy(&self, origin: &str) -> Result<Option<Policy>, String> {
        let store = self.store.get().ok_or("DockPanda is not ready")?;
        Ok(lock_and_load(store)
            .map_err(|e| e.to_string())?
            .origin_policy(origin))
    }

    /// Flips an origin between Allow and Block.
    pub fn set_origin_policy(&self, origin: &str, policy: Policy) -> Result<(), String> {
        let store = self.store.get().ok_or("DockPanda is not ready")?;
        self.save_with(store, |state| {
            state.set_origin_policy(origin, policy).map(|_| ())
        })
    }

    fn save_with(
        &self,
        store: &Arc<Mutex<Store>>,
        change: impl FnOnce(&mut dockpanda_core::PersistedState) -> Result<(), DomainError>,
    ) -> Result<(), String> {
        let guard = store.lock().map_err(|_| "state lock poisoned".to_owned())?;
        let mut state = guard.load().map_err(|e| e.to_string())?;
        change(&mut state).map_err(|e| e.to_string())?;
        guard.save(&state).map_err(|e| e.to_string())
    }

    /// Runs one operation for a page. `origin` is what the host read from the
    /// webview. `args` holds the path values and the request body.
    pub async fn bridge_call(
        &self,
        origin: &str,
        operation: &str,
        args: Value,
    ) -> Result<Value, BridgeError> {
        let found = ops().into_iter().find(|o| o.name == operation);
        let Some(found) = found else {
            return Err(BridgeError::new(
                404,
                "unknown_operation",
                format!("DockPanda has no operation named {operation}"),
            ));
        };
        let store = self
            .store
            .get()
            .ok_or_else(|| BridgeError::new(503, "unavailable", "DockPanda is not ready"))?;
        self.authorize(store, origin).await?;
        if operation == "events.poll" {
            return Ok(self.poll_events(&args).await);
        }
        if operation == "network.get" {
            return Ok(self.network_value());
        }
        let router = self
            .inproc
            .get()
            .ok_or_else(|| BridgeError::new(503, "unavailable", "DockPanda is not ready"))?
            .clone();
        let request = build_request(&found, &args)?;
        let response = router
            .oneshot(request)
            .await
            .map_err(|_| BridgeError::new(500, "internal", "The operation failed"))?;
        let status = response.status();
        let bytes = to_bytes(response.into_body(), MAX_RESPONSE_BYTES)
            .await
            .map_err(|_| BridgeError::new(500, "internal", "The answer was too large"))?;
        let payload: Value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(Value::Null)
        };
        if status.is_client_error() || status.is_server_error() {
            let body = &payload["error"];
            return Err(BridgeError {
                status: status.as_u16(),
                code: body["code"].as_str().unwrap_or("request_failed").to_owned(),
                message: body["message"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("DockPanda returned {status}")),
                details: body.get("details").cloned(),
            });
        }
        Ok(payload)
    }

    /// The origin's single decision; asked once, the first time it is used.
    async fn authorize(
        &self,
        store: &Arc<Mutex<Store>>,
        raw_origin: &str,
    ) -> Result<(), BridgeError> {
        let origin = dockpanda_core::page_origin(raw_origin).map_err(|_| {
            BridgeError::new(
                403,
                "origin_unsupported",
                "The DockPanda SDK works only in pages with an http or https origin",
            )
        })?;
        let state =
            lock_and_load(store).map_err(|e| BridgeError::new(500, "internal", e.to_string()))?;
        let verdict = state
            .check_access(&origin)
            .map_err(|e| BridgeError::new(403, "origin_unsupported", e.to_string()))?;
        match verdict {
            Access::Allowed => {}
            Access::Blocked => return Err(denied(&origin)),
            Access::Ask => match self.asks.ask(&origin).await {
                AskOutcome::Allowed => {}
                AskOutcome::Denied => return Err(denied(&origin)),
                AskOutcome::TimedOut => {
                    return Err(BridgeError::new(
                        403,
                        "permission_timeout",
                        "The user did not answer the permission card in time",
                    ))
                }
            },
        }
        // A decision changed while the card was open still wins.
        if let Ok(fresh) = lock_and_load(store) {
            if fresh.check_access(&origin) != Ok(Access::Allowed) {
                return Err(denied(&origin));
            }
        }
        let _ = self.save_with(store, |state| {
            state.record_origin_use(&origin, unix_now());
            Ok(())
        });
        Ok(())
    }

    /// `{ state, online, hint }` for the connection to the app's server.
    fn network_value(&self) -> Value {
        let state = self.connectivity();
        json!({ "state": state, "online": state == Connectivity::Online, "hint": state.hint() })
    }

    /// The host reports what it learned about reaching the app's server. A change
    /// becomes a `network.changed` event for pages that listen.
    pub fn set_connectivity(&self, state: Connectivity) {
        let changed = self
            .net
            .lock()
            .map(|mut current| std::mem::replace(&mut *current, state) != state)
            .unwrap_or(false);
        if changed {
            self.events
                .network_changed(&serde_json::to_value(self.network_value()).unwrap_or_default());
        }
    }

    /// The last connection state the host reported (`Online` until told otherwise).
    pub fn connectivity(&self) -> Connectivity {
        self.net
            .lock()
            .map(|state| *state)
            .unwrap_or(Connectivity::Online)
    }

    async fn poll_events(&self, args: &Value) -> Value {
        let args = &args["body"];
        let last = args
            .get("lastEventId")
            .and_then(Value::as_str)
            .and_then(|v| Uuid::parse_str(v).ok());
        let wait = args
            .get("waitMs")
            .and_then(Value::as_u64)
            .unwrap_or(MAX_POLL_WAIT_MS)
            .min(MAX_POLL_WAIT_MS);
        let events = self
            .events
            .poll(last, Duration::from_millis(wait), MAX_POLL_EVENTS)
            .await;
        json!({ "events": events })
    }
}

fn denied(origin: &str) -> BridgeError {
    BridgeError::new(
        403,
        "permission_denied",
        format!("The user did not allow {origin} to use DockPanda"),
    )
}

/// Builds the handler request. `args` is `{ path?: {name: string}, body?: any }`:
/// path values fill the `{name}` parts of the operation's path, `body` is the JSON
/// body. Keeping them apart means a body field can never collide with a path value.
fn build_request(op: &Op, args: &Value) -> Result<Request<Body>, BridgeError> {
    let invalid = |message: String| BridgeError::new(400, "invalid_arguments", message);
    let (paths, body) = match args {
        Value::Null => (None, None),
        Value::Object(map) => (map.get("path"), map.get("body")),
        _ => return Err(invalid("Arguments must be an object".into())),
    };
    let mut path = String::new();
    let mut remaining = op.path;
    while let Some(start) = remaining.find('{') {
        let end = remaining[start..]
            .find('}')
            .map(|i| start + i)
            .ok_or_else(|| BridgeError::new(500, "internal", "bad operation path"))?;
        path.push_str(&remaining[..start]);
        let key = &remaining[start + 1..end];
        let value = match paths.and_then(|p| p.get(key)) {
            Some(Value::String(v)) if !v.is_empty() => v,
            _ => {
                return Err(invalid(format!(
                    "{} needs a string path value named {key}",
                    op.name
                )))
            }
        };
        path.push_str(&encode_segment(value));
        remaining = &remaining[end + 1..];
    }
    path.push_str(remaining);
    let body = match (&op.method, body) {
        (&Method::PUT | &Method::PATCH, None | Some(Value::Null)) => Some(json!({})),
        (&Method::GET | &Method::DELETE, _) => None,
        (_, Some(Value::Null) | None) => None,
        (_, Some(body)) => Some(body.clone()),
    };
    let builder = Request::builder().method(op.method.clone()).uri(path);
    let request = match body {
        Some(body) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string())),
        None => builder.body(Body::empty()),
    };
    let mut request =
        request.map_err(|_| BridgeError::new(500, "internal", "bad operation request"))?;
    // Handlers that check the peer see a loopback caller: this one is in-process.
    request
        .extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 0))));
    Ok(request)
}

/// Percent-encodes one path segment (everything but unreserved characters).
fn encode_segment(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub mod page;

#[cfg(test)]
mod tests;
