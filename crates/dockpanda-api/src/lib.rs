//! Loopback HTTP v1 adapter. The desktop host supplies the native window opener.

mod bridge;
mod connect;
mod events;
pub use events::{badge_count, parse_notification_report, NOTIFICATION_SHIM};
mod inspect;
mod installed;
mod manifest;
mod panels;
mod theme;
pub mod update;
mod window;
pub use bridge::{
    operation_names,
    page::{bridge_script, parse_bridge_call, reply_script, BridgeCall},
    BridgeError, ScopePrompt,
};
pub use connect::{ConnectPrompt, GrantView};
pub use dockpanda_core::apps::{AppKind, AppsError, InstalledApp};
pub use dockpanda_core::{NativeApp, NativeRect, NativeTarget, NativeWindow, Theme, ThemeMode};
pub use inspect::{
    inspect, inspect_app, AppInspection, FetchError, Fetched, Fetcher, InspectError, UreqFetcher,
};
pub use panels::{
    PanelAction, PanelDescriptor, PanelKind, PanelLayout, PanelLayoutItem, PanelPlacement,
};
pub use window::{WindowAction, WindowPosition, WindowSize, WindowState};

use axum::{
    body::Bytes,
    extract::{ConnectInfo, Path, Request, State},
    http::{
        header::{self, AUTHORIZATION},
        HeaderMap, HeaderValue, Method, StatusCode,
    },
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use dockpanda_core::{
    unix_now, validate_icon, validate_theme_color, validate_web_url, DomainError, OpenedWindow,
    PersistedState, Store, StoreError, WindowRequest,
};
use serde::{Deserialize, Serialize};
use std::{
    net::SocketAddr,
    sync::{Arc, Mutex, OnceLock, RwLock},
};
use uuid::Uuid;

pub trait WindowOpener: Send + Sync + 'static {
    fn open(&self, url: &str, profile_id: Uuid, profile_name: &str) -> Result<String, String>;

    /// `dashboard` asks the host to give the page the dashboard bridge.
    fn open_shortcut(
        &self,
        _shortcut_id: Uuid,
        url: &str,
        profile_id: Uuid,
        profile_name: &str,
        _dashboard: bool,
    ) -> Result<String, String> {
        self.open(url, profile_id, profile_name)
    }

    /// Opens a panel at a given place. A backend that cannot place panels
    /// answers `panel_placement_unsupported` instead of ignoring the request.
    fn open_placed(
        &self,
        url: &str,
        profile_id: Uuid,
        profile_name: &str,
        placement: &PanelPlacement,
    ) -> Result<String, String> {
        if placement.is_empty() {
            self.open(url, profile_id, profile_name)
        } else {
            Err("panel_placement_unsupported".into())
        }
    }

    fn supports_panel_management(&self) -> bool {
        false
    }
    fn list_panels(&self) -> Result<Vec<PanelDescriptor>, String> {
        Err("Panel management is unavailable".into())
    }
    fn panel_action(&self, _id: &str, _action: PanelAction) -> Result<PanelDescriptor, String> {
        Err("Panel management is unavailable".into())
    }
    /// Navigates a panel to an already validated http(s) URL.
    fn panel_navigate(&self, _id: &str, _url: &str) -> Result<PanelDescriptor, String> {
        Err("Panel management is unavailable".into())
    }
    fn supports_panel_layout(&self) -> bool {
        false
    }
    fn get_layout(&self) -> Result<PanelLayout, String> {
        Err("Panel layout is unavailable".into())
    }
    fn set_layout(&self, _layout: PanelLayout) -> Result<PanelLayout, String> {
        Err("Panel layout is unavailable".into())
    }
    fn set_fullscreen(&self, _enabled: bool) -> Result<bool, String> {
        Err("Fullscreen is unavailable".into())
    }

    /// True when the backend has a window of its own to control.
    fn supports_window_control(&self) -> bool {
        false
    }
    fn window_state(&self) -> Result<WindowState, String> {
        Err("Window control is unavailable".into())
    }
    /// Performs the action and returns the window as it is afterwards.
    fn window_action(&self, _action: WindowAction) -> Result<WindowState, String> {
        Err("Window control is unavailable".into())
    }
    fn set_always_on_top(&self, _enabled: bool) -> Result<WindowState, String> {
        Err("Window control is unavailable".into())
    }
    fn set_window_size(&self, _size: WindowSize) -> Result<WindowState, String> {
        Err("Window control is unavailable".into())
    }
    fn set_window_position(&self, _position: WindowPosition) -> Result<WindowState, String> {
        Err("Window control is unavailable".into())
    }
    /// Writes the OS shortcut for a saved app and returns the file's path. A
    /// backend without OS shortcuts answers `desktop_shortcut_unsupported`.
    fn create_desktop_shortcut(&self, _shortcut_id: Uuid) -> Result<String, String> {
        Err("desktop_shortcut_unsupported".into())
    }

    /// True when this backend can list and start the OS apps installed here.
    fn supports_installed_apps(&self) -> bool {
        dockpanda_core::apps::is_supported()
    }
    /// The launchable apps. The default scans this machine (cached briefly).
    fn list_installed_apps(&self) -> Result<Vec<InstalledApp>, String> {
        Ok(system_catalog().list())
    }
    /// Starts an app by catalog id. Only ids from the scanned catalog work.
    fn launch_installed_app(&self, id: &str) -> Result<InstalledApp, AppsError> {
        system_catalog().launch(id)
    }

    /// `None` when this backend can embed desktop app windows, otherwise why
    /// not (shown to clients as the capability reason).
    fn native_unavailable_reason(&self) -> Option<&'static str> {
        Some("This backend capability is not implemented yet")
    }
    /// Running apps with embeddable windows.
    fn list_native_apps(&self) -> Result<Vec<NativeApp>, String> {
        Err("Native app panels are unavailable".into())
    }
    /// The windows of one app; `app_not_found` when it is not running.
    fn list_native_windows(&self, _app_id: &str) -> Result<Vec<NativeWindow>, String> {
        Err("Native app panels are unavailable".into())
    }
    /// Embeds a listed window as a panel. Errors `native_window_not_found` and
    /// `native_window_already_embedded` get their own HTTP answers.
    fn open_native_panel(
        &self,
        _window_id: &str,
        _placement: &PanelPlacement,
    ) -> Result<PanelDescriptor, String> {
        Err("Native app panels are unavailable".into())
    }
    /// Opens a saved native shortcut: shows its panel, or finds (and starts the
    /// app if needed) and embeds its window.
    fn open_native_shortcut(
        &self,
        _shortcut_id: Uuid,
        _target: &NativeTarget,
    ) -> Result<PanelDescriptor, String> {
        Err("Native app panels are unavailable".into())
    }
}

fn system_catalog() -> &'static dockpanda_core::apps::AppCatalog {
    static CATALOG: OnceLock<dockpanda_core::apps::AppCatalog> = OnceLock::new();
    CATALOG.get_or_init(Default::default)
}

#[derive(Clone)]
struct ApiState {
    token: Arc<RwLock<String>>,
    store: Arc<Mutex<Store>>,
    opener: Arc<dyn WindowOpener>,
    events: Arc<events::EventBus>,
    connect: Arc<connect::Connect>,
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

#[derive(Clone)]
pub struct ApiServer {
    token: Arc<RwLock<String>>,
    events: Arc<events::EventBus>,
    connect: Arc<connect::Connect>,
    asks: Arc<bridge::Asks>,
    /// The router the in-process bridge runs operations through (no socket).
    inproc: Arc<OnceLock<Router>>,
    /// The state store the router serves from, shared so the host can answer
    /// pairing requests and manage grants through the same lock.
    store: Arc<OnceLock<Arc<Mutex<Store>>>>,
}

impl std::fmt::Debug for ApiServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiServer").finish_non_exhaustive()
    }
}

impl ApiServer {
    pub fn new(token: String) -> Self {
        Self {
            token: Arc::new(RwLock::new(token)),
            events: Arc::new(events::EventBus::new()),
            connect: Arc::new(connect::Connect::default()),
            asks: Arc::new(bridge::Asks::default()),
            inproc: Arc::new(OnceLock::new()),
            store: Arc::new(OnceLock::new()),
        }
    }

    /// True while at least one client is listening on `GET /v1/events`. The
    /// host uses it to decide whether a new window becomes an event or a panel.
    pub fn has_event_subscribers(&self) -> bool {
        self.events.has_subscribers()
    }

    /// The launcher window changed on its own (the user resized, minimized or
    /// focused it). Repeated identical states are dropped.
    pub fn emit_window_state(&self, window: &WindowState) {
        self.events.window_state_if_changed(window);
    }

    /// A panel committed a navigation (`panel.navigated`).
    pub fn emit_panel_navigated(&self, panel_id: &str, profile_id: Uuid, url: &str) {
        self.events.navigated(panel_id, profile_id, url);
    }

    /// A panel's document title changed (`panel.title`).
    pub fn emit_panel_title(&self, panel_id: &str, profile_id: Uuid, title: &str) {
        self.events.title(panel_id, profile_id, title);
    }

    /// A panel asked for a new window (`panel.newWindow`).
    pub fn emit_panel_new_window(&self, panel_id: &str, profile_id: Uuid, url: &str) {
        self.events.new_window(panel_id, profile_id, url);
    }

    /// A page showed a `Notification` (`panel.notification`).
    pub fn emit_panel_notification(
        &self,
        panel_id: &str,
        profile_id: Uuid,
        title: &str,
        body: &str,
    ) {
        self.events.notification(panel_id, profile_id, title, body);
    }

    /// The launcher window changed fullscreen state (`window.fullscreen`).
    pub fn emit_window_fullscreen(&self, enabled: bool) {
        self.events.fullscreen(enabled);
    }

    /// The feature set changed (`capabilities.changed`).
    pub fn emit_capabilities_changed(&self, reason: &str) {
        self.events.capabilities_changed(reason);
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
        let store = Arc::new(Mutex::new(store));
        let _ = self.store.set(store.clone());
        let state = ApiState {
            token: self.token.clone(),
            store,
            opener,
            events: self.events.clone(),
            connect: self.connect.clone(),
        };
        let router = Router::new()
            .route("/health", get(|| async { StatusCode::NO_CONTENT }))
            .route("/v1/capabilities", get(get_capabilities))
            .route("/v1/windows", post(open_window))
            .route("/v1/events", get(subscribe_events))
            .route(
                "/v1/panels",
                get(panels::list_panels).post(panels::open_panel),
            )
            .route(
                "/v1/panels/layout",
                get(panels::get_layout).patch(panels::set_layout),
            )
            .route("/v1/panels/{id}/actions", post(panels::panel_action))
            .route(
                "/v1/window/fullscreen",
                axum::routing::put(panels::set_fullscreen),
            )
            .route("/v1/window", get(window::get_window))
            .route("/v1/window/actions", post(window::window_action))
            .route(
                "/v1/window/always-on-top",
                axum::routing::put(window::set_always_on_top),
            )
            .route("/v1/window/size", axum::routing::put(window::set_size))
            .route(
                "/v1/window/position",
                axum::routing::put(window::set_position),
            )
            .route(
                "/v1/settings",
                get(window::get_settings).put(window::put_settings),
            )
            .route(
                "/v1/theme",
                get(theme::get_theme)
                    .put(theme::put_theme)
                    .delete(theme::delete_theme),
            )
            .route(
                "/v1/shortcuts/{id}/desktop-shortcut",
                post(window::create_desktop_shortcut),
            )
            .route("/v1/installed-apps", get(installed::list))
            .route("/v1/installed-apps/{id}/launch", post(installed::launch))
            .route("/v1/apps/inspect", post(inspect_site))
            .route("/v1/apps", get(panels::list_apps))
            .route("/v1/apps/{id}/windows", get(panels::list_app_windows))
            .route(
                "/v1/panels/{id}/notification-permission",
                get(panels::unsupported_operation).post(panels::unsupported_operation),
            )
            .route(
                "/v1/panels/{id}/notification-policy",
                axum::routing::put(panels::unsupported_operation),
            )
            .route(
                "/v1/panels/{id}/audio",
                axum::routing::put(panels::unsupported_operation),
            )
            .route(
                "/v1/audio/cues/{id}/play",
                post(panels::unsupported_operation),
            )
            .route("/v1/profiles", get(list_profiles).post(create_profile))
            .route("/v1/shortcuts", get(list_shortcuts).post(create_shortcut))
            .route(
                "/v1/shortcuts/{id}",
                axum::routing::patch(update_shortcut).delete(delete_shortcut),
            )
            .route("/v1/shortcuts/{id}/open", post(open_shortcut))
            .route("/v1/shortcuts/{id}/profiles", post(add_app_profile))
            .route(
                "/v1/shortcuts/{id}/profiles/{profile_id}",
                axum::routing::delete(remove_app_profile),
            )
            .route(
                "/v1/shortcuts/{id}/manifest",
                get(manifest::get_manifest)
                    .put(manifest::put_manifest)
                    .patch(manifest::patch_manifest),
            )
            .route("/v1/manifest/schema", get(manifest::get_schema))
            .route("/v1/manifests/validate", post(manifest::validate))
            .route("/v1/templates", get(manifest::list_templates))
            .route("/v1/shortcuts/from-template", post(manifest::from_template))
            .route("/v1/connect", post(connect::request_connect))
            .route("/v1/connect/{id}", get(connect::poll_connect))
            .route(
                "/v1/grants",
                get(connect::list_grants).delete(connect::revoke_grant),
            )
            .layer(middleware::from_fn_with_state(state.clone(), cors))
            .with_state(state);
        let _ = self.inproc.set(router.clone());
        router
    }
}

/// Browser pages may call the API only from an origin the user allowed (it
/// has a grant). The pairing endpoints are the exception: any page may ask,
/// and the user decides. Requests without an Origin header (native clients,
/// the SDK under Node) are unaffected; every other operation still needs a
/// bearer token.
async fn cors(State(state): State<ApiState>, request: Request, next: Next) -> Response {
    let Some(origin) = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
    else {
        return next.run(request).await;
    };
    let may_ask = request.uri().path().starts_with("/v1/connect");
    let allowed = may_ask || lock_and_load(&state.store).is_ok_and(|s| s.origin_allowed(&origin));
    if !allowed {
        return error(
            StatusCode::FORBIDDEN,
            "origin_not_allowed",
            "This site is not connected to DockPanda. Ask to connect (POST /v1/connect) and allow it in DockPanda first",
        );
    }
    let private_network = request
        .headers()
        .contains_key("access-control-request-private-network");
    let mut response = if request.method() == Method::OPTIONS {
        StatusCode::NO_CONTENT.into_response()
    } else {
        next.run(request).await
    };
    let h = response.headers_mut();
    if let Ok(value) = HeaderValue::from_str(&origin) {
        h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, value);
    }
    h.append(header::VARY, HeaderValue::from_static("Origin"));
    h.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, PUT, PATCH, DELETE, OPTIONS"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("authorization, content-type, last-event-id"),
    );
    h.insert(
        header::ACCESS_CONTROL_MAX_AGE,
        HeaderValue::from_static("600"),
    );
    if private_network {
        h.insert(
            "access-control-allow-private-network",
            HeaderValue::from_static("true"),
        );
    }
    response
}

/// Who is calling: the master token, or a grant token that belongs to the
/// request's `Origin`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Caller {
    Master,
    Grant,
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
}

fn request_origin(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::ORIGIN).and_then(|v| v.to_str().ok())
}

/// Checks a bearer token. A grant token is refused from any origin but its
/// own; `touch` records the use (at most one write a minute per grant).
fn check_bearer(
    state: &ApiState,
    bearer: &str,
    origin: Option<&str>,
    touch: bool,
) -> Option<Caller> {
    if let Ok(expected) = state.token.read() {
        if !expected.is_empty() && bearer == expected.as_str() {
            return Some(Caller::Master);
        }
    }
    let store = state.store.lock().ok()?;
    let mut data = store.load().ok()?;
    let grant_origin = data.grant_for_token(bearer, origin)?.origin.clone();
    if touch && data.touch_grant(&grant_origin, unix_now()) {
        let _ = store.save(&data);
    }
    Some(Caller::Grant)
}

fn caller(headers: &HeaderMap, state: &ApiState) -> Option<Caller> {
    check_bearer(state, bearer(headers)?, request_origin(headers), true)
}

fn authorized(headers: &HeaderMap, state: &ApiState) -> bool {
    caller(headers, state).is_some()
}

/// Refuses a caller whose grant lacks `scope`. Call after [`authorized`].
///
/// A grant token is checked against its own grant. The master token is
/// accepted from a local script (no `Origin`), but a browser page that holds it
/// (the dashboard bridge hands it to a connected origin) is held to the scopes
/// of that origin's grant, so a dashboard cannot skip the user's answer.
fn scope_rejection(headers: &HeaderMap, state: &ApiState, scope: &str) -> Option<Response> {
    let token = bearer(headers)?;
    let origin = request_origin(headers);
    let is_master = state
        .token
        .read()
        .is_ok_and(|master| !master.is_empty() && token == master.as_str());
    let allowed = if is_master && origin.is_none() {
        true
    } else {
        state
            .store
            .lock()
            .ok()
            .and_then(|store| store.load().ok())
            .is_some_and(|data| {
                let grant = if is_master {
                    origin.and_then(|o| data.grant_for_origin(o))
                } else {
                    data.grant_for_token(token, origin)
                };
                grant.is_some_and(|grant| grant.has_scope(scope))
            })
    };
    (!allowed).then(|| {
        error(
            StatusCode::FORBIDDEN,
            "scope_required",
            format!("This app was not allowed the {scope} permission. Connect again (POST /v1/connect) asking for it in scopes, and the user will be asked"),
        )
    })
}

/// Managing grants takes the master token, and never from a browser page:
/// a page that was handed the bridge token still cannot revoke other apps.
fn authorized_master(headers: &HeaderMap, state: &ApiState) -> bool {
    request_origin(headers).is_none() && caller(headers, state) == Some(Caller::Master)
}

#[derive(Serialize)]
struct Capability {
    available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
}
#[derive(Serialize)]
struct Capabilities {
    #[serde(rename = "apiVersion")]
    api_version: u32,
    features: std::collections::BTreeMap<&'static str, Capability>,
}

async fn get_capabilities(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    if !authorized(&headers, &state) {
        return error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "A valid local bearer token is required",
        );
    }
    let mut features = std::collections::BTreeMap::new();
    for name in [
        "profiles",
        "windows",
        "shortcuts",
        "events",
        "appInspect",
        "theme",
        "manifest",
    ] {
        features.insert(
            name,
            Capability {
                available: true,
                reason: None,
            },
        );
    }
    for name in ["notifications", "audio", "recipes", "extensions"] {
        features.insert(
            name,
            Capability {
                available: false,
                reason: Some("This backend capability is not implemented yet"),
            },
        );
    }
    let installed = state.opener.supports_installed_apps();
    features.insert(
        "installedApps",
        Capability {
            available: installed,
            reason: (!installed)
                .then_some("Launching installed apps is unavailable on this system"),
        },
    );
    let native = state.opener.native_unavailable_reason();
    for name in ["apps", "nativeWindows"] {
        features.insert(
            name,
            Capability {
                available: native.is_none(),
                reason: native,
            },
        );
    }
    let available = state.opener.supports_panel_management();
    for name in ["panels", "fullscreen"] {
        features.insert(
            name,
            Capability {
                available,
                reason: (!available).then_some("Panel management is unavailable on this backend"),
            },
        );
    }
    let window_available = state.opener.supports_window_control();
    for name in ["window", "settings"] {
        features.insert(
            name,
            Capability {
                available: window_available,
                reason: (!window_available).then_some("This backend has no desktop window"),
            },
        );
    }
    let layout_available = state.opener.supports_panel_layout();
    features.insert(
        "panelLayout",
        Capability {
            available: layout_available,
            reason: (!layout_available).then_some("Panel layout is unavailable on this backend"),
        },
    );
    (
        StatusCode::OK,
        Json(Capabilities {
            api_version: 1,
            features,
        }),
    )
        .into_response()
}

async fn subscribe_events(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    let Some(bearer) = bearer(&headers).map(str::to_owned) else {
        return unauthorized_response();
    };
    let origin = request_origin(&headers).map(str::to_owned);
    if check_bearer(&state, &bearer, origin.as_deref(), true).is_none() {
        return unauthorized_response();
    }
    let last_id = headers
        .get("last-event-id")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| Uuid::parse_str(value).ok());
    // The stream ends as soon as its token is replaced or its grant revoked.
    let still_valid = {
        let state = state.clone();
        move || check_bearer(&state, &bearer, origin.as_deref(), false).is_some()
    };
    axum::response::Sse::new(state.events.subscribe(last_id, still_valid))
        .keep_alive(axum::response::sse::KeepAlive::default())
        .into_response()
}

fn unauthorized_response() -> Response {
    error(
        StatusCode::UNAUTHORIZED,
        "unauthorized",
        "A valid local bearer token is required",
    )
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
    if !authorized(&headers, &state) {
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
        Ok(window_id) => {
            state.events.opened(&window_id, profile.id);
            (
                StatusCode::CREATED,
                Json(OpenedWindow {
                    window_id,
                    profile: profile.name,
                }),
            )
                .into_response()
        }
        Err(message) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "window_open_failed",
            message,
        ),
    }
}

async fn list_profiles(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    if !authorized(&headers, &state) {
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
    if !authorized(&headers, &state) {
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

async fn list_shortcuts(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    if !authorized(&headers, &state) {
        return error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "A valid local bearer token is required",
        );
    }
    match lock_and_load(&state.store) {
        Ok(data) => (
            StatusCode::OK,
            Json(data.shortcuts.into_values().collect::<Vec<_>>()),
        )
            .into_response(),
        Err(e) => store_error(e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateShortcut {
    name: String,
    #[serde(default)]
    url: String,
    /// `web` (default) or `native`.
    #[serde(default)]
    kind: dockpanda_core::ShortcutKind,
    /// The program and window a `native` shortcut reopens.
    native: Option<NativeTarget>,
    profile: Option<String>,
    #[serde(default)]
    fullscreen: bool,
    icon_id: Option<String>,
    #[serde(default)]
    dashboard: bool,
    icon: Option<String>,
    theme_color: Option<String>,
    #[serde(default)]
    standalone: bool,
    #[serde(default)]
    show_address_bar: bool,
    /// Creates a profile of its own (`app-<name>`) and uses it.
    #[serde(default)]
    isolated: bool,
}

/// Validates the optional app fields of a shortcut request; the theme color
/// comes back normalized.
fn check_app_fields(
    icon: Option<&str>,
    theme_color: Option<&str>,
) -> Result<Option<String>, Response> {
    if let Some(icon) = icon {
        if let Err(e) = validate_icon(icon) {
            return Err(error(
                StatusCode::BAD_REQUEST,
                "invalid_shortcut",
                e.to_string(),
            ));
        }
    }
    theme_color
        .map(|color| {
            validate_theme_color(color)
                .map_err(|e| error(StatusCode::BAD_REQUEST, "invalid_shortcut", e.to_string()))
        })
        .transpose()
}

/// Lets `{"icon": null}` clear a field while an absent key leaves it alone.
fn double_option<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

async fn create_shortcut(
    State(state): State<ApiState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !authorized(&headers, &state) {
        return error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "A valid local bearer token is required",
        );
    }
    if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&body) {
        if value.get("manifest").is_some() {
            return manifest::create_from_body(&state, &value);
        }
    }
    let input: CreateShortcut = match serde_json::from_slice(&body) {
        Ok(input) => input,
        Err(_) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "Request body must include a name and URL",
            )
        }
    };
    if input.icon_id.as_ref().is_some_and(|icon| {
        icon.trim().is_empty() || icon.len() > 256 || icon.chars().any(char::is_control)
    }) {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_shortcut",
            "iconId is invalid",
        );
    }
    let theme_color = match check_app_fields(input.icon.as_deref(), input.theme_color.as_deref()) {
        Ok(color) => color,
        Err(response) => return response,
    };
    if input.isolated && input.profile.is_some() {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "isolated and profile cannot be used together",
        );
    }
    let store = match state.store.lock() {
        Ok(store) => store,
        Err(_) => {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "state_error",
                "State lock poisoned",
            )
        }
    };
    let mut data = match store.load() {
        Ok(data) => data,
        Err(e) => return store_error(e),
    };
    if input.kind == dockpanda_core::ShortcutKind::Native {
        return create_native_shortcut(&state, &store, data, input);
    }
    if input.native.is_some() {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_shortcut",
            "native is only valid for kind native",
        );
    }
    let mut profile = input.profile.clone();
    if input.isolated {
        match data.create_app_profile(&input.name) {
            Ok(created) => profile = Some(created.name.clone()),
            Err(e) => return error(StatusCode::BAD_REQUEST, "invalid_shortcut", e.to_string()),
        }
    }
    let shortcut = match data.create_shortcut(&input.name, &input.url, profile.as_deref()) {
        Ok(shortcut) => shortcut.id,
        Err(DomainError::ProfileNotFound) => {
            return error(
                StatusCode::NOT_FOUND,
                "profile_not_found",
                "The requested profile does not exist",
            )
        }
        Err(DomainError::InvalidUrl) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_url",
                "URL must use HTTP or HTTPS",
            )
        }
        Err(e) => return error(StatusCode::BAD_REQUEST, "invalid_shortcut", e.to_string()),
    };
    let record = data.shortcuts.get_mut(&shortcut).expect("created shortcut");
    record.fullscreen = input.fullscreen;
    record.icon_id = input.icon_id;
    record.dashboard = input.dashboard;
    record.icon = input.icon;
    record.theme_color = theme_color;
    record.standalone = input.standalone;
    record.show_address_bar = input.show_address_bar;
    if let Err(e) = store.save(&data) {
        return store_error(e);
    }
    (
        StatusCode::CREATED,
        Json(data.shortcuts.get(&shortcut).expect("created shortcut")),
    )
        .into_response()
}

/// Saves a desktop app as a shortcut that reopens its window after a restart.
fn create_native_shortcut(
    state: &ApiState,
    store: &Store,
    mut data: PersistedState,
    input: CreateShortcut,
) -> Response {
    if let Some(reason) = state.opener.native_unavailable_reason() {
        return unsupported_native(reason);
    }
    let Some(target) = input.native else {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_shortcut",
            "A native shortcut needs native.exePath",
        );
    };
    if !input.url.is_empty() || input.profile.is_some() || input.isolated || input.dashboard {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_shortcut",
            "A native shortcut has no url, profile or dashboard option",
        );
    }
    let id = match data.create_native_shortcut(&input.name, target) {
        Ok(shortcut) => shortcut.id,
        Err(e) => return error(StatusCode::BAD_REQUEST, "invalid_shortcut", e.to_string()),
    };
    let record = data.shortcuts.get_mut(&id).expect("created shortcut");
    record.fullscreen = input.fullscreen;
    record.icon_id = input.icon_id;
    record.icon = input.icon;
    record.standalone = input.standalone;
    if let Err(e) = store.save(&data) {
        return store_error(e);
    }
    (
        StatusCode::CREATED,
        Json(data.shortcuts.get(&id).expect("created shortcut")),
    )
        .into_response()
}

fn unsupported_native(message: &'static str) -> Response {
    error(
        StatusCode::UNPROCESSABLE_ENTITY,
        "unsupported_capability",
        message,
    )
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct UpdateShortcut {
    name: Option<String>,
    url: Option<String>,
    profile: Option<String>,
    fullscreen: Option<bool>,
    icon_id: Option<Option<String>>,
    dashboard: Option<bool>,
    #[serde(default, deserialize_with = "double_option")]
    icon: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    theme_color: Option<Option<String>>,
    standalone: Option<bool>,
    show_address_bar: Option<bool>,
    /// `true` moves the shortcut to a new profile of its own.
    isolated: Option<bool>,
}

async fn update_shortcut(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Response {
    if !authorized(&headers, &state) {
        return error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "A valid local bearer token is required",
        );
    }
    let changes: UpdateShortcut = match serde_json::from_slice(&body) {
        Ok(changes) => changes,
        Err(_) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "Request body must be a JSON shortcut update",
            )
        }
    };
    let theme_color = match check_app_fields(
        changes.icon.as_ref().and_then(|i| i.as_deref()),
        changes.theme_color.as_ref().and_then(|c| c.as_deref()),
    ) {
        Ok(color) => color,
        Err(response) => return response,
    };
    let isolated = changes.isolated == Some(true);
    if isolated && changes.profile.is_some() {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "isolated and profile cannot be used together",
        );
    }
    let store = match state.store.lock() {
        Ok(store) => store,
        Err(_) => {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "state_error",
                "State lock poisoned",
            )
        }
    };
    let mut data = match store.load() {
        Ok(data) => data,
        Err(e) => return store_error(e),
    };
    let mut profile_id = match changes.profile.as_deref() {
        Some(name) => match data.profile_by_name(name) {
            Some(profile) => Some(profile.id),
            None => {
                return error(
                    StatusCode::NOT_FOUND,
                    "profile_not_found",
                    "The requested profile does not exist",
                )
            }
        },
        None => None,
    };
    if isolated {
        let Some(name) = data.shortcuts.get(&id).map(|s| s.name.clone()) else {
            return error(
                StatusCode::NOT_FOUND,
                "shortcut_not_found",
                "The shortcut does not exist",
            );
        };
        match data.create_app_profile(&name) {
            Ok(created) => profile_id = Some(created.id),
            Err(e) => return error(StatusCode::BAD_REQUEST, "invalid_shortcut", e.to_string()),
        }
    }
    let Some(shortcut) = data.shortcuts.get_mut(&id) else {
        return error(
            StatusCode::NOT_FOUND,
            "shortcut_not_found",
            "The shortcut does not exist",
        );
    };
    if let Some(name) = changes.name {
        let name = name.trim();
        if name.is_empty() || name.len() > 128 || name.chars().any(char::is_control) {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_shortcut",
                "Shortcut name is invalid",
            );
        }
        shortcut.name = name.to_owned();
    }
    if changes.url.is_some() && shortcut.kind == dockpanda_core::ShortcutKind::Native {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_shortcut",
            "A native shortcut has no url",
        );
    }
    if let Some(url) = changes.url {
        shortcut.url = match validate_web_url(&url) {
            Ok(url) => url.to_string(),
            Err(_) => {
                return error(
                    StatusCode::BAD_REQUEST,
                    "invalid_url",
                    "URL must use HTTP or HTTPS",
                )
            }
        };
    }
    if let Some(profile_id) = profile_id {
        shortcut.profile_id = profile_id;
    }
    if let Some(value) = changes.fullscreen {
        shortcut.fullscreen = value;
    }
    if let Some(value) = changes.dashboard {
        shortcut.dashboard = value;
    }
    if let Some(value) = changes.standalone {
        shortcut.standalone = value;
    }
    if let Some(value) = changes.show_address_bar {
        shortcut.show_address_bar = value;
    }
    if let Some(icon) = changes.icon {
        shortcut.icon = icon;
    }
    if changes.theme_color.is_some() {
        shortcut.theme_color = theme_color;
    }
    match changes.icon_id {
        Some(Some(icon)) => {
            if icon.trim().is_empty() || icon.len() > 256 || icon.chars().any(char::is_control) {
                return error(
                    StatusCode::BAD_REQUEST,
                    "invalid_shortcut",
                    "iconId is invalid",
                );
            }
            shortcut.icon_id = Some(icon);
        }
        Some(None) => shortcut.icon_id = None,
        None => {}
    }
    if let Err(e) = store.save(&data) {
        return store_error(e);
    }
    (
        StatusCode::OK,
        Json(data.shortcuts.get(&id).expect("shortcut exists")),
    )
        .into_response()
}

#[derive(Deserialize)]
struct InspectRequest {
    url: String,
}

/// `POST /v1/apps/inspect`: reads a site's manifest, title and icon so a client
/// can offer to install it as an app. The fetch is blocking, so it runs on the
/// blocking pool.
async fn inspect_site(State(state): State<ApiState>, headers: HeaderMap, body: Bytes) -> Response {
    if !authorized(&headers, &state) {
        return error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "A valid local bearer token is required",
        );
    }
    let Ok(input) = serde_json::from_slice::<InspectRequest>(&body) else {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Request body must include a url",
        );
    };
    match tokio::task::spawn_blocking(move || inspect_app(&input.url)).await {
        Ok(Ok(found)) => (StatusCode::OK, Json(found)).into_response(),
        Ok(Err(InspectError::InvalidUrl)) => error(
            StatusCode::BAD_REQUEST,
            "invalid_url",
            "URL must use HTTP or HTTPS",
        ),
        Ok(Err(InspectError::Fetch(message))) => {
            error(StatusCode::BAD_GATEWAY, "fetch_failed", message)
        }
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "inspect_failed",
            "The inspection task stopped unexpectedly",
        ),
    }
}

async fn delete_shortcut(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    if !authorized(&headers, &state) {
        return error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "A valid local bearer token is required",
        );
    }
    let store = match state.store.lock() {
        Ok(store) => store,
        Err(_) => {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "state_error",
                "State lock poisoned",
            )
        }
    };
    let mut data = match store.load() {
        Ok(data) => data,
        Err(e) => return store_error(e),
    };
    if data.shortcuts.remove(&id).is_none() {
        return error(
            StatusCode::NOT_FOUND,
            "shortcut_not_found",
            "The shortcut does not exist",
        );
    }
    match store.save(&data) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => store_error(e),
    }
}

async fn open_shortcut(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Response {
    if !authorized(&headers, &state) {
        return error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "A valid local bearer token is required",
        );
    }
    let overrides: OpenOptions = if body.is_empty() {
        OpenOptions::default()
    } else {
        match serde_json::from_slice(&body) {
            Ok(options) => options,
            Err(_) => {
                return error(
                    StatusCode::BAD_REQUEST,
                    "invalid_request",
                    "Options must be valid JSON",
                )
            }
        }
    };
    let data = match lock_and_load(&state.store) {
        Ok(data) => data,
        Err(e) => return store_error(e),
    };
    let Some(shortcut) = data.shortcuts.get(&id) else {
        return error(
            StatusCode::NOT_FOUND,
            "shortcut_not_found",
            "The shortcut does not exist",
        );
    };
    // The app's default profile, or the one the caller picked from the app's own list.
    // Opening never changes the default and never touches a window open in another profile.
    let profile =
        match data.profile_for_open(id, overrides.profile.as_deref()) {
            Ok(profile) => profile,
            Err(DomainError::ProfileNotInApp) => return error(
                StatusCode::BAD_REQUEST,
                "profile_not_in_app",
                "The app does not hold that profile. Add it with POST /v1/shortcuts/{id}/profiles",
            ),
            Err(DomainError::ProfileNotFound) if overrides.profile.is_some() => {
                return error(
                    StatusCode::NOT_FOUND,
                    "profile_not_found",
                    "The requested profile does not exist",
                )
            }
            Err(_) => {
                return error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "state_error",
                    "Shortcut references a missing profile",
                )
            }
        };
    if shortcut.kind == dockpanda_core::ShortcutKind::Native {
        let Some(target) = shortcut.native.as_ref() else {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "state_error",
                "Native shortcut has no target",
            );
        };
        if let Some(reason) = state.opener.native_unavailable_reason() {
            return unsupported_native(reason);
        }
        return match state.opener.open_native_shortcut(id, target) {
            Ok(panel) => {
                state.events.opened(&panel.panel_id, panel.profile_id);
                (
                    StatusCode::OK,
                    Json(OpenedWindow {
                        window_id: panel.panel_id,
                        profile: profile.name.clone(),
                    }),
                )
                    .into_response()
            }
            Err(message) => panels::native_error(&message, "window_open_failed"),
        };
    }
    let url = overrides.url.as_deref().unwrap_or(&shortcut.url);
    let url = match validate_web_url(url) {
        Ok(url) => url,
        Err(_) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_url",
                "URL must use HTTP or HTTPS",
            )
        }
    };
    match state.opener.open_shortcut(
        id,
        url.as_str(),
        profile.id,
        &profile.name,
        shortcut.dashboard,
    ) {
        Ok(window_id) => {
            state.events.opened(&window_id, profile.id);
            (
                StatusCode::OK,
                Json(OpenedWindow {
                    window_id,
                    profile: profile.name.clone(),
                }),
            )
                .into_response()
        }
        Err(message) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "window_open_failed",
            message,
        ),
    }
}

#[derive(Deserialize, Default)]
struct OpenOptions {
    url: Option<String>,
    /// Name of one of the app's profiles; the default profile when left out.
    profile: Option<String>,
}

#[derive(Deserialize)]
struct AddAppProfile {
    /// Creates a new profile with this name for the app.
    name: Option<String>,
    /// Attaches a profile that already exists, by name.
    profile: Option<String>,
}

/// `POST /v1/shortcuts/{id}/profiles`: gives an app another profile (a new one by `name`, or an
/// existing one by `profile`). Answers the updated shortcut.
async fn add_app_profile(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Response {
    if !authorized(&headers, &state) {
        return unauthorized_response();
    }
    let Ok(input) = serde_json::from_slice::<AddAppProfile>(&body) else {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Body must be {\"name\": \"work\"} or {\"profile\": \"existing\"}",
        );
    };
    if input.name.is_some() == input.profile.is_some() {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Give either name (a new profile) or profile (an existing one), not both",
        );
    }
    let store = match state.store.lock() {
        Ok(store) => store,
        Err(_) => {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "state_error",
                "State lock poisoned",
            )
        }
    };
    let mut data = match store.load() {
        Ok(data) => data,
        Err(e) => return store_error(e),
    };
    let result = data
        .add_shortcut_profile(id, input.name.as_deref(), input.profile.as_deref())
        .cloned();
    match result {
        Ok(shortcut) => match store.save(&data) {
            Ok(()) => (StatusCode::CREATED, Json(shortcut)).into_response(),
            Err(e) => store_error(e),
        },
        Err(e) => app_profile_error(e),
    }
}

/// `DELETE /v1/shortcuts/{id}/profiles/{profileId}`: takes a profile off an app (its data stays).
async fn remove_app_profile(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Path((id, profile_id)): Path<(Uuid, Uuid)>,
) -> Response {
    if !authorized(&headers, &state) {
        return unauthorized_response();
    }
    let store = match state.store.lock() {
        Ok(store) => store,
        Err(_) => {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "state_error",
                "State lock poisoned",
            )
        }
    };
    let mut data = match store.load() {
        Ok(data) => data,
        Err(e) => return store_error(e),
    };
    let result = data.remove_shortcut_profile(id, profile_id).cloned();
    match result {
        Ok(shortcut) => match store.save(&data) {
            Ok(()) => Json(shortcut).into_response(),
            Err(e) => store_error(e),
        },
        Err(e) => app_profile_error(e),
    }
}

fn app_profile_error(e: DomainError) -> Response {
    match e {
        DomainError::ShortcutNotFound => error(
            StatusCode::NOT_FOUND,
            "shortcut_not_found",
            "The shortcut does not exist",
        ),
        DomainError::ProfileNotFound => error(
            StatusCode::NOT_FOUND,
            "profile_not_found",
            "The requested profile does not exist",
        ),
        DomainError::ProfileNotInApp => error(
            StatusCode::NOT_FOUND,
            "profile_not_in_app",
            "The app does not hold that profile",
        ),
        DomainError::LastAppProfile => error(
            StatusCode::CONFLICT,
            "last_app_profile",
            "An app keeps at least one profile",
        ),
        other => error(
            StatusCode::BAD_REQUEST,
            "invalid_profile",
            other.to_string(),
        ),
    }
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
        fn supports_panel_management(&self) -> bool {
            true
        }

        fn supports_installed_apps(&self) -> bool {
            true
        }
        fn list_installed_apps(&self) -> Result<Vec<InstalledApp>, String> {
            Ok(vec![InstalledApp {
                id: "app_0123456789abcdef".into(),
                name: "Notes".into(),
                icon: None,
                kind: AppKind::Bundle,
            }])
        }
        fn launch_installed_app(&self, id: &str) -> Result<InstalledApp, AppsError> {
            if !dockpanda_core::apps::is_valid_app_id(id) {
                return Err(AppsError::InvalidId);
            }
            self.list_installed_apps()
                .unwrap()
                .into_iter()
                .find(|app| app.id == id)
                .ok_or(AppsError::NotFound)
        }

        fn open(
            &self,
            _url: &str,
            _profile_id: Uuid,
            _profile_name: &str,
        ) -> Result<String, String> {
            Ok("win-test".into())
        }

        fn open_placed(
            &self,
            _url: &str,
            _profile_id: Uuid,
            _profile_name: &str,
            placement: &PanelPlacement,
        ) -> Result<String, String> {
            Ok(if placement.is_empty() {
                "win-test"
            } else {
                "win-placed"
            }
            .into())
        }

        fn panel_action(&self, id: &str, _action: PanelAction) -> Result<PanelDescriptor, String> {
            Ok(descriptor(id, "https://example.com/"))
        }

        fn panel_navigate(&self, id: &str, url: &str) -> Result<PanelDescriptor, String> {
            Ok(descriptor(id, url))
        }

        fn set_fullscreen(&self, enabled: bool) -> Result<bool, String> {
            Ok(enabled)
        }

        fn supports_panel_layout(&self) -> bool {
            true
        }

        fn set_layout(&self, layout: PanelLayout) -> Result<PanelLayout, String> {
            if layout.revision != 1 {
                return Err("layout_revision_conflict".into());
            }
            Ok(layout)
        }
    }

    fn descriptor(id: &str, url: &str) -> PanelDescriptor {
        PanelDescriptor {
            panel_id: id.into(),
            kind: PanelKind::Web,
            native_window: None,
            url: url.into(),
            profile_id: Uuid::nil(),
            profile: "default".into(),
            visible: true,
            title: String::new(),
        }
    }

    /// A backend that can open pages but cannot place them.
    struct PlainOpener;
    impl WindowOpener for PlainOpener {
        fn supports_panel_management(&self) -> bool {
            true
        }

        fn open(&self, _: &str, _: Uuid, _: &str) -> Result<String, String> {
            Ok("win-plain".into())
        }
    }

    fn seed_grant(dir: &std::path::Path, origin: &str, token: &str) {
        let store = Store::new(dir.join("state.json"));
        let mut state = store.load().unwrap();
        state
            .upsert_grant(origin, "Test app", dockpanda_core::hash_token(token), 1)
            .unwrap();
        store.save(&state).unwrap();
    }

    async fn send_method(method: &str, path: &str, auth: Option<&str>, body: &str) -> Response {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let router = ApiServer::new("secret".into()).router(store, Arc::new(TestOpener));
        let mut builder = Request::builder()
            .method(method)
            .uri(path)
            .header(CONTENT_TYPE, "application/json");
        if let Some(value) = auth {
            builder = builder.header(AUTHORIZATION, value);
        }
        let mut request = builder.body(Body::from(body.to_owned())).unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 12345))));
        let result = router.oneshot(request).await.unwrap();
        result
    }

    async fn send(path: &str, auth: Option<&str>, body: &'static str) -> Response {
        send_method("POST", path, auth, body).await
    }

    async fn send_owned(path: &str, auth: Option<&str>, body: String) -> Response {
        send(path, auth, Box::leak(body.into_boxed_str())).await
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

    async fn call(
        router: &Router,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> Response {
        let mut builder = Request::builder().method(method).uri(path);
        for (k, v) in headers {
            builder = builder.header(*k, *v);
        }
        let mut request = builder.body(Body::from(body.to_owned())).unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 12345))));
        router.clone().oneshot(request).await.unwrap()
    }

    #[tokio::test]
    async fn granted_origin_gets_cors_and_others_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let router = ApiServer::new("secret".into()).router(store, Arc::new(TestOpener));
        let auth = ("authorization", "Bearer secret");

        let refused = call(
            &router,
            "POST",
            "/v1/windows",
            &[
                auth,
                ("origin", "https://wick.example.com"),
                ("content-type", "application/json"),
            ],
            r#"{"url":"https://example.com"}"#,
        )
        .await;
        assert_eq!(
            post_code(refused).await,
            (StatusCode::FORBIDDEN, "origin_not_allowed".into())
        );

        seed_grant(dir.path(), "https://Wick.Example.com/", "grant-token");

        let preflight = call(
            &router,
            "OPTIONS",
            "/v1/windows",
            &[
                ("origin", "https://wick.example.com"),
                ("access-control-request-method", "POST"),
                ("access-control-request-private-network", "true"),
            ],
            "",
        )
        .await;
        assert_eq!(preflight.status(), StatusCode::NO_CONTENT);
        let h = preflight.headers();
        assert_eq!(h["access-control-allow-origin"], "https://wick.example.com");
        assert_eq!(h["access-control-allow-private-network"], "true");
        assert!(h["access-control-allow-headers"]
            .to_str()
            .unwrap()
            .contains("authorization"));

        let opened = call(
            &router,
            "POST",
            "/v1/windows",
            &[
                auth,
                ("origin", "https://wick.example.com"),
                ("content-type", "application/json"),
            ],
            r#"{"url":"https://example.com"}"#,
        )
        .await;
        assert_eq!(opened.status(), StatusCode::CREATED);
        assert_eq!(
            opened.headers()["access-control-allow-origin"],
            "https://wick.example.com"
        );

        let no_token = call(
            &router,
            "POST",
            "/v1/windows",
            &[("origin", "https://wick.example.com")],
            "{}",
        )
        .await;
        assert_eq!(no_token.status(), StatusCode::UNAUTHORIZED);
        assert!(no_token
            .headers()
            .contains_key("access-control-allow-origin"));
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

    #[tokio::test]
    async fn authenticated_stream_emits_successful_window_open() {
        use futures_util::StreamExt;
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let router = ApiServer::new("secret".into()).router(store, Arc::new(TestOpener));

        let subscribe = |token: &str| {
            Request::builder()
                .uri("/v1/events")
                .header(AUTHORIZATION, token)
                .body(Body::empty())
                .unwrap()
        };
        let denied = router
            .clone()
            .oneshot(subscribe("Bearer invalid"))
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
        let response = router
            .clone()
            .oneshot(subscribe("Bearer secret"))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);

        let mut open = Request::builder()
            .method("POST")
            .uri("/v1/windows")
            .header(AUTHORIZATION, "Bearer secret")
            .body(Body::from(r#"{"url":"https://example.com"}"#))
            .unwrap();
        open.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 12345))));
        assert_eq!(
            router.oneshot(open).await.unwrap().status(),
            StatusCode::CREATED
        );

        let mut stream = response.into_body().into_data_stream();
        let bytes = tokio::time::timeout(std::time::Duration::from_secs(2), stream.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let event = std::str::from_utf8(&bytes).unwrap();
        assert!(event.contains("event: panel.changed"));
        assert!(event.contains(r#""panelId":"win-test""#));
    }

    #[tokio::test]
    async fn web_panels_return_a_versioned_descriptor() {
        let response = send(
            "/v1/panels",
            Some("Bearer secret"),
            r#"{"target":{"type":"web","url":"https://example.com"}}"#,
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let bytes = to_bytes(response.into_body(), 16 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["panelId"], "win-test");
        assert_eq!(json["profile"], "default");
        assert_eq!(json["visible"], true);
    }

    #[tokio::test]
    async fn unsupported_native_targets_have_stable_error_codes() {
        let response = send(
            "/v1/panels",
            Some("Bearer secret"),
            r#"{"target":{"type":"native","appId":"com.example.notes"}}"#,
        )
        .await;
        assert_eq!(
            post_code(response).await,
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                "unsupported_capability".into()
            ),
        );
    }

    #[tokio::test]
    async fn layout_accepts_current_revision_and_returns_snapshot() {
        let response = send_method(
            "PATCH",
            "/v1/panels/layout",
            Some("Bearer secret"),
            r#"{"revision":1,"items":[{"id":"win-test","x":0,"y":0,"width":640,"height":480,"z":0,"visible":true}]}"#,
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 16 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["revision"], 1);
        assert_eq!(json["items"][0]["id"], "win-test");
    }

    #[tokio::test]
    async fn layout_rejects_stale_revision_with_conflict() {
        let response = send_method(
            "PATCH",
            "/v1/panels/layout",
            Some("Bearer secret"),
            r#"{"revision":2,"items":[]}"#,
        )
        .await;
        assert_eq!(
            post_code(response).await,
            (StatusCode::CONFLICT, "revision_conflict".into())
        );
    }

    #[tokio::test]
    async fn layout_rejects_visible_overlap_with_equal_z() {
        let response = send_method(
            "PATCH",
            "/v1/panels/layout",
            Some("Bearer secret"),
            r#"{"revision":1,"items":[{"id":"a","x":0,"y":0,"width":100,"height":100,"z":1,"visible":true},{"id":"b","x":50,"y":50,"width":100,"height":100,"z":1,"visible":true}]}"#,
        )
        .await;
        assert_eq!(
            post_code(response).await,
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                "layout_overlap_unsupported".into()
            )
        );
    }

    #[tokio::test]
    async fn layout_accepts_overlap_when_z_differ_and_ignores_hidden_overlap() {
        let response = send_method(
            "PATCH",
            "/v1/panels/layout",
            Some("Bearer secret"),
            r#"{"revision":1,"items":[{"id":"a","x":0,"y":0,"width":100,"height":100,"z":1,"visible":true},{"id":"b","x":50,"y":50,"width":100,"height":100,"z":2,"visible":true},{"id":"c","x":50,"y":50,"width":100,"height":100,"z":2,"visible":false}]}"#,
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn navigate_action_validates_its_url() {
        let path = "/v1/panels/win-test/actions";
        let missing = send(path, Some("Bearer secret"), r#"{"action":"navigate"}"#).await;
        assert_eq!(
            post_code(missing).await,
            (StatusCode::BAD_REQUEST, "invalid_request".into())
        );
        for url in ["javascript:alert(1)", "file:///etc/passwd", "example.com"] {
            let body = format!(r#"{{"action":"navigate","url":"{url}"}}"#);
            let response = send_owned(path, Some("Bearer secret"), body).await;
            assert_eq!(
                post_code(response).await,
                (StatusCode::BAD_REQUEST, "invalid_url".into()),
                "{url}"
            );
        }
        let unauthorized = send(
            path,
            None,
            r#"{"action":"navigate","url":"https://a.test"}"#,
        )
        .await;
        assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);
        let ok = send(
            path,
            Some("Bearer secret"),
            r#"{"action":"navigate","url":"https://docs.example.com/a"}"#,
        )
        .await;
        assert_eq!(ok.status(), StatusCode::OK);
        let bytes = to_bytes(ok.into_body(), 16 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["url"], "https://docs.example.com/a");
        assert_eq!(json["title"], "");
    }

    #[tokio::test]
    async fn history_actions_are_accepted() {
        for action in ["back", "forward", "reload", "stop"] {
            let body = format!(r#"{{"action":"{action}"}}"#);
            let response =
                send_owned("/v1/panels/win-test/actions", Some("Bearer secret"), body).await;
            assert_eq!(response.status(), StatusCode::OK, "{action}");
        }
        let unknown = send(
            "/v1/panels/win-test/actions",
            Some("Bearer secret"),
            r#"{"action":"teleport"}"#,
        )
        .await;
        assert_eq!(unknown.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn panels_open_at_a_place_and_validate_geometry() {
        let placed = send(
            "/v1/panels",
            Some("Bearer secret"),
            r#"{"target":{"type":"web","url":"https://example.com"},"x":10,"y":20,"width":640,"height":480,"visible":false}"#,
        )
        .await;
        assert_eq!(placed.status(), StatusCode::CREATED);
        let bytes = to_bytes(placed.into_body(), 16 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["panelId"], "win-placed");
        assert_eq!(json["visible"], false);
        assert_eq!(json["title"], "");

        for body in [
            r#"{"target":{"type":"web","url":"https://example.com"},"x":10,"y":20}"#,
            r#"{"target":{"type":"web","url":"https://example.com"},"x":-1,"y":0,"width":10,"height":10}"#,
            r#"{"target":{"type":"web","url":"https://example.com"},"x":0,"y":0,"width":0,"height":10}"#,
            r#"{"target":{"type":"web","url":"https://example.com"},"x":0,"y":0,"width":20000,"height":10}"#,
        ] {
            let response = send("/v1/panels", Some("Bearer secret"), body).await;
            assert_eq!(
                post_code(response).await,
                (StatusCode::BAD_REQUEST, "invalid_geometry".into()),
                "{body}"
            );
        }
    }

    #[tokio::test]
    async fn a_backend_that_cannot_place_panels_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let router = ApiServer::new("secret".into()).router(store, Arc::new(PlainOpener));
        let auth = ("authorization", "Bearer secret");
        let plain = call(
            &router,
            "POST",
            "/v1/panels",
            &[auth],
            r#"{"target":{"type":"web","url":"https://example.com"}}"#,
        )
        .await;
        assert_eq!(plain.status(), StatusCode::CREATED);
        let placed = call(
            &router,
            "POST",
            "/v1/panels",
            &[auth],
            r#"{"target":{"type":"web","url":"https://example.com"},"x":0,"y":0,"width":10,"height":10}"#,
        )
        .await;
        assert_eq!(
            post_code(placed).await,
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                "unsupported_capability".into()
            )
        );
    }

    #[tokio::test]
    async fn browser_events_reach_subscribers_and_new_window_asks_for_a_listener() {
        use futures_util::StreamExt;
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let server = ApiServer::new("secret".into());
        let router = server.router(store, Arc::new(TestOpener));
        assert!(!server.has_event_subscribers());
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/events")
                    .header(AUTHORIZATION, "Bearer secret")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let mut stream = response.into_body().into_data_stream();
        let id = Uuid::nil();
        server.emit_panel_navigated("p1", id, "https://example.com/a");
        server.emit_panel_title("p1", id, "Example");
        server.emit_panel_new_window("p1", id, "https://example.com/b");
        let mut seen = String::new();
        for _ in 0..3 {
            let bytes = tokio::time::timeout(std::time::Duration::from_secs(2), stream.next())
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            seen.push_str(std::str::from_utf8(&bytes).unwrap());
        }
        assert!(server.has_event_subscribers());
        assert!(seen.contains("event: panel.navigated"));
        assert!(seen.contains(r#""payload":{"url":"https://example.com/a"}"#));
        assert!(seen.contains("event: panel.title"));
        assert!(seen.contains(r#""payload":{"title":"Example"}"#));
        assert!(seen.contains("event: panel.newWindow"));
        assert!(seen.contains(r#""disposition":"tab""#));
        assert!(seen.contains(r#""panelId":"p1""#));
        drop(stream);
        assert!(!server.has_event_subscribers());
    }

    async fn read_events(
        stream: &mut (impl futures_util::Stream<Item = Result<Bytes, axum::Error>> + Unpin),
        count: usize,
    ) -> String {
        use futures_util::StreamExt;
        let mut seen = String::new();
        for _ in 0..count {
            let bytes = tokio::time::timeout(std::time::Duration::from_secs(2), stream.next())
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            seen.push_str(std::str::from_utf8(&bytes).unwrap());
        }
        seen
    }

    #[tokio::test]
    async fn badge_notification_fullscreen_and_capability_events() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let server = ApiServer::new("secret".into());
        let router = server.router(store, Arc::new(TestOpener));
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/events")
                    .header(AUTHORIZATION, "Bearer secret")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let mut stream = response.into_body().into_data_stream();
        let id = Uuid::nil();

        // A badge event follows a title only when the count changes.
        server.emit_panel_title("p1", id, "Inbox");
        server.emit_panel_title("p1", id, "(3) Inbox");
        server.emit_panel_title("p1", id, "(3) Inbox - update");
        server.emit_panel_title("p1", id, "[5] Inbox");
        server.emit_panel_title("p1", id, "Inbox");
        let seen = read_events(&mut stream, 8).await;
        let badges = seen
            .lines()
            .filter(|line| line.starts_with("event: panel.badge"))
            .count();
        assert_eq!(badges, 3, "{seen}");
        assert!(seen.contains(r#""payload":{"count":3}"#));
        assert!(seen.contains(r#""payload":{"count":5}"#));
        assert!(seen.contains(r#""payload":{"count":0}"#));

        server.emit_panel_notification("p1", id, "New DM", "Hello");
        let seen = read_events(&mut stream, 1).await;
        assert!(seen.contains("event: panel.notification"));
        assert!(seen.contains(r#""payload":{"body":"Hello","title":"New DM"}"#));
        assert!(seen.contains(r#""panelId":"p1""#));

        server.emit_capabilities_changed("extensions loaded");
        let seen = read_events(&mut stream, 1).await;
        assert!(seen.contains("event: capabilities.changed"));
        assert!(seen.contains(r#""payload":{"reason":"extensions loaded"}"#));
        assert!(!seen.contains("panelId"), "{seen}");

        // The API reports the actual fullscreen state, without panel fields.
        let request = Request::builder()
            .method("PUT")
            .uri("/v1/window/fullscreen")
            .header(AUTHORIZATION, "Bearer secret")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"enabled":true}"#))
            .unwrap();
        assert_eq!(
            router.clone().oneshot(request).await.unwrap().status(),
            StatusCode::OK
        );
        let seen = read_events(&mut stream, 1).await;
        assert!(seen.contains("event: window.fullscreen"));
        assert!(seen.contains(r#""payload":{"enabled":true}"#));
        assert!(
            !seen.contains("panelId") && !seen.contains("profileId"),
            "{seen}"
        );
    }

    /// Substitutes `${name}` in every string of a fixture value.
    fn fill(
        value: &serde_json::Value,
        vars: &std::collections::HashMap<String, String>,
    ) -> serde_json::Value {
        match value {
            serde_json::Value::String(text) => {
                let mut text = text.clone();
                for (name, replacement) in vars {
                    text = text.replace(&format!("${{{name}}}"), replacement);
                }
                serde_json::Value::String(text)
            }
            serde_json::Value::Array(items) => {
                serde_json::Value::Array(items.iter().map(|item| fill(item, vars)).collect())
            }
            serde_json::Value::Object(map) => serde_json::Value::Object(
                map.iter()
                    .map(|(key, item)| (key.clone(), fill(item, vars)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// Exact comparison except for the `$uuid`, `$string` and `$any` matchers.
    fn fixture_matches(
        expected: &serde_json::Value,
        actual: &serde_json::Value,
        path: &str,
    ) -> Result<(), String> {
        use serde_json::Value;
        match (expected, actual) {
            (Value::String(matcher), _) if matcher == "$any" => Ok(()),
            (Value::String(matcher), Value::String(text)) if matcher == "$uuid" => {
                Uuid::parse_str(text)
                    .map(|_| ())
                    .map_err(|_| format!("{path}: {text} is not a UUID"))
            }
            (Value::String(matcher), Value::String(text)) if matcher == "$string" => {
                if text.is_empty() {
                    Err(format!("{path}: empty string"))
                } else {
                    Ok(())
                }
            }
            (Value::Object(want), Value::Object(got)) => {
                for key in want.keys().chain(got.keys()) {
                    if !want.contains_key(key) || !got.contains_key(key) {
                        return Err(format!("{path}.{key}: present on one side only"));
                    }
                }
                want.iter().try_for_each(|(key, value)| {
                    fixture_matches(value, &got[key], &format!("{path}.{key}"))
                })
            }
            (Value::Array(want), Value::Array(got)) if want.len() == got.len() => want
                .iter()
                .zip(got)
                .enumerate()
                .try_for_each(|(index, (want, got))| {
                    fixture_matches(want, got, &format!("{path}[{index}]"))
                }),
            (want, got) if want == got => Ok(()),
            (want, got) => Err(format!("{path}: expected {want}, got {got}")),
        }
    }

    #[tokio::test]
    async fn contract_fixtures_replay_against_the_router() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts/fixtures");
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect();
        files.sort();
        assert!(
            files.len() >= 6,
            "expected the contract fixtures in {dir:?}"
        );
        for file in files {
            let scenario: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
            let state_dir = tempfile::tempdir().unwrap();
            let store = Store::new(state_dir.path().join("state.json"));
            store.load().unwrap();
            let router = ApiServer::new("secret".into()).router(store, Arc::new(TestOpener));
            let mut vars = std::collections::HashMap::new();
            for (index, step) in scenario["steps"].as_array().unwrap().iter().enumerate() {
                let label = format!(
                    "{} step {index}",
                    file.file_name().unwrap().to_string_lossy()
                );
                let request = fill(&step["request"], &vars);
                let mut builder = Request::builder()
                    .method(request["method"].as_str().unwrap())
                    .uri(request["path"].as_str().unwrap());
                if step["auth"] != "none" {
                    builder = builder.header(AUTHORIZATION, "Bearer secret");
                }
                let body = match request.get("body") {
                    Some(body) => {
                        builder = builder.header("content-type", "application/json");
                        Body::from(body.to_string())
                    }
                    None => Body::empty(),
                };
                let mut request = builder.body(body).unwrap();
                request
                    .extensions_mut()
                    .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 12345))));
                let response = router.clone().oneshot(request).await.unwrap();
                assert_eq!(
                    u64::from(response.status().as_u16()),
                    step["response"]["status"].as_u64().unwrap(),
                    "{label}: status"
                );
                let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
                let actual: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                if let Err(message) = fixture_matches(&step["response"]["body"], &actual, "body") {
                    panic!("{label}: {message}\nactual: {actual}");
                }
                for (name, field) in step["capture"].as_object().into_iter().flatten() {
                    let value = actual[field.as_str().unwrap()].as_str().unwrap();
                    vars.insert(name.clone(), value.to_owned());
                }
            }
        }
    }

    #[tokio::test]
    async fn shortcuts_carry_the_dashboard_flag() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let router = ApiServer::new("secret".into()).router(store, Arc::new(TestOpener));
        let auth = ("authorization", "Bearer secret");
        let created = call(
            &router,
            "POST",
            "/v1/shortcuts",
            &[auth],
            r#"{"name":"Office","url":"https://wick.example.com","dashboard":true}"#,
        )
        .await;
        assert_eq!(created.status(), StatusCode::CREATED);
        let bytes = to_bytes(created.into_body(), 16 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["dashboard"], true);
        let id = json["id"].as_str().unwrap().to_owned();
        let path = format!("/v1/shortcuts/{id}");
        let patched = call(&router, "PATCH", &path, &[auth], r#"{"dashboard":false}"#).await;
        let bytes = to_bytes(patched.into_body(), 16 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["dashboard"], false);
        let plain = call(
            &router,
            "POST",
            "/v1/shortcuts",
            &[auth],
            r#"{"name":"Docs","url":"https://docs.example.com"}"#,
        )
        .await;
        let bytes = to_bytes(plain.into_body(), 16 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["dashboard"], false);
    }

    async fn json_body(response: Response) -> serde_json::Value {
        let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    const TINY_PNG: &str = "data:image/png;base64,iVBORw0KGgo=";

    #[tokio::test]
    async fn shortcuts_store_app_fields_and_reject_bad_ones() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let router = ApiServer::new("secret".into()).router(store, Arc::new(TestOpener));
        let auth = ("authorization", "Bearer secret");
        let body = format!(
            r##"{{"name":"Acme Mail","url":"https://mail.example.com","icon":"{TINY_PNG}","themeColor":"#ABC","standalone":true,"showAddressBar":true,"isolated":true}}"##
        );
        let created = call(&router, "POST", "/v1/shortcuts", &[auth], &body).await;
        assert_eq!(created.status(), StatusCode::CREATED);
        let json = json_body(created).await;
        assert_eq!(json["icon"], TINY_PNG);
        assert_eq!(json["themeColor"], "#abc");
        assert_eq!(json["standalone"], true);
        assert_eq!(json["showAddressBar"], true);
        let again = call(&router, "POST", "/v1/shortcuts", &[auth], &body).await;
        let second = json_body(again).await;
        assert_ne!(json["profileId"], second["profileId"]);
        let profiles = json_body(call(&router, "GET", "/v1/profiles", &[auth], "").await).await;
        let names: Vec<&str> = profiles
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        assert!(names.contains(&"app-acme-mail") && names.contains(&"app-acme-mail-2"));

        let id = json["id"].as_str().unwrap();
        let path = format!("/v1/shortcuts/{id}");
        let cleared = call(
            &router,
            "PATCH",
            &path,
            &[auth],
            r##"{"icon":null,"themeColor":"#112233","standalone":false,"showAddressBar":false}"##,
        )
        .await;
        let cleared = json_body(cleared).await;
        assert!(cleared["icon"].is_null());
        assert_eq!(cleared["themeColor"], "#112233");
        assert_eq!(cleared["standalone"], false);
        assert_eq!(cleared["showAddressBar"], false);
        let kept =
            json_body(call(&router, "PATCH", &path, &[auth], r#"{"name":"Mail"}"#).await).await;
        assert_eq!(kept["themeColor"], "#112233", "absent keys are left alone");
        let moved =
            json_body(call(&router, "PATCH", &path, &[auth], r#"{"isolated":true}"#).await).await;
        assert_ne!(moved["profileId"], json["profileId"]);
        assert_eq!(
            call(
                &router,
                "PATCH",
                &path,
                &[auth],
                r#"{"icon":null,"themeColor":null}"#
            )
            .await
            .status(),
            StatusCode::OK
        );

        for bad in [
            r#"{"icon":"https://example.com/a.png"}"#,
            r#"{"icon":"data:text/html;base64,PGI+"}"#,
            r#"{"themeColor":"blue"}"#,
            r##"{"isolated":true,"profile":"default"}"##,
        ] {
            let create = format!(
                r#"{{"name":"X","url":"https://x.example.com",{}"#,
                &bad[1..]
            );
            let response = call(&router, "POST", "/v1/shortcuts", &[auth], &create).await;
            assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{bad}");
            let patch = call(&router, "PATCH", &path, &[auth], bad).await;
            assert_eq!(patch.status(), StatusCode::BAD_REQUEST, "{bad}");
        }
        let huge = format!(
            r#"{{"icon":"data:image/png;base64,{}"}}"#,
            "A".repeat(300 * 1024)
        );
        let response = call(&router, "PATCH", &path, &[auth], &huge).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    /// Serves a tiny site on loopback: a page with a manifest, the manifest, an
    /// icon, a redirect and an oversized page.
    fn serve_fixture_site() -> u16 {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = request.split_whitespace().nth(1).unwrap_or("/").to_owned();
                let (status, extra, body): (&str, String, Vec<u8>) = match path.as_str() {
                    "/" => ("200 OK", String::new(), b"<title>Fixture</title><link rel=\"manifest\" href=\"/m.json\">".to_vec()),
                    "/m.json" => ("200 OK", String::new(), br##"{"name":"Fixture App","display":"minimal-ui","theme_color":"#336699","icons":[{"src":"/icon.png","sizes":"128x128"}]}"##.to_vec()),
                    "/icon.png" => ("200 OK", String::new(), b"\x89PNG\r\n\x1a\nPIXELS".to_vec()),
                    "/go" => ("302 Found", "Location: /\r\n".into(), Vec::new()),
                    "/big" => ("200 OK", String::new(), vec![b'a'; 3 * 1024 * 1024]),
                    _ => ("404 Not Found", String::new(), b"nope".to_vec()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        port
    }

    #[tokio::test]
    async fn inspect_endpoint_reads_a_site_and_maps_errors() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let router = ApiServer::new("secret".into()).router(store, Arc::new(TestOpener));
        let auth = ("authorization", "Bearer secret");
        let port = serve_fixture_site();

        let anonymous = call(
            &router,
            "POST",
            "/v1/apps/inspect",
            &[],
            r#"{"url":"https://example.com"}"#,
        )
        .await;
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        let body = format!(r#"{{"url":"http://127.0.0.1:{port}/go"}}"#);
        let ok = call(&router, "POST", "/v1/apps/inspect", &[auth], &body).await;
        assert_eq!(ok.status(), StatusCode::OK);
        let json = json_body(ok).await;
        assert_eq!(
            json["url"],
            format!("http://127.0.0.1:{port}/"),
            "redirect followed"
        );
        assert_eq!(json["name"], "Fixture App");
        assert_eq!(json["display"], "minimal-ui");
        assert_eq!(json["themeColor"], "#336699");
        assert_eq!(json["hasManifest"], true);
        assert!(json["icon"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,"));

        for (url, status, code) in [
            (
                "ftp://example.com".to_owned(),
                StatusCode::BAD_REQUEST,
                "invalid_url",
            ),
            (
                "not a url".to_owned(),
                StatusCode::BAD_REQUEST,
                "invalid_url",
            ),
            (
                format!("http://127.0.0.1:{port}/missing"),
                StatusCode::BAD_GATEWAY,
                "fetch_failed",
            ),
            (
                format!("http://127.0.0.1:{port}/big"),
                StatusCode::BAD_GATEWAY,
                "fetch_failed",
            ),
            (
                "http://127.0.0.1:1/".to_owned(),
                StatusCode::BAD_GATEWAY,
                "fetch_failed",
            ),
        ] {
            let body = format!(r#"{{"url":"{url}"}}"#);
            let response = call(&router, "POST", "/v1/apps/inspect", &[auth], &body).await;
            assert_eq!(response.status(), status, "{url}");
            assert_eq!(json_body(response).await["error"]["code"], code, "{url}");
        }
        let missing = call(&router, "POST", "/v1/apps/inspect", &[auth], "{}").await;
        assert_eq!(missing.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn new_operations_are_covered_by_the_cors_check() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let router = ApiServer::new("secret".into()).router(store, Arc::new(TestOpener));
        let auth = ("authorization", "Bearer secret");
        let foreign = call(
            &router,
            "POST",
            "/v1/panels/win-test/actions",
            &[auth, ("origin", "https://evil.example.com")],
            r#"{"action":"navigate","url":"https://example.com"}"#,
        )
        .await;
        assert_eq!(foreign.status(), StatusCode::FORBIDDEN);
        seed_grant(dir.path(), "https://wick.example.com", "grant-token");
        let paired = call(
            &router,
            "POST",
            "/v1/panels/win-test/actions",
            &[auth, ("origin", "https://wick.example.com")],
            r#"{"action":"reload"}"#,
        )
        .await;
        assert_eq!(paired.status(), StatusCode::OK);
        assert_eq!(
            paired.headers()["access-control-allow-origin"],
            "https://wick.example.com"
        );
    }

    #[tokio::test]
    async fn replacing_the_token_revokes_the_previous_token() {
        let dir = tempfile::tempdir().unwrap();
        let server = ApiServer::new("first".into());
        let router = server.router(
            Store::new(dir.path().join("state.json")),
            Arc::new(TestOpener),
        );
        let request = |token: &str| {
            Request::builder()
                .uri("/v1/capabilities")
                .header(AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap()
        };
        assert_eq!(
            router
                .clone()
                .oneshot(request("first"))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        server.replace_token("second".into()).unwrap();
        assert_eq!(
            router
                .clone()
                .oneshot(request("first"))
                .await
                .unwrap()
                .status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            router.oneshot(request("second")).await.unwrap().status(),
            StatusCode::OK
        );
    }

    /// A backend with two fake apps, one of which has two windows.
    struct NativeOpener {
        embedded: std::sync::Mutex<Vec<String>>,
    }
    impl NativeOpener {
        fn new() -> Self {
            Self {
                embedded: Default::default(),
            }
        }
        fn window(id: &str, title: &str) -> NativeWindow {
            NativeWindow {
                id: id.into(),
                title: title.into(),
                class_name: "Edit".into(),
                rect: NativeRect {
                    x: 1,
                    y: 2,
                    width: 300,
                    height: 200,
                },
            }
        }
    }
    impl WindowOpener for NativeOpener {
        fn supports_panel_management(&self) -> bool {
            true
        }
        fn open(&self, _: &str, _: Uuid, _: &str) -> Result<String, String> {
            Ok("win-native-test".into())
        }
        fn native_unavailable_reason(&self) -> Option<&'static str> {
            None
        }
        fn list_native_apps(&self) -> Result<Vec<NativeApp>, String> {
            Ok(vec![NativeApp {
                id: "app-1".into(),
                name: "editor.exe".into(),
                exe_path: "C:\\Tools\\editor.exe".into(),
                window_count: 2,
            }])
        }
        fn list_native_windows(&self, app_id: &str) -> Result<Vec<NativeWindow>, String> {
            if app_id == "app-1" {
                Ok(vec![
                    Self::window("11", "notes"),
                    Self::window("12", "todo"),
                ])
            } else {
                Err("app_not_found".into())
            }
        }
        fn open_native_panel(
            &self,
            window_id: &str,
            placement: &PanelPlacement,
        ) -> Result<PanelDescriptor, String> {
            if !matches!(window_id, "11" | "12") {
                return Err("native_window_not_found".into());
            }
            let mut embedded = self.embedded.lock().unwrap();
            if embedded.iter().any(|id| id == window_id) {
                return Err("native_window_already_embedded".into());
            }
            embedded.push(window_id.to_owned());
            Ok(PanelDescriptor {
                panel_id: format!("native-{window_id}"),
                kind: PanelKind::Native,
                native_window: Some(window_id.to_owned()),
                url: String::new(),
                profile_id: Uuid::nil(),
                profile: String::new(),
                visible: placement.visible.unwrap_or(true),
                title: "notes".into(),
            })
        }
        fn open_native_shortcut(
            &self,
            _: Uuid,
            target: &NativeTarget,
        ) -> Result<PanelDescriptor, String> {
            assert!(target.exe_path.ends_with("editor.exe"));
            self.open_native_panel("11", &PanelPlacement::default())
        }
    }

    async fn native_router() -> (Router, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let router = ApiServer::new("secret".into()).router(store, Arc::new(NativeOpener::new()));
        (router, dir)
    }

    async fn json_of(response: Response) -> serde_json::Value {
        let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn native_capabilities_follow_the_backend() {
        let auth = ("authorization", "Bearer secret");
        let (router, _dir) = native_router().await;
        let json = json_of(call(&router, "GET", "/v1/capabilities", &[auth], "").await).await;
        assert_eq!(json["features"]["apps"]["available"], true);
        assert_eq!(json["features"]["nativeWindows"]["available"], true);

        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let plain = ApiServer::new("secret".into()).router(store, Arc::new(PlainOpener));
        let json = json_of(call(&plain, "GET", "/v1/capabilities", &[auth], "").await).await;
        assert_eq!(json["features"]["apps"]["available"], false);
        assert!(json["features"]["nativeWindows"]["reason"].is_string());
        for path in ["/v1/apps", "/v1/apps/app-1/windows"] {
            let response = call(&plain, "GET", path, &[auth], "").await;
            assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        }
    }

    #[tokio::test]
    async fn apps_and_windows_are_listed_and_need_auth() {
        let auth = ("authorization", "Bearer secret");
        let (router, _dir) = native_router().await;
        assert_eq!(
            call(&router, "GET", "/v1/apps", &[], "").await.status(),
            StatusCode::UNAUTHORIZED
        );
        let apps = json_of(call(&router, "GET", "/v1/apps", &[auth], "").await).await;
        assert_eq!(apps[0]["name"], "editor.exe");
        assert_eq!(apps[0]["windowCount"], 2);
        assert_eq!(apps[0]["exePath"], "C:\\Tools\\editor.exe");
        let windows =
            json_of(call(&router, "GET", "/v1/apps/app-1/windows", &[auth], "").await).await;
        assert_eq!(windows[1]["id"], "12");
        assert_eq!(windows[0]["class"], "Edit");
        assert_eq!(windows[0]["rect"]["width"], 300);
        let missing = call(&router, "GET", "/v1/apps/nope/windows", &[auth], "").await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn native_panels_open_with_placement_and_report_conflicts() {
        let auth = ("authorization", "Bearer secret");
        let (router, _dir) = native_router().await;
        let body =
            r#"{"nativeWindow":"11","x":10,"y":20,"width":640,"height":480,"visible":false}"#;
        let response = call(&router, "POST", "/v1/panels", &[auth], body).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let panel = json_of(response).await;
        assert_eq!(panel["kind"], "native");
        assert_eq!(panel["nativeWindow"], "11");
        assert_eq!(panel["visible"], false);

        let again = call(&router, "POST", "/v1/panels", &[auth], body).await;
        assert_eq!(again.status(), StatusCode::CONFLICT);
        let gone = call(
            &router,
            "POST",
            "/v1/panels",
            &[auth],
            r#"{"nativeWindow":"99"}"#,
        )
        .await;
        assert_eq!(gone.status(), StatusCode::NOT_FOUND);
        for bad in [
            r#"{"nativeWindow":""}"#,
            r#"{}"#,
            r#"{"nativeWindow":"11","target":{"type":"web","url":"https://example.com"}}"#,
            r#"{"nativeWindow":"12","x":1}"#,
        ] {
            let response = call(&router, "POST", "/v1/panels", &[auth], bad).await;
            assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{bad}");
        }
        // The older target form still reaches the same path.
        let target = r#"{"target":{"type":"native","nativeWindow":"12"}}"#;
        let response = call(&router, "POST", "/v1/panels", &[auth], target).await;
        assert_eq!(response.status(), StatusCode::CREATED);
    }

    #[tokio::test]
    async fn native_shortcuts_are_saved_and_reopen_through_the_backend() {
        let auth = ("authorization", "Bearer secret");
        let (router, _dir) = native_router().await;
        let body = r#"{"name":"Editor","kind":"native","native":{"exePath":"C:\\Tools\\editor.exe","windowTitle":"notes"}}"#;
        let created = call(&router, "POST", "/v1/shortcuts", &[auth], body).await;
        assert_eq!(created.status(), StatusCode::CREATED);
        let shortcut = json_of(created).await;
        assert_eq!(shortcut["kind"], "native");
        assert_eq!(shortcut["url"], "");
        assert_eq!(shortcut["native"]["windowTitle"], "notes");
        let id = shortcut["id"].as_str().unwrap().to_owned();

        let listed = json_of(call(&router, "GET", "/v1/shortcuts", &[auth], "").await).await;
        assert_eq!(listed[0]["native"]["exePath"], "C:\\Tools\\editor.exe");

        let opened = call(
            &router,
            "POST",
            &format!("/v1/shortcuts/{id}/open"),
            &[auth],
            "",
        )
        .await;
        assert_eq!(opened.status(), StatusCode::OK);
        assert_eq!(json_of(opened).await["windowId"], "native-11");

        let url_patch = call(
            &router,
            "PATCH",
            &format!("/v1/shortcuts/{id}"),
            &[auth],
            r#"{"url":"https://example.com"}"#,
        )
        .await;
        assert_eq!(url_patch.status(), StatusCode::BAD_REQUEST);

        for bad in [
            r#"{"name":"X","kind":"native"}"#,
            r#"{"name":"X","kind":"native","native":{"exePath":" "}}"#,
            r#"{"name":"X","kind":"native","url":"https://example.com","native":{"exePath":"a.exe"}}"#,
            r#"{"name":"X","url":"https://example.com","native":{"exePath":"a.exe"}}"#,
        ] {
            let response = call(&router, "POST", "/v1/shortcuts", &[auth], bad).await;
            assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{bad}");
        }

        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let plain = ApiServer::new("secret".into()).router(store, Arc::new(PlainOpener));
        let refused = call(&plain, "POST", "/v1/shortcuts", &[auth], body).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    const JSON_HEADER: (&str, &str) = ("content-type", "application/json");

    fn connect_server(dir: &std::path::Path) -> (ApiServer, Router) {
        let store = Store::new(dir.join("state.json"));
        store.load().unwrap();
        let server = ApiServer::new("secret".into())
            .with_connect_poll_timeout(std::time::Duration::from_millis(200));
        let router = server.router(store, Arc::new(TestOpener));
        (server, router)
    }

    async fn ask(router: &Router, origin: &str, body: &str) -> Response {
        call(
            router,
            "POST",
            "/v1/connect",
            &[("origin", origin), JSON_HEADER],
            body,
        )
        .await
    }

    #[tokio::test]
    async fn a_site_connects_with_allow_and_gets_its_own_scoped_token() {
        let dir = tempfile::tempdir().unwrap();
        let (server, router) = connect_server(dir.path());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        server.set_connect_notifier(move |prompt| sink.lock().unwrap().push(prompt));
        let site = "https://app.example.com";

        let accepted = ask(&router, site, r#"{"name":"Acme"}"#).await;
        assert_eq!(accepted.status(), StatusCode::ACCEPTED);
        assert_eq!(
            accepted.headers()["access-control-allow-origin"],
            site,
            "any page may ask"
        );
        let id = json_body(accepted).await["requestId"]
            .as_str()
            .unwrap()
            .to_owned();
        let prompt = server.pending_connect().unwrap();
        assert_eq!(prompt.request_id, id);
        assert_eq!(
            (prompt.name.as_str(), prompt.origin.as_str(), prompt.local),
            ("Acme", site, false)
        );
        assert_eq!(seen.lock().unwrap().len(), 1);

        let busy = ask(&router, "https://other.example.com", r#"{"name":"Other"}"#).await;
        assert_eq!(
            post_code(busy).await,
            (StatusCode::TOO_MANY_REQUESTS, "request_pending".into())
        );

        let path = format!("/v1/connect/{id}");
        let stranger = call(
            &router,
            "GET",
            &path,
            &[("origin", "https://other.example.com")],
            "",
        )
        .await;
        assert_eq!(stranger.status(), StatusCode::NOT_FOUND);
        let waiting = call(&router, "GET", &path, &[("origin", site)], "").await;
        assert_eq!(json_body(waiting).await["status"], "pending");

        server.resolve_connect(&id, true).unwrap();
        let allowed = json_body(call(&router, "GET", &path, &[("origin", site)], "").await).await;
        assert_eq!(allowed["status"], "allowed");
        let token = allowed["token"].as_str().unwrap().to_owned();
        let again = json_body(call(&router, "GET", &path, &[("origin", site)], "").await).await;
        assert_eq!(again["status"], "allowed");
        assert!(again.get("token").is_none(), "the token is handed out once");
        let state = Store::new(dir.path().join("state.json")).load().unwrap();
        assert!(!serde_json::to_string(&state).unwrap().contains(&token));

        let bearer = format!("Bearer {token}");
        let auth = ("authorization", bearer.as_str());
        let ok = call(
            &router,
            "GET",
            "/v1/capabilities",
            &[auth, ("origin", site)],
            "",
        )
        .await;
        assert_eq!(ok.status(), StatusCode::OK);
        assert_eq!(ok.headers()["access-control-allow-origin"], site);
        let no_origin = call(&router, "GET", "/v1/capabilities", &[auth], "").await;
        assert_eq!(no_origin.status(), StatusCode::UNAUTHORIZED);
        let elsewhere = call(
            &router,
            "GET",
            "/v1/capabilities",
            &[auth, ("origin", "https://other.example.com")],
            "",
        )
        .await;
        assert_eq!(elsewhere.status(), StatusCode::FORBIDDEN);
        // Even when the other site is connected too, this token stays with its own origin.
        seed_grant(dir.path(), "https://other.example.com", "other-token");
        let stolen = call(
            &router,
            "GET",
            "/v1/capabilities",
            &[auth, ("origin", "https://other.example.com")],
            "",
        )
        .await;
        assert_eq!(stolen.status(), StatusCode::UNAUTHORIZED);
        let state = Store::new(dir.path().join("state.json")).load().unwrap();
        assert!(state
            .grants
            .iter()
            .any(|g| g.origin == site && g.last_used_at.is_some()));
    }

    #[tokio::test]
    async fn grants_are_listed_and_revoked_with_the_master_token_only() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router) = connect_server(dir.path());
        seed_grant(dir.path(), "https://app.example.com", "grant-token");
        let master = ("authorization", "Bearer secret");
        let grant = ("authorization", "Bearer grant-token");
        let site = ("origin", "https://app.example.com");

        let listed = call(&router, "GET", "/v1/grants", &[master], "").await;
        assert_eq!(listed.status(), StatusCode::OK);
        let json = json_body(listed).await;
        assert_eq!(json["grants"][0]["origin"], "https://app.example.com");
        assert_eq!(json["grants"][0]["name"], "Test app");
        assert_eq!(json["grants"][0]["hasToken"], true);
        assert!(!json.to_string().contains("tokenHash"));
        assert!(!json.to_string().contains("token_hash"));

        for headers in [&[grant, site][..], &[grant][..], &[master, site][..]] {
            let denied = call(&router, "GET", "/v1/grants", headers, "").await;
            assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
        }
        let denied = call(
            &router,
            "DELETE",
            "/v1/grants?origin=https://app.example.com",
            &[grant],
            "",
        )
        .await;
        assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);

        let revoked = call(
            &router,
            "DELETE",
            "/v1/grants?origin=https://App.Example.com/",
            &[master],
            "",
        )
        .await;
        assert_eq!(revoked.status(), StatusCode::NO_CONTENT);
        let gone = call(
            &router,
            "DELETE",
            "/v1/grants?origin=https://app.example.com",
            &[master],
            "",
        )
        .await;
        assert_eq!(gone.status(), StatusCode::NOT_FOUND);
        let after = call(&router, "GET", "/v1/capabilities", &[grant], "").await;
        assert_eq!(after.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn deny_blocks_the_origin_for_a_day_and_reads_as_denied() {
        let dir = tempfile::tempdir().unwrap();
        let (server, router) = connect_server(dir.path());
        let site = "https://app.example.com";
        let id = json_body(ask(&router, site, "").await).await["requestId"]
            .as_str()
            .unwrap()
            .to_owned();
        let prompt = server.resolve_connect(&id, false).unwrap();
        assert_eq!(prompt.origin, site);
        let path = format!("/v1/connect/{id}");
        let polled = json_body(call(&router, "GET", &path, &[("origin", site)], "").await).await;
        assert_eq!(polled["status"], "denied");
        let again = ask(&router, site, "").await;
        assert_eq!(again.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(again.headers().contains_key("retry-after"));
        assert_eq!(json_body(again).await["error"]["code"], "recently_denied");
        assert!(server.list_grants().unwrap().is_empty());
        assert!(server.resolve_connect(&id, true).is_err());
    }

    #[tokio::test]
    async fn local_scripts_connect_by_name_without_an_origin() {
        let dir = tempfile::tempdir().unwrap();
        let (server, router) = connect_server(dir.path());
        let anonymous = call(
            &router,
            "POST",
            "/v1/connect",
            &[JSON_HEADER],
            r#"{"name":"Tool"}"#,
        )
        .await;
        assert_eq!(
            post_code(anonymous).await,
            (StatusCode::BAD_REQUEST, "origin_required".into())
        );
        let bad_name = call(
            &router,
            "POST",
            "/v1/connect",
            &[JSON_HEADER],
            r#"{"name":"  ","kind":"local"}"#,
        )
        .await;
        assert_eq!(
            post_code(bad_name).await,
            (StatusCode::BAD_REQUEST, "invalid_name".into())
        );
        let opaque = ask(&router, "null", "{}").await;
        assert_eq!(
            post_code(opaque).await,
            (StatusCode::BAD_REQUEST, "invalid_origin".into())
        );

        let accepted = call(
            &router,
            "POST",
            "/v1/connect",
            &[JSON_HEADER],
            r#"{"name":"Tool","kind":"local"}"#,
        )
        .await;
        assert_eq!(accepted.status(), StatusCode::ACCEPTED);
        let id = json_body(accepted).await["requestId"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(server.pending_connect().unwrap().local);
        server.resolve_connect(&id, true).unwrap();
        let path = format!("/v1/connect/{id}");
        let token = json_body(call(&router, "GET", &path, &[], "").await).await["token"]
            .as_str()
            .unwrap()
            .to_owned();
        let bearer = format!("Bearer {token}");
        let auth = ("authorization", bearer.as_str());
        let ok = call(&router, "GET", "/v1/capabilities", &[auth], "").await;
        assert_eq!(ok.status(), StatusCode::OK);
        seed_grant(dir.path(), "https://app.example.com", "site-token");
        let browser = call(
            &router,
            "GET",
            "/v1/capabilities",
            &[auth, ("origin", "https://app.example.com")],
            "",
        )
        .await;
        assert_eq!(browser.status(), StatusCode::UNAUTHORIZED);
        let grants = server.list_grants().unwrap();
        assert!(grants.iter().any(|g| g.local && g.name == "Tool"));
        assert!(server.revoke_grant("local:tool").unwrap());
    }

    /// A desktop-like backend whose window is a plain value.
    #[derive(Default)]
    struct WindowStub {
        window: Mutex<WindowState>,
        shortcut_calls: Mutex<Vec<Uuid>>,
    }
    impl WindowOpener for WindowStub {
        fn open(&self, _: &str, _: Uuid, _: &str) -> Result<String, String> {
            Ok("win-stub".into())
        }
        fn supports_window_control(&self) -> bool {
            true
        }
        fn window_state(&self) -> Result<WindowState, String> {
            Ok(*self.window.lock().unwrap())
        }
        fn window_action(&self, action: WindowAction) -> Result<WindowState, String> {
            let mut window = self.window.lock().unwrap();
            match action {
                WindowAction::Minimize => window.minimized = true,
                WindowAction::Maximize => window.maximized = true,
                WindowAction::Unmaximize => window.maximized = false,
                WindowAction::Restore => {
                    window.minimized = false;
                    window.maximized = false;
                    window.visible = true;
                }
                WindowAction::Hide => window.visible = false,
                WindowAction::Show => window.visible = true,
                WindowAction::Focus => window.focused = true,
                WindowAction::Close | WindowAction::Quit => return Err("closing".into()),
            }
            Ok(*window)
        }
        fn set_always_on_top(&self, enabled: bool) -> Result<WindowState, String> {
            let mut window = self.window.lock().unwrap();
            window.always_on_top = enabled;
            Ok(*window)
        }
        fn set_window_size(&self, size: WindowSize) -> Result<WindowState, String> {
            let mut window = self.window.lock().unwrap();
            window.size = size;
            Ok(*window)
        }
        fn set_window_position(&self, position: WindowPosition) -> Result<WindowState, String> {
            let mut window = self.window.lock().unwrap();
            window.position = position;
            Ok(*window)
        }
        fn create_desktop_shortcut(&self, id: Uuid) -> Result<String, String> {
            self.shortcut_calls.lock().unwrap().push(id);
            Ok(format!("/home/user/Desktop/{id}.desktop"))
        }
    }

    fn window_router(dir: &std::path::Path) -> (ApiServer, Router, Arc<WindowStub>) {
        let store = Store::new(dir.join("state.json"));
        store.load().unwrap();
        let server = ApiServer::new("secret".into());
        let stub = Arc::new(WindowStub::default());
        let router = server.router(store, stub.clone());
        (server, router, stub)
    }

    #[tokio::test]
    async fn window_endpoints_read_and_change_the_window() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router, _stub) = window_router(dir.path());
        let auth = ("authorization", "Bearer secret");
        let denied = call(&router, "GET", "/v1/window", &[], "").await;
        assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
        let initial = json_body(call(&router, "GET", "/v1/window", &[auth], "").await).await;
        assert_eq!(initial["fullscreen"], false);
        assert_eq!(initial["size"]["width"], 0.0);
        assert!(initial["alwaysOnTop"].is_boolean());
        let after = json_body(
            call(
                &router,
                "POST",
                "/v1/window/actions",
                &[auth],
                r#"{"action":"maximize"}"#,
            )
            .await,
        )
        .await;
        assert_eq!(after["maximized"], true);
        let top = json_body(
            call(
                &router,
                "PUT",
                "/v1/window/always-on-top",
                &[auth],
                r#"{"enabled":true}"#,
            )
            .await,
        )
        .await;
        assert_eq!(top["alwaysOnTop"], true);
        let sized = json_body(
            call(
                &router,
                "PUT",
                "/v1/window/size",
                &[auth],
                r#"{"width":1024,"height":700.5}"#,
            )
            .await,
        )
        .await;
        assert_eq!(sized["size"]["width"], 1024.0);
        assert_eq!(sized["size"]["height"], 700.5);
        let moved = json_body(
            call(
                &router,
                "PUT",
                "/v1/window/position",
                &[auth],
                r#"{"x":-20,"y":40}"#,
            )
            .await,
        )
        .await;
        assert_eq!(moved["position"]["x"], -20.0);
        let read = json_body(call(&router, "GET", "/v1/window", &[auth], "").await).await;
        assert_eq!(read["maximized"], true);
        assert_eq!(read["size"]["width"], 1024.0);
    }

    #[tokio::test]
    async fn window_endpoints_reject_bad_input_and_failures() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router, _stub) = window_router(dir.path());
        let auth = ("authorization", "Bearer secret");
        for (method, path, body) in [
            ("POST", "/v1/window/actions", r#"{"action":"explode"}"#),
            ("POST", "/v1/window/actions", "{}"),
            ("PUT", "/v1/window/always-on-top", r#"{"enabled":"yes"}"#),
            ("PUT", "/v1/window/size", r#"{"width":0,"height":100}"#),
            ("PUT", "/v1/window/size", r#"{"width":100,"height":99999}"#),
            ("PUT", "/v1/window/size", r#"{"width":100}"#),
            ("PUT", "/v1/window/position", r#"{"x":"a","y":1}"#),
            ("PUT", "/v1/window/position", r#"{"x":1e9,"y":1}"#),
        ] {
            let response = call(&router, method, path, &[auth], body).await;
            assert_eq!(
                post_code(response).await,
                (StatusCode::BAD_REQUEST, "invalid_request".to_owned()),
                "{path} {body}"
            );
        }
        let failed = call(
            &router,
            "POST",
            "/v1/window/actions",
            &[auth],
            r#"{"action":"quit"}"#,
        )
        .await;
        assert_eq!(
            post_code(failed).await,
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "window_failed".to_owned()
            )
        );
    }

    #[tokio::test]
    async fn window_endpoints_are_unavailable_without_a_desktop_window() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        store.load().unwrap();
        let router = ApiServer::new("secret".into()).router(store, Arc::new(PlainOpener));
        let auth = ("authorization", "Bearer secret");
        for (method, path, body) in [
            ("GET", "/v1/window", ""),
            ("POST", "/v1/window/actions", r#"{"action":"hide"}"#),
            ("PUT", "/v1/settings", r#"{"closeToTray":true}"#),
        ] {
            let response = call(&router, method, path, &[auth], body).await;
            assert_eq!(
                post_code(response).await,
                (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "unsupported_capability".to_owned()
                ),
                "{path}"
            );
        }
        let caps = json_body(call(&router, "GET", "/v1/capabilities", &[auth], "").await).await;
        assert_eq!(caps["features"]["window"]["available"], false);
        assert_eq!(caps["features"]["settings"]["available"], false);
    }

    #[tokio::test]
    async fn capabilities_report_window_control_on_a_desktop_backend() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router, _stub) = window_router(dir.path());
        let auth = ("authorization", "Bearer secret");
        let caps = json_body(call(&router, "GET", "/v1/capabilities", &[auth], "").await).await;
        assert_eq!(caps["features"]["window"]["available"], true);
        assert_eq!(caps["features"]["settings"]["available"], true);
    }

    #[tokio::test]
    async fn grant_tokens_may_control_the_window_but_other_origins_may_not() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router, _stub) = window_router(dir.path());
        seed_grant(dir.path(), "https://app.example.com", "site-token");
        let origin = ("origin", "https://app.example.com");
        let ok = call(
            &router,
            "GET",
            "/v1/window",
            &[("authorization", "Bearer site-token"), origin],
            "",
        )
        .await;
        assert_eq!(ok.status(), StatusCode::OK);
        let other = call(
            &router,
            "GET",
            "/v1/window",
            &[
                ("authorization", "Bearer site-token"),
                ("origin", "https://other.example.com"),
            ],
            "",
        )
        .await;
        assert_eq!(other.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn settings_persist_partial_updates() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router, _stub) = window_router(dir.path());
        let auth = ("authorization", "Bearer secret");
        let initial = json_body(call(&router, "GET", "/v1/settings", &[auth], "").await).await;
        assert_eq!(initial["closeToTray"], false);
        assert_eq!(initial["startMinimized"], false);
        let first = json_body(
            call(
                &router,
                "PUT",
                "/v1/settings",
                &[auth],
                r#"{"closeToTray":true}"#,
            )
            .await,
        )
        .await;
        assert_eq!(first["closeToTray"], true);
        assert_eq!(first["startMinimized"], false);
        let second = json_body(
            call(
                &router,
                "PUT",
                "/v1/settings",
                &[auth],
                r#"{"startMinimized":true}"#,
            )
            .await,
        )
        .await;
        assert_eq!(second["closeToTray"], true);
        assert_eq!(second["startMinimized"], true);
        let saved = Store::new(dir.path().join("state.json")).load().unwrap();
        assert!(saved.settings.close_to_tray && saved.settings.start_minimized);
        for body in [
            r#"{"closeToTray":"yes"}"#,
            r#"{"launchAtLogin":true}"#,
            "[]",
        ] {
            let response = call(&router, "PUT", "/v1/settings", &[auth], body).await;
            assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{body}");
        }
    }

    #[tokio::test]
    async fn window_changes_become_window_state_events() {
        use futures_util::StreamExt;
        let dir = tempfile::tempdir().unwrap();
        let (server, router, _stub) = window_router(dir.path());
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/events")
                    .header(AUTHORIZATION, "Bearer secret")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let mut stream = response.into_body().into_data_stream();
        let auth = ("authorization", "Bearer secret");
        call(
            &router,
            "POST",
            "/v1/window/actions",
            &[auth],
            r#"{"action":"minimize"}"#,
        )
        .await;
        let changed = WindowState {
            size: WindowSize {
                width: 800.0,
                height: 600.0,
            },
            ..WindowState::default()
        };
        server.emit_window_state(&changed);
        server.emit_window_state(&changed);
        let mut seen = String::new();
        for _ in 0..2 {
            let bytes = tokio::time::timeout(std::time::Duration::from_secs(2), stream.next())
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            seen.push_str(std::str::from_utf8(&bytes).unwrap());
        }
        assert_eq!(seen.matches("event: window.state").count(), 2);
        assert!(seen.contains(r#""minimized":true"#));
        assert!(seen.contains(r#""width":800.0"#));
        // The repeated identical state is dropped.
        let more = tokio::time::timeout(std::time::Duration::from_millis(200), stream.next()).await;
        assert!(more.is_err());
    }

    #[tokio::test]
    async fn shortcuts_accept_every_app_option_in_one_patch() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router, _stub) = window_router(dir.path());
        let auth = ("authorization", "Bearer secret");
        let created = json_body(
            call(
                &router,
                "POST",
                "/v1/shortcuts",
                &[auth],
                r#"{"name":"Office","url":"https://app.example.com"}"#,
            )
            .await,
        )
        .await;
        let id = created["id"].as_str().unwrap().to_owned();
        call(
            &router,
            "POST",
            "/v1/profiles",
            &[auth],
            r#"{"name":"work"}"#,
        )
        .await;
        let patched = json_body(
            call(
                &router,
                "PATCH",
                &format!("/v1/shortcuts/{id}"),
                &[auth],
                &format!(
                    r#"{{"name":"Desk","showAddressBar":true,"standalone":true,"fullscreen":true,"profile":"work","icon":"{TINY_PNG}"}}"#
                ),
            )
            .await,
        )
        .await;
        assert_eq!(patched["name"], "Desk");
        assert_eq!(patched["showAddressBar"], true);
        assert_eq!(patched["standalone"], true);
        assert_eq!(patched["fullscreen"], true);
        assert_eq!(patched["icon"], TINY_PNG);
    }

    #[tokio::test]
    async fn desktop_shortcut_endpoint_writes_through_the_host() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router, stub) = window_router(dir.path());
        let auth = ("authorization", "Bearer secret");
        let created = json_body(
            call(
                &router,
                "POST",
                "/v1/shortcuts",
                &[auth],
                r#"{"name":"Office","url":"https://app.example.com"}"#,
            )
            .await,
        )
        .await;
        let id = created["id"].as_str().unwrap().to_owned();
        let path = format!("/v1/shortcuts/{id}/desktop-shortcut");
        let denied = call(&router, "POST", &path, &[], "").await;
        assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
        let ok = call(&router, "POST", &path, &[auth], "").await;
        assert_eq!(ok.status(), StatusCode::CREATED);
        let body = json_body(ok).await;
        assert_eq!(body["path"], format!("/home/user/Desktop/{id}.desktop"));
        assert_eq!(stub.shortcut_calls.lock().unwrap().len(), 1);
        let missing = call(
            &router,
            "POST",
            &format!("/v1/shortcuts/{}/desktop-shortcut", Uuid::new_v4()),
            &[auth],
            "",
        )
        .await;
        assert_eq!(
            post_code(missing).await,
            (StatusCode::NOT_FOUND, "shortcut_not_found".to_owned())
        );
        let plain_dir = tempfile::tempdir().unwrap();
        let store = Store::new(plain_dir.path().join("state.json"));
        store.load().unwrap();
        let plain = ApiServer::new("secret".into()).router(store, Arc::new(PlainOpener));
        let created = json_body(
            call(
                &plain,
                "POST",
                "/v1/shortcuts",
                &[auth],
                r#"{"name":"Office","url":"https://app.example.com"}"#,
            )
            .await,
        )
        .await;
        let path = format!(
            "/v1/shortcuts/{}/desktop-shortcut",
            created["id"].as_str().unwrap()
        );
        let unsupported = call(&plain, "POST", &path, &[auth], "").await;
        assert_eq!(
            post_code(unsupported).await,
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                "unsupported_capability".to_owned()
            )
        );
    }

    fn theme_router(dir: &std::path::Path) -> (ApiServer, Router) {
        let store = Store::new(dir.join("state.json"));
        store.load().unwrap();
        let server = ApiServer::new("secret".into());
        let router = server.router(store, Arc::new(PlainOpener));
        (server, router)
    }

    #[tokio::test]
    async fn theme_needs_a_token_and_a_grant_token_from_its_own_origin_may_use_it() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router) = theme_router(dir.path());
        seed_grant(dir.path(), "https://app.example.com", "site-token");
        for method in ["GET", "PUT", "DELETE"] {
            let denied = call(&router, method, "/v1/theme", &[], "{}").await;
            assert_eq!(denied.status(), StatusCode::UNAUTHORIZED, "{method}");
            let wrong = call(
                &router,
                method,
                "/v1/theme",
                &[("authorization", "Bearer nope")],
                "{}",
            )
            .await;
            assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED, "{method}");
        }
        let site = [
            ("authorization", "Bearer site-token"),
            ("origin", "https://app.example.com"),
            ("content-type", "application/json"),
        ];
        let put = call(
            &router,
            "PUT",
            "/v1/theme",
            &site,
            r##"{"mode":"light","tokens":{"--accent":"#123456"}}"##,
        )
        .await;
        assert_eq!(put.status(), StatusCode::OK);
        assert_eq!(
            put.headers()["access-control-allow-origin"],
            "https://app.example.com"
        );
        let other = call(
            &router,
            "GET",
            "/v1/theme",
            &[
                ("authorization", "Bearer site-token"),
                ("origin", "https://other.example.com"),
            ],
            "",
        )
        .await;
        assert_eq!(other.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn theme_defaults_then_replaces_whole_and_resets() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router) = theme_router(dir.path());
        let auth = ("authorization", "Bearer secret");
        let initial = json_body(call(&router, "GET", "/v1/theme", &[auth], "").await).await;
        assert_eq!(initial, serde_json::json!({"mode": "system", "tokens": {}}));

        let first = r##"{"mode":"dark","tokens":{"--accent":"#ff6600","--bg":"#101014"},"css":".rail{border-radius:12px}"}"##;
        let stored = json_body(call(&router, "PUT", "/v1/theme", &[auth], first).await).await;
        assert_eq!(stored["mode"], "dark");
        assert_eq!(stored["tokens"]["--bg"], "#101014");
        assert_eq!(stored["css"], ".rail{border-radius:12px}");

        // PUT replaces the whole theme: keys that are left out are cleared.
        let second = json_body(
            call(
                &router,
                "PUT",
                "/v1/theme",
                &[auth],
                r##"{"mode":"light","tokens":{"--accent":"#00aa88"}}"##,
            )
            .await,
        )
        .await;
        assert_eq!(
            second,
            serde_json::json!({"mode": "light", "tokens": {"--accent": "#00aa88"}})
        );
        let read = json_body(call(&router, "GET", "/v1/theme", &[auth], "").await).await;
        assert_eq!(read, second);

        // Blank css is stored as none.
        let blank =
            json_body(call(&router, "PUT", "/v1/theme", &[auth], r#"{"css":"  "}"#).await).await;
        assert_eq!(blank, serde_json::json!({"mode": "system", "tokens": {}}));

        call(&router, "PUT", "/v1/theme", &[auth], first).await;
        let reset = call(&router, "DELETE", "/v1/theme", &[auth], "").await;
        assert_eq!(reset.status(), StatusCode::OK);
        assert_eq!(
            json_body(reset).await,
            serde_json::json!({"mode": "system", "tokens": {}})
        );
        let after = json_body(call(&router, "GET", "/v1/theme", &[auth], "").await).await;
        assert_eq!(after, initial);
    }

    #[tokio::test]
    async fn theme_rejects_invalid_bodies_and_keeps_the_stored_one() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router) = theme_router(dir.path());
        let auth = ("authorization", "Bearer secret");
        let good = r##"{"mode":"dark","tokens":{"--accent":"#ff6600"}}"##;
        call(&router, "PUT", "/v1/theme", &[auth], good).await;
        let too_many = format!(
            r#"{{"tokens":{{{}}}}}"#,
            (0..129)
                .map(|i| format!(r#""--t{i}":"1""#))
                .collect::<Vec<_>>()
                .join(",")
        );
        let too_long_value = format!(r#"{{"tokens":{{"--a":"{}"}}}}"#, "x".repeat(201));
        let too_big_css = format!(r#"{{"css":"{}"}}"#, "a".repeat(32 * 1024 + 1));
        let bad: Vec<&str> = vec![
            "not json",
            r#"{"mode":"sepia"}"#,
            r#"{"colors":{}}"#,
            r#"{"tokens":{"--a":1}}"#,
            r#"{"tokens":{"accent":"red"}}"#,
            r#"{"tokens":{"--Accent":"red"}}"#,
            r#"{"tokens":{"--a":"red; color: blue"}}"#,
            r#"{"tokens":{"--a":"red}"}}"#,
            r#"{"tokens":{"--a":"{red"}}"#,
            r#"{"tokens":{"--a":"url(https://evil.example.com/a.png)"}}"#,
            r#"{"tokens":{"--a":"@import 'x'"}}"#,
            r#"{"tokens":{"--a":"expression(alert(1))"}}"#,
            r#"{"css":"@import url(https://evil.example.com/x.css);"}"#,
            r#"{"css":"a{background:url(https://evil.example.com/a.png)}"}"#,
            r#"{"css":"a{}</style><script>alert(1)</script>"}"#,
            &too_many,
            &too_long_value,
            &too_big_css,
        ];
        for body in bad {
            let response = call(&router, "PUT", "/v1/theme", &[auth], body).await;
            let label: String = body.chars().take(60).collect();
            assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{label}");
            assert_eq!(
                json_body(response).await["error"]["code"],
                "invalid_request"
            );
        }
        let kept = json_body(call(&router, "GET", "/v1/theme", &[auth], "").await).await;
        assert_eq!(kept["mode"], "dark");
        assert_eq!(kept["tokens"]["--accent"], "#ff6600");
    }

    #[tokio::test]
    async fn theme_accepts_the_documented_limits_exactly() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router) = theme_router(dir.path());
        let auth = ("authorization", "Bearer secret");
        let tokens: Vec<String> = (0..128)
            .map(|i| format!(r#""--t{i}":"{}""#, "x".repeat(200)))
            .collect();
        let css = "a".repeat(32 * 1024);
        let body = format!(r#"{{"tokens":{{{}}},"css":"{css}"}}"#, tokens.join(","));
        let response = call(&router, "PUT", "/v1/theme", &[auth], &body).await;
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn theme_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let auth = ("authorization", "Bearer secret");
        let body = r##"{"mode":"dark","tokens":{"--accent":"#ff6600"},"css":"a{color:red}"}"##;
        {
            let (_server, router) = theme_router(dir.path());
            let put = call(&router, "PUT", "/v1/theme", &[auth], body).await;
            assert_eq!(put.status(), StatusCode::OK);
        }
        let raw = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
        assert!(raw.contains("--accent"), "stored in the state file");
        let (_server, restarted) = theme_router(dir.path());
        let read = json_body(call(&restarted, "GET", "/v1/theme", &[auth], "").await).await;
        assert_eq!(
            read,
            serde_json::from_str::<serde_json::Value>(body).unwrap()
        );
    }

    #[tokio::test]
    async fn theme_changes_emit_an_event_and_tell_the_host() {
        let dir = tempfile::tempdir().unwrap();
        let (server, router) = theme_router(dir.path());
        let seen_by_host = Arc::new(Mutex::new(Vec::new()));
        let sink = seen_by_host.clone();
        server.set_theme_notifier(move |theme| sink.lock().unwrap().push(theme.clone()));
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/events")
                    .header(AUTHORIZATION, "Bearer secret")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let mut stream = response.into_body().into_data_stream();
        let auth = ("authorization", "Bearer secret");

        call(
            &router,
            "PUT",
            "/v1/theme",
            &[auth],
            r##"{"mode":"dark","tokens":{"--accent":"#ff6600"}}"##,
        )
        .await;
        let seen = read_events(&mut stream, 1).await;
        assert!(seen.contains("event: theme.changed"), "{seen}");
        assert!(seen.contains(r##""payload":{"mode":"dark","tokens":{"--accent":"#ff6600"}}"##));
        assert!(
            !seen.contains("panelId") && !seen.contains("profileId"),
            "{seen}"
        );

        // The shell's menu changes the mode only: tokens and css stay.
        let theme = server.set_theme_mode(ThemeMode::Light).unwrap();
        assert_eq!(theme.mode, ThemeMode::Light);
        assert_eq!(theme.tokens["--accent"], "#ff6600");
        let seen = read_events(&mut stream, 1).await;
        assert!(seen.contains(r##""payload":{"mode":"light","tokens":{"--accent":"#ff6600"}}"##));

        call(&router, "DELETE", "/v1/theme", &[auth], "").await;
        let seen = read_events(&mut stream, 1).await;
        assert!(
            seen.contains(r#""payload":{"mode":"system","tokens":{}}"#),
            "{seen}"
        );
        assert_eq!(server.reset_theme().unwrap(), Theme::default());
        assert_eq!(server.theme().unwrap(), Theme::default());

        // A rejected body changes nothing and sends nothing.
        let count = seen_by_host.lock().unwrap().len();
        call(&router, "PUT", "/v1/theme", &[auth], r#"{"mode":"sepia"}"#).await;
        assert_eq!(seen_by_host.lock().unwrap().len(), count);
        let modes: Vec<ThemeMode> = seen_by_host
            .lock()
            .unwrap()
            .iter()
            .map(|t| t.mode)
            .collect();
        assert_eq!(
            modes,
            [
                ThemeMode::Dark,
                ThemeMode::Light,
                ThemeMode::System,
                ThemeMode::System
            ]
        );
    }

    #[tokio::test]
    async fn capabilities_list_the_theme() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router) = theme_router(dir.path());
        let auth = ("authorization", "Bearer secret");
        let caps = json_body(call(&router, "GET", "/v1/capabilities", &[auth], "").await).await;
        assert_eq!(caps["features"]["theme"]["available"], true);
    }
    #[tokio::test]
    async fn manifests_validate_create_patch_and_replace_with_events_and_old_clients_in_step() {
        let dir = tempfile::tempdir().unwrap();
        let (server, router) = theme_router(dir.path());
        let changed = Arc::new(Mutex::new(Vec::new()));
        let seen = changed.clone();
        server.set_manifest_notifier(move |id| seen.lock().unwrap().push(id));
        let auth = ("authorization", "Bearer secret");

        // Grant tokens use the same model as other shortcut writes.
        seed_grant(dir.path(), "https://app.example.com", "site-token");
        let site = [
            ("authorization", "Bearer site-token"),
            ("origin", "https://app.example.com"),
        ];
        let created = call(&router, "POST", "/v1/shortcuts", &site, r#"{"manifest":{"name":"Acme","url":"https://acme.example.com","isolated":true,"display":{"autoHideHeader":true}}}"#).await;
        assert_eq!(created.status(), StatusCode::CREATED);
        let created = json_body(created).await;
        let id = created["id"].as_str().unwrap().to_owned();
        assert_eq!(created["manifest"]["profile"], "app-acme");
        assert_eq!(created["standalone"], false);
        assert_eq!(changed.lock().unwrap().len(), 1);

        // The classic fields and the manifest agree, and an old-style PATCH shows in the manifest.
        let path = format!("/v1/shortcuts/{id}/manifest");
        call(
            &router,
            "PATCH",
            &format!("/v1/shortcuts/{id}"),
            &[auth],
            r#"{"showAddressBar":true,"name":"Acme 2"}"#,
        )
        .await;
        let read = json_body(call(&router, "GET", &path, &[auth], "").await).await;
        assert_eq!(read["name"], "Acme 2");
        assert_eq!(read["display"]["addressBar"], true);
        assert_eq!(read["display"]["autoHideHeader"], true);

        // Merge patch keeps the rest; null removes a key; the classic fields follow.
        let patched = json_body(
            call(
                &router,
                "PATCH",
                &path,
                &[auth],
                r#"{"description":"Mail","display":{"addressBar":false},"x-future":{"k":1}}"#,
            )
            .await,
        )
        .await;
        assert_eq!(patched["description"], "Mail");
        assert_eq!(patched["x-future"]["k"], 1);
        let list = json_body(call(&router, "GET", "/v1/shortcuts", &[auth], "").await).await;
        assert_eq!(list[0]["showAddressBar"], false);
        assert_eq!(list[0]["manifest"]["description"], "Mail");
        let cleared =
            json_body(call(&router, "PATCH", &path, &[auth], r#"{"description":null}"#).await)
                .await;
        assert!(cleared.get("description").is_none());

        // A rejected change reports pointers and changes nothing.
        let before = call(&router, "GET", &path, &[auth], "").await;
        let before = json_body(before).await;
        let bad = call(&router, "PUT", &path, &[auth], r#"{"name":"Acme","url":"https://acme.example.com","shortcuts":[{"key":"Ctrl+R","action":"nope"}],"window":{"width":5}}"#).await;
        assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
        let bad = json_body(bad).await;
        assert_eq!(bad["error"]["code"], "invalid_manifest");
        let pointers: Vec<_> = bad["error"]["details"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["pointer"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(pointers, ["/shortcuts/0/action", "/window/width"]);
        assert_eq!(
            json_body(call(&router, "GET", &path, &[auth], "").await).await,
            before
        );
        let missing_profile = call(
            &router,
            "PUT",
            &path,
            &[auth],
            r#"{"name":"Acme","url":"https://acme.example.com","profile":"nope"}"#,
        )
        .await;
        assert_eq!(missing_profile.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            call(&router, "PATCH", &path, &[auth], "[1]").await.status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            call(
                &router,
                "POST",
                "/v1/shortcuts",
                &[auth],
                r#"{"manifest":{"name":"a","url":"https://a.example.com"},"name":"b"}"#
            )
            .await
            .status(),
            StatusCode::BAD_REQUEST
        );
        for method in ["GET", "PUT", "PATCH"] {
            assert_eq!(
                call(&router, method, &path, &[], "{}").await.status(),
                StatusCode::UNAUTHORIZED,
                "{method}"
            );
        }
        assert_eq!(
            server.manifest(Uuid::parse_str(&id).unwrap()).unwrap()["name"],
            "Acme 2"
        );
    }

    #[tokio::test]
    async fn templates_list_and_create_and_a_dry_run_never_stores() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router) = theme_router(dir.path());
        let auth = ("authorization", "Bearer secret");
        let listed = json_body(call(&router, "GET", "/v1/templates", &[auth], "").await).await;
        let ids: Vec<_> = listed["templates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["id"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(ids, ["web-app", "wick-workspace", "kiosk", "chat-app"]);
        let report = json_body(
            call(
                &router,
                "POST",
                "/v1/manifests/validate",
                &[auth],
                r#"{"name":"a","url":"https://a.example.com"}"#,
            )
            .await,
        )
        .await;
        assert_eq!(report["valid"], true);
        assert_eq!(
            call(
                &router,
                "POST",
                "/v1/manifests/validate",
                &[auth],
                "not json"
            )
            .await
            .status(),
            StatusCode::BAD_REQUEST
        );
        assert!(
            json_body(call(&router, "GET", "/v1/shortcuts", &[auth], "").await)
                .await
                .as_array()
                .unwrap()
                .is_empty()
        );
        let made = call(&router, "POST", "/v1/shortcuts/from-template", &[auth], r#"{"templateId":"chat-app","overrides":{"name":"Team chat","url":"https://chat.example.com"}}"#).await;
        assert_eq!(made.status(), StatusCode::CREATED);
        let made = json_body(made).await;
        assert_eq!(made["manifest"]["window"]["closeToTray"], true);
        assert_eq!(made["manifest"]["extensions"]["unreadBadge"], true);
        let caps = json_body(call(&router, "GET", "/v1/capabilities", &[auth], "").await).await;
        assert_eq!(caps["features"]["manifest"]["available"], true);
    }

    #[tokio::test]
    async fn the_manifest_schema_is_served_and_describes_every_field() {
        let dir = tempfile::tempdir().unwrap();
        let (_server, router) = theme_router(dir.path());
        let auth = ("authorization", "Bearer secret");
        assert_eq!(
            call(&router, "GET", "/v1/manifest/schema", &[], "")
                .await
                .status(),
            StatusCode::UNAUTHORIZED
        );
        let schema =
            json_body(call(&router, "GET", "/v1/manifest/schema", &[auth], "").await).await;
        assert_eq!(schema["title"], "DockPanda app manifest");
        assert_eq!(
            schema["properties"]["display"]["properties"]["autoHideSidebar"]["x-widget"],
            "toggle"
        );
    }

    #[tokio::test]
    async fn apps_hold_several_profiles_and_open_with_a_chosen_one() {
        let auth = ("authorization", "Bearer secret");
        let (router, _dir) = native_router().await;
        let created = call(
            &router,
            "POST",
            "/v1/shortcuts",
            &[auth],
            r#"{"name":"Acme Mail","url":"https://mail.example.com"}"#,
        )
        .await;
        assert_eq!(created.status(), StatusCode::CREATED);
        let shortcut = json_of(created).await;
        let id = shortcut["id"].as_str().unwrap().to_owned();
        assert_eq!(shortcut["profileIds"].as_array().unwrap().len(), 1);

        let added = call(
            &router,
            "POST",
            &format!("/v1/shortcuts/{id}/profiles"),
            &[auth],
            r#"{"name":"work"}"#,
        )
        .await;
        assert_eq!(added.status(), StatusCode::CREATED);
        let after = json_of(added).await;
        assert_eq!(after["profileIds"].as_array().unwrap().len(), 2);
        assert_eq!(
            after["profileId"], shortcut["profileId"],
            "the default does not move"
        );
        let work_id = after["profileIds"][1].as_str().unwrap().to_owned();

        let default_open = json_of(
            call(
                &router,
                "POST",
                &format!("/v1/shortcuts/{id}/open"),
                &[auth],
                "",
            )
            .await,
        )
        .await;
        assert_eq!(default_open["profile"], "default");
        let work_open = call(
            &router,
            "POST",
            &format!("/v1/shortcuts/{id}/open"),
            &[auth],
            r#"{"profile":"work"}"#,
        )
        .await;
        assert_eq!(work_open.status(), StatusCode::OK);
        assert_eq!(json_of(work_open).await["profile"], "work");
        let again = json_of(call(&router, "GET", "/v1/shortcuts", &[auth], "").await).await;
        assert_eq!(
            again[0]["profileId"], shortcut["profileId"],
            "opening never changes the default"
        );

        // A profile the app does not hold is refused; an unknown one is not found.
        call(
            &router,
            "POST",
            "/v1/profiles",
            &[auth],
            r#"{"name":"other"}"#,
        )
        .await;
        let refused = call(
            &router,
            "POST",
            &format!("/v1/shortcuts/{id}/open"),
            &[auth],
            r#"{"profile":"other"}"#,
        )
        .await;
        assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            json_of(refused).await["error"]["code"],
            "profile_not_in_app"
        );
        let unknown = call(
            &router,
            "POST",
            &format!("/v1/shortcuts/{id}/open"),
            &[auth],
            r#"{"profile":"zzz"}"#,
        )
        .await;
        assert_eq!(unknown.status(), StatusCode::NOT_FOUND);

        // Attach an existing profile, then remove one; the last one cannot go.
        let attached = call(
            &router,
            "POST",
            &format!("/v1/shortcuts/{id}/profiles"),
            &[auth],
            r#"{"profile":"other"}"#,
        )
        .await;
        assert_eq!(
            json_of(attached).await["profileIds"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        let both = call(
            &router,
            "POST",
            &format!("/v1/shortcuts/{id}/profiles"),
            &[auth],
            r#"{"name":"a","profile":"b"}"#,
        )
        .await;
        assert_eq!(both.status(), StatusCode::BAD_REQUEST);
        let removed = call(
            &router,
            "DELETE",
            &format!("/v1/shortcuts/{id}/profiles/{work_id}"),
            &[auth],
            "",
        )
        .await;
        assert_eq!(removed.status(), StatusCode::OK);
        assert_eq!(
            json_of(removed).await["profileIds"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let again = call(
            &router,
            "DELETE",
            &format!("/v1/shortcuts/{id}/profiles/{work_id}"),
            &[auth],
            "",
        )
        .await;
        assert_eq!(again.status(), StatusCode::NOT_FOUND);
        let state = json_of(call(&router, "GET", "/v1/shortcuts", &[auth], "").await).await;
        let ids: Vec<String> = state[0]["profileIds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        for pid in &ids[..1] {
            let last = call(
                &router,
                "DELETE",
                &format!("/v1/shortcuts/{id}/profiles/{}", ids[1]),
                &[auth],
                "",
            )
            .await;
            assert_eq!(last.status(), StatusCode::OK);
            let blocked = call(
                &router,
                "DELETE",
                &format!("/v1/shortcuts/{id}/profiles/{pid}"),
                &[auth],
                "",
            )
            .await;
            assert_eq!(blocked.status(), StatusCode::CONFLICT);
            assert_eq!(json_of(blocked).await["error"]["code"], "last_app_profile");
        }
        let unauth = call(
            &router,
            "POST",
            &format!("/v1/shortcuts/{id}/profiles"),
            &[],
            r#"{"name":"x"}"#,
        )
        .await;
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);
    }
}
