//! Pairing endpoints: a site or app asks to connect, the user answers in the
//! shell, and an allowed requester picks up its own token exactly once.

use super::{
    authorized_master, error, lock_and_load, request_origin, store_error, unauthorized_response,
    ApiServer, ApiState,
};
use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use dockpanda_core::{
    local_origin, normalize_origin, normalize_scopes, unix_now, validate_connect_name,
    ConnectBroker, ConnectError, ConnectKind, ConnectRequest, ConnectStatus, Grant,
};
use serde::{Deserialize, Serialize};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use uuid::Uuid;

/// How long `GET /v1/connect/{id}` waits for an answer before saying "pending".
pub(crate) const LONG_POLL: Duration = Duration::from_secs(25);
const POLL_STEP: Duration = Duration::from_millis(150);

type Notifier = Arc<dyn Fn(ConnectPrompt) + Send + Sync>;

/// The broker plus the host callback that tells the shell a request arrived.
#[derive(Default)]
pub(crate) struct Connect {
    pub(crate) broker: ConnectBroker,
    notifier: Mutex<Option<Notifier>>,
    poll: Mutex<Option<Duration>>,
}

impl Connect {
    fn notify(&self, prompt: ConnectPrompt) {
        let callback = self.notifier.lock().ok().and_then(|n| n.clone());
        if let Some(callback) = callback {
            callback(prompt);
        }
    }

    fn poll_timeout(&self) -> Duration {
        self.poll.lock().ok().and_then(|p| *p).unwrap_or(LONG_POLL)
    }
}

/// A request the user has to answer, as the shell shows it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConnectPrompt {
    pub request_id: String,
    pub origin: String,
    pub name: String,
    /// True for a local script (no browser origin).
    pub local: bool,
    /// Extra permissions the app asks for, such as `apps.launch`.
    pub scopes: Vec<String>,
}

impl From<&ConnectRequest> for ConnectPrompt {
    fn from(r: &ConnectRequest) -> Self {
        Self {
            request_id: r.id.to_string(),
            origin: r.origin.clone(),
            name: r.name.clone(),
            local: r.kind == ConnectKind::Local,
            scopes: r.scopes.clone(),
        }
    }
}

/// A grant as listed to the user. The token hash never leaves the state file.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GrantView {
    pub origin: String,
    pub name: String,
    pub local: bool,
    pub created_at: u64,
    pub last_used_at: Option<u64>,
    /// False for a migrated website that has to connect again.
    pub has_token: bool,
    /// Extra permissions the user allowed, such as `apps.launch`.
    pub scopes: Vec<String>,
}

impl From<&Grant> for GrantView {
    fn from(g: &Grant) -> Self {
        Self {
            origin: g.origin.clone(),
            name: g.name.clone(),
            local: g.is_local(),
            created_at: g.created_at,
            last_used_at: g.last_used_at,
            has_token: !g.token_hash.is_empty(),
            scopes: g.scopes.clone(),
        }
    }
}

impl ApiServer {
    /// Called with every new pairing request, so the host can show the card.
    pub fn set_connect_notifier(&self, notifier: impl Fn(ConnectPrompt) + Send + Sync + 'static) {
        if let Ok(mut slot) = self.connect.notifier.lock() {
            *slot = Some(Arc::new(notifier));
        }
    }

    /// Shortens the long-poll wait (tests only need a few milliseconds).
    #[doc(hidden)]
    pub fn with_connect_poll_timeout(self, timeout: Duration) -> Self {
        if let Ok(mut slot) = self.connect.poll.lock() {
            *slot = Some(timeout);
        }
        self
    }

    /// The request waiting for the user, if any.
    pub fn pending_connect(&self) -> Option<ConnectPrompt> {
        self.connect
            .broker
            .pending(unix_now())
            .as_ref()
            .map(Into::into)
    }

    /// Allow or Deny, from the shell. Allow stores a grant (the hash of a new
    /// token) before the requester can read the token.
    pub fn resolve_connect(&self, request_id: &str, allow: bool) -> Result<ConnectPrompt, String> {
        let id = Uuid::parse_str(request_id).map_err(|_| "unknown request".to_owned())?;
        let now = unix_now();
        let request = if allow {
            let store = self.store.get().ok_or("the local API is not running")?;
            self.connect.broker.approve(id, now, |request, hash| {
                let store = store.lock().map_err(|_| "state lock poisoned".to_owned())?;
                let mut data = store.load().map_err(|e| e.to_string())?;
                data.upsert_grant_scoped(
                    &request.origin,
                    &request.name,
                    hash,
                    now,
                    &request.scopes,
                )
                .map_err(|e| e.to_string())?;
                store.save(&data).map_err(|e| e.to_string())
            })
        } else {
            self.connect.broker.deny(id, now)
        }
        .map_err(|e| match e {
            ConnectError::Persist(message) => message,
            _ => "this request is no longer waiting".to_owned(),
        })?;
        Ok((&request).into())
    }

    /// Everything the user allowed so far, newest first.
    pub fn list_grants(&self) -> Result<Vec<GrantView>, String> {
        let store = self.store.get().ok_or("the local API is not running")?;
        let data = lock_and_load(store).map_err(|e| e.to_string())?;
        let mut grants: Vec<GrantView> = data.grants.iter().map(Into::into).collect();
        grants.sort_by_key(|g| std::cmp::Reverse(g.created_at));
        Ok(grants)
    }

    /// Revokes one grant. Its token stops working at once and its event streams end.
    pub fn revoke_grant(&self, origin: &str) -> Result<bool, String> {
        let store = self.store.get().ok_or("the local API is not running")?;
        let guard = store.lock().map_err(|_| "state lock poisoned".to_owned())?;
        let mut data = guard.load().map_err(|e| e.to_string())?;
        let removed = data.remove_grant(origin);
        if removed {
            guard.save(&data).map_err(|e| e.to_string())?;
        }
        Ok(removed)
    }
}

#[derive(Deserialize, Default)]
struct ConnectBody {
    name: Option<String>,
    kind: Option<String>,
    /// Extra permissions to ask the user for, like `["apps.launch"]`.
    #[serde(default)]
    scopes: Vec<String>,
}

/// `POST /v1/connect`. No bearer token: a browser page is identified by its
/// `Origin` header, a local script by `{"name": "...", "kind": "local"}`.
pub(crate) async fn request_connect(
    State(state): State<ApiState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let input = if body.iter().all(u8::is_ascii_whitespace) {
        ConnectBody::default()
    } else {
        match serde_json::from_slice::<ConnectBody>(&body) {
            Ok(input) => input,
            Err(_) => {
                return error(
                    StatusCode::BAD_REQUEST,
                    "invalid_request",
                    "Request body must be a JSON object like {\"name\": \"My app\"}",
                )
            }
        }
    };
    let (origin, name, kind) = match request_origin(&headers) {
        Some(raw) => {
            let Ok(origin) = normalize_origin(raw) else {
                return error(
                    StatusCode::BAD_REQUEST,
                    "invalid_origin",
                    "The Origin header is not a web origin, so DockPanda cannot ask the user about it",
                );
            };
            let name = match input.name.as_deref() {
                Some(raw) => validate_connect_name(raw),
                None => validate_connect_name(&origin.chars().take(64).collect::<String>()),
            };
            (origin, name, ConnectKind::Browser)
        }
        None => {
            let local = input.kind.as_deref() == Some("local");
            let Some(raw) = input.name.as_deref().filter(|_| local) else {
                return error(
                    StatusCode::BAD_REQUEST,
                    "origin_required",
                    "Send from a browser page, or use {\"name\": \"...\", \"kind\": \"local\"} from a local script",
                );
            };
            let name = validate_connect_name(raw);
            (
                local_origin(name.as_deref().unwrap_or_default()),
                name,
                ConnectKind::Local,
            )
        }
    };
    let Ok(name) = name else {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_name",
            "name must be 1 to 64 characters without control characters",
        );
    };
    let Ok(scopes) = normalize_scopes(&input.scopes) else {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_scopes",
            "scopes may only list: apps.launch",
        );
    };
    match state
        .connect
        .broker
        .submit_scoped(origin, name, kind, unix_now(), scopes)
    {
        Ok(request) => {
            let prompt = ConnectPrompt::from(&request);
            state.events.connect_requested(
                &prompt.request_id,
                &prompt.origin,
                &prompt.name,
                &prompt.scopes,
            );
            state.connect.notify(prompt);
            (
                StatusCode::ACCEPTED,
                Json(serde_json::json!({ "requestId": request.id })),
            )
                .into_response()
        }
        Err(ConnectError::RequestPending) => error(
            StatusCode::TOO_MANY_REQUESTS,
            "request_pending",
            "Another app is waiting for the user's answer. Try again in a moment",
        ),
        Err(ConnectError::RecentlyDenied { retry_after_secs }) => {
            let mut response = error(
                StatusCode::TOO_MANY_REQUESTS,
                "recently_denied",
                "The user denied this app recently, so it cannot ask again yet",
            );
            if let Ok(value) = HeaderValue::from_str(&retry_after_secs.to_string()) {
                response.headers_mut().insert(header::RETRY_AFTER, value);
            }
            response
        }
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "connect_failed",
            "The request could not be queued",
        ),
    }
}

/// `GET /v1/connect/{id}`: long-polls up to 25 seconds. The token comes back
/// once, on the first poll after Allow.
pub(crate) async fn poll_connect(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let not_found = || {
        error(
            StatusCode::NOT_FOUND,
            "request_not_found",
            "No such pairing request",
        )
    };
    let Ok(id) = Uuid::parse_str(&id) else {
        return not_found();
    };
    let deadline = Instant::now() + state.connect.poll_timeout();
    loop {
        match state
            .connect
            .broker
            .status(id, request_origin(&headers), unix_now())
        {
            Ok(ConnectStatus::Pending) => {
                if Instant::now() >= deadline {
                    return Json(serde_json::json!({ "status": "pending" })).into_response();
                }
                tokio::time::sleep(POLL_STEP).await;
            }
            Ok(ConnectStatus::Allowed(token)) => {
                let mut body = serde_json::json!({ "status": "allowed" });
                if let Some(token) = token {
                    body["token"] = token.into();
                }
                let mut response = Json(body).into_response();
                response
                    .headers_mut()
                    .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                return response;
            }
            Ok(ConnectStatus::Denied) => {
                return Json(serde_json::json!({ "status": "denied" })).into_response()
            }
            Err(_) => return not_found(),
        }
    }
}

/// `GET /v1/grants` (master token, no browser origin).
pub(crate) async fn list_grants(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    if !authorized_master(&headers, &state) {
        return unauthorized_response();
    }
    let data = match lock_and_load(&state.store) {
        Ok(data) => data,
        Err(e) => return store_error(e),
    };
    let grants: Vec<GrantView> = data.grants.iter().map(Into::into).collect();
    Json(serde_json::json!({ "grants": grants })).into_response()
}

#[derive(Deserialize)]
pub(crate) struct RevokeQuery {
    origin: String,
}

/// `DELETE /v1/grants?origin=...` (master token, no browser origin).
pub(crate) async fn revoke_grant(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Query(query): Query<RevokeQuery>,
) -> Response {
    if !authorized_master(&headers, &state) {
        return unauthorized_response();
    }
    let guard = match state.store.lock() {
        Ok(guard) => guard,
        Err(_) => {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "state_error",
                "state lock poisoned",
            )
        }
    };
    let mut data = match guard.load() {
        Ok(data) => data,
        Err(e) => return store_error(e),
    };
    // Web origins are matched in their normalized form, like they were stored.
    let origin = normalize_origin(&query.origin).unwrap_or(query.origin);
    if !data.remove_grant(&origin) {
        return error(
            StatusCode::NOT_FOUND,
            "grant_not_found",
            "No grant for that origin",
        );
    }
    if let Err(e) = guard.save(&data) {
        return store_error(e);
    }
    StatusCode::NO_CONTENT.into_response()
}
