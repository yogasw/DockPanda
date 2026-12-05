//! Control of the launcher's own window (`/v1/window`, `/v1/settings`) and the
//! OS shortcut of a saved app. The desktop host performs the native work; a
//! backend without a window answers `unsupported_capability`.

use super::{authorized, error, lock_and_load, store_error, ApiState};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use dockpanda_core::{DomainError, Settings};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WindowSize {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WindowPosition {
    pub x: f64,
    pub y: f64,
}

/// The main window as the host sees it. Sizes and positions are logical
/// pixels (the same unit `PUT /v1/window/size` and `/position` take).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowState {
    pub fullscreen: bool,
    pub maximized: bool,
    pub minimized: bool,
    pub visible: bool,
    pub focused: bool,
    pub always_on_top: bool,
    pub size: WindowSize,
    pub position: WindowPosition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowAction {
    Minimize,
    Maximize,
    Unmaximize,
    Restore,
    Hide,
    Show,
    Focus,
    Close,
    Quit,
}

#[derive(Deserialize)]
struct ActionRequest {
    action: WindowAction,
}

#[derive(Deserialize)]
struct AlwaysOnTopRequest {
    enabled: bool,
}

/// The largest window dimension or coordinate accepted, in logical pixels.
const MAX_EXTENT: f64 = 32_768.0;

fn window_rejection(state: &ApiState, headers: &HeaderMap) -> Option<Response> {
    if !authorized(headers, state) {
        return Some(error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "A valid local bearer token is required",
        ));
    }
    (!state.opener.supports_window_control()).then(|| {
        error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "unsupported_capability",
            "Window control is unavailable on this backend",
        )
    })
}

fn invalid(message: &'static str) -> Response {
    error(StatusCode::BAD_REQUEST, "invalid_request", message)
}

fn window_result(state: &ApiState, result: Result<WindowState, String>) -> Response {
    match result {
        Ok(window) => {
            state.events.window_state(&window);
            Json(window).into_response()
        }
        Err(message) => error(StatusCode::INTERNAL_SERVER_ERROR, "window_failed", message),
    }
}

pub async fn get_window(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    if let Some(response) = window_rejection(&state, &headers) {
        return response;
    }
    match state.opener.window_state() {
        Ok(window) => Json(window).into_response(),
        Err(message) => error(StatusCode::INTERNAL_SERVER_ERROR, "window_failed", message),
    }
}

pub async fn window_action(
    State(state): State<ApiState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Some(response) = window_rejection(&state, &headers) {
        return response;
    }
    let Ok(request) = serde_json::from_slice::<ActionRequest>(&body) else {
        return invalid(
            "action must be one of minimize, maximize, unmaximize, restore, hide, show, focus, close, quit",
        );
    };
    let result = state.opener.window_action(request.action);
    window_result(&state, result)
}

pub async fn set_always_on_top(
    State(state): State<ApiState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Some(response) = window_rejection(&state, &headers) {
        return response;
    }
    let Ok(request) = serde_json::from_slice::<AlwaysOnTopRequest>(&body) else {
        return invalid("Always on top requires an enabled boolean");
    };
    let result = state.opener.set_always_on_top(request.enabled);
    window_result(&state, result)
}

pub async fn set_size(State(state): State<ApiState>, headers: HeaderMap, body: Bytes) -> Response {
    if let Some(response) = window_rejection(&state, &headers) {
        return response;
    }
    let Ok(size) = serde_json::from_slice::<WindowSize>(&body) else {
        return invalid("Size requires numeric width and height");
    };
    let valid = |value: f64| value.is_finite() && (1.0..=MAX_EXTENT).contains(&value);
    if !valid(size.width) || !valid(size.height) {
        return invalid("width and height must be between 1 and 32768");
    }
    let result = state.opener.set_window_size(size);
    window_result(&state, result)
}

pub async fn set_position(
    State(state): State<ApiState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Some(response) = window_rejection(&state, &headers) {
        return response;
    }
    let Ok(position) = serde_json::from_slice::<WindowPosition>(&body) else {
        return invalid("Position requires numeric x and y");
    };
    let valid = |value: f64| value.is_finite() && value.abs() <= MAX_EXTENT;
    if !valid(position.x) || !valid(position.y) {
        return invalid("x and y must be within 32768 of the origin");
    }
    let result = state.opener.set_window_position(position);
    window_result(&state, result)
}

/// A partial update: absent keys keep their value.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SettingsUpdate {
    close_to_tray: Option<bool>,
    start_minimized: Option<bool>,
}

pub async fn get_settings(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    if let Some(response) = window_rejection(&state, &headers) {
        return response;
    }
    match lock_and_load(&state.store) {
        Ok(store) => Json(store.settings).into_response(),
        Err(e) => store_error(e),
    }
}

pub async fn put_settings(
    State(state): State<ApiState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Some(response) = window_rejection(&state, &headers) {
        return response;
    }
    let Ok(update) = serde_json::from_slice::<SettingsUpdate>(&body) else {
        return invalid("Settings accept the boolean keys closeToTray and startMinimized");
    };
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
    let settings = Settings {
        close_to_tray: update.close_to_tray.unwrap_or(data.settings.close_to_tray),
        start_minimized: update
            .start_minimized
            .unwrap_or(data.settings.start_minimized),
        // Only the shell's own menu changes the title bar; the API leaves it alone.
        system_title_bar: data.settings.system_title_bar,
    };
    data.settings = settings;
    if let Err(e) = store.save(&data) {
        return store_error(e);
    }
    Json(settings).into_response()
}

#[derive(Serialize)]
struct DesktopShortcut {
    path: String,
}

/// `POST /v1/shortcuts/{id}/desktop-shortcut`: writes the OS shortcut that
/// launches the saved app and answers with where it was written.
pub async fn create_desktop_shortcut(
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
    let known = match lock_and_load(&state.store) {
        Ok(data) => data.shortcuts.contains_key(&id),
        Err(e) => return store_error(e),
    };
    if !known {
        return error(
            StatusCode::NOT_FOUND,
            "shortcut_not_found",
            DomainError::ShortcutNotFound.to_string(),
        );
    }
    match state.opener.create_desktop_shortcut(id) {
        Ok(path) => (StatusCode::CREATED, Json(DesktopShortcut { path })).into_response(),
        Err(message) if message == "desktop_shortcut_unsupported" => error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "unsupported_capability",
            "Desktop shortcuts are unavailable on this backend",
        ),
        Err(message) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "desktop_shortcut_failed",
            message,
        ),
    }
}
