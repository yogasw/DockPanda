//! Loopback HTTP v1 adapter. The desktop host supplies the native window opener.

use axum::{
    body::Bytes,
    extract::{ConnectInfo, State},
    http::{header::AUTHORIZATION, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use dockpanda_core::{
    validate_web_url, DomainError, OpenedWindow, PersistedState, Store, StoreError, WindowRequest,
};
use serde::Serialize;
use std::{
    net::SocketAddr,
    sync::{Arc, Mutex, RwLock},
};
use uuid::Uuid;

pub trait WindowOpener: Send + Sync + 'static {
    fn open(&self, url: &str, profile_id: Uuid, profile_name: &str) -> Result<String, String>;
}

#[derive(Clone)]
struct ApiState {
    token: Arc<RwLock<String>>,
    store: Arc<Mutex<Store>>,
    opener: Arc<dyn WindowOpener>,
}

#[derive(Serialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}
#[derive(Serialize)]
struct ErrorBody {
    code: &'static str,
    message: String,
}

#[derive(Clone, Debug)]
pub struct ApiServer {
    token: Arc<RwLock<String>>,
}

impl ApiServer {
    pub fn new(token: String) -> Self {
        Self {
            token: Arc::new(RwLock::new(token)),
        }
    }

    pub fn token(&self) -> String {
        self.token
            .read()
            .map(|token| token.clone())
            .unwrap_or_default()
    }

    pub fn replace_token(&self, token: String) -> Result<(), String> {
        *self
            .token
            .write()
            .map_err(|_| "API token lock poisoned".to_owned())? = token;
        Ok(())
    }

    /// Bind only to IPv4 loopback, so the API cannot be reached from the LAN.
    pub async fn serve(
        self,
        port: u16,
        store: Store,
        opener: Arc<dyn WindowOpener>,
    ) -> std::io::Result<()> {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let listener = tokio::net::TcpListener::bind(addr).await?;
        axum::serve(
            listener,
            self.router(store, opener)
                .into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
    }

    fn router(&self, store: Store, opener: Arc<dyn WindowOpener>) -> Router {
        let state = ApiState {
            token: self.token.clone(),
            store: Arc::new(Mutex::new(store)),
            opener,
        };
        Router::new()
            .route("/health", get(|| async { StatusCode::NO_CONTENT }))
            .route("/v1/windows", post(open_window))
            .route("/v1/profiles", get(list_profiles).post(create_profile))
            .with_state(state)
    }
}

fn authorized(headers: &HeaderMap, expected: &RwLock<String>) -> bool {
    let Ok(expected) = expected.read() else {
        return false;
    };
    headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .is_some_and(|v| !expected.is_empty() && v == expected.as_str())
}

async fn open_window(
    State(state): State<ApiState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !peer.ip().is_loopback() {
        return error(
            StatusCode::FORBIDDEN,
            "loopback_only",
            "API accepts loopback clients only",
        );
    }
    if !authorized(&headers, &state.token) {
        return error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "A valid local bearer token is required",
        );
    }
    let req: WindowRequest = match serde_json::from_slice(&body) {
        Ok(req) => req,
        Err(_) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "Request body must be a valid JSON window request",
            )
        }
    };
    let url = match validate_web_url(&req.url) {
        Ok(url) => url,
        Err(_) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_url",
                "URL must use HTTP or HTTPS",
            )
        }
    };
    let state_store = match lock_and_load(&state.store) {
        Ok(s) => s,
        Err(e) => {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "state_error",
                e.to_string(),
            )
        }
    };
    let profile = match state_store.resolve_profile(req.profile.as_deref()) {
        Ok(p) => p.clone(),
        Err(DomainError::ProfileNotFound) => {
            return error(
                StatusCode::NOT_FOUND,
                "profile_not_found",
                "The requested profile does not exist",
            )
        }
        Err(e) => return error(StatusCode::BAD_REQUEST, "invalid_request", e.to_string()),
    };
    match state.opener.open(url.as_str(), profile.id, &profile.name) {
        Ok(window_id) => (
            StatusCode::CREATED,
            Json(OpenedWindow {
                window_id,
                profile: profile.name,
            }),
        )
            .into_response(),
        Err(message) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "window_open_failed",
            message,
        ),
    }
}

async fn list_profiles(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    if !authorized(&headers, &state.token) {
        return error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "A valid local bearer token is required",
        );
    }
    match lock_and_load(&state.store) {
        Ok(s) => (
            StatusCode::OK,
            Json(s.profiles.into_values().collect::<Vec<_>>()),
        )
            .into_response(),
        Err(e) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "state_error",
            e.to_string(),
        ),
    }
}

async fn create_profile(
    State(state): State<ApiState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !authorized(&headers, &state.token) {
        return error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "A valid local bearer token is required",
        );
    }
    let input: CreateProfile = match serde_json::from_slice(&body) {
        Ok(input) => input,
        Err(_) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "Request body must contain a profile name",
            )
        }
    };
    let guard = match state.store.lock() {
        Ok(g) => g,
        Err(_) => {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "state_error",
                "State lock poisoned",
            )
        }
    };
    let mut data = match guard.load() {
        Ok(s) => s,
        Err(e) => return store_error(e),
    };
    let profile = match data.create_profile(&input.name) {
        Ok(p) => p.clone(),
        Err(e) => return error(StatusCode::BAD_REQUEST, "invalid_profile", e.to_string()),
    };
    if let Err(e) = guard.save(&data) {
        return store_error(e);
    }
    (StatusCode::CREATED, Json(profile)).into_response()
}

#[derive(serde::Deserialize)]
struct CreateProfile {
    name: String,
}
fn lock_and_load(store: &Arc<Mutex<Store>>) -> Result<PersistedState, StoreError> {
    store
        .lock()
        .map_err(|_| StoreError::Io(std::io::Error::other("state lock poisoned")))?
        .load()
}
fn store_error(e: StoreError) -> Response {
    error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "state_error",
        e.to_string(),
    )
}
fn error(status: StatusCode, code: &'static str, message: impl Into<String>) -> Response {
    (
        status,
        Json(ErrorEnvelope {
            error: ErrorBody {
                code,
                message: message.into(),
            },
        }),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{to_bytes, Body},
        http::{header::CONTENT_TYPE, Request},
    };
    use std::sync::Arc;
    use tower::ServiceExt;

    struct TestOpener;
    impl WindowOpener for TestOpener {
        fn open(
            &self,
            _url: &str,
            _profile_id: Uuid,
            _profile_name: &str,
        ) -> Result<String, String> {
            Ok("win-test".into())
        }
    }

    async fn send(path: &str, auth: Option<&str>, body: &'static str) -> Response {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let router = ApiServer::new("secret".into()).router(store, Arc::new(TestOpener));
        let mut builder = Request::builder()
            .method("POST")
            .uri(path)
            .header(CONTENT_TYPE, "application/json");
        if let Some(value) = auth {
            builder = builder.header(AUTHORIZATION, value);
        }
        let mut request = builder.body(Body::from(body)).unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 12345))));
        let result = router.oneshot(request).await.unwrap();
        result
    }

    async fn post_code(response: Response) -> (StatusCode, String) {
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 16 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        (
            status,
            json["error"]["code"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        )
    }

    #[tokio::test]
    async fn rejects_unauthorized_before_parsing_body() {
        let response = send("/v1/windows", None, "not json").await;
        assert_eq!(
            post_code(response).await,
            (StatusCode::UNAUTHORIZED, "unauthorized".into())
        );
    }

    #[tokio::test]
    async fn returns_stable_bad_request_for_malformed_json() {
        let response = send("/v1/windows", Some("Bearer secret"), "not json").await;
        assert_eq!(
            post_code(response).await,
            (StatusCode::BAD_REQUEST, "invalid_request".into())
        );
    }

    #[tokio::test]
    async fn returns_stable_profile_not_found() {
        let response = send(
            "/v1/windows",
            Some("Bearer secret"),
            r#"{"url":"https://example.com","profile":"missing"}"#,
        )
        .await;
        assert_eq!(
            post_code(response).await,
            (StatusCode::NOT_FOUND, "profile_not_found".into())
        );
    }

    #[tokio::test]
    async fn creates_window_for_valid_request() {
        let response = send(
            "/v1/windows",
            Some("Bearer secret"),
            r#"{"url":"https://example.com"}"#,
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let bytes = to_bytes(response.into_body(), 16 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["windowId"], "win-test");
        assert_eq!(json["profile"], "default");
    }
}
