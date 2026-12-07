use super::{error, lock_and_load, store_error, ApiState};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use dockpanda_core::{validate_web_url, DomainError};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelKind {
    /// A page in a launcher webview.
    Web,
    /// A desktop app's window embedded in the launcher.
    Native,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelDescriptor {
    pub panel_id: String,
    pub kind: PanelKind,
    /// The embedded app window (native panels only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_window: Option<String>,
    /// Empty for native panels.
    pub url: String,
    pub profile_id: Uuid,
    pub profile: String,
    pub visible: bool,
    /// The page's document title; empty until the page reports one.
    pub title: String,
}

/// Where a new panel goes, in logical pixels inside the launcher window (the
/// same space as [`PanelLayoutItem`]). Geometry is all or nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PanelPlacement {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub visible: Option<bool>,
}

impl PanelPlacement {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn geometry(&self) -> Option<(f64, f64, f64, f64)> {
        Some((self.x?, self.y?, self.width?, self.height?))
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        let parts = [self.x, self.y, self.width, self.height];
        let given = parts.iter().filter(|part| part.is_some()).count();
        if given == 0 {
            return Ok(());
        }
        let Some((x, y, width, height)) = self.geometry() else {
            return Err("x, y, width and height must be given together");
        };
        if ![x, y, width, height].into_iter().all(f64::is_finite)
            || x < 0.0
            || y < 0.0
            || width <= 0.0
            || height <= 0.0
            || x + width > 16_384.0
            || y + height > 16_384.0
        {
            return Err("Panel geometry is out of range");
        }
        Ok(())
    }
}

/// Colour scheme of a panel's header.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChromeTheme {
    /// Follows the page's `prefers-color-scheme`.
    #[default]
    Auto,
    Light,
    Dark,
}

/// A button the opener adds to a panel's header. A click is reported as a `chrome.button` event.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ChromeButton {
    pub id: String,
    #[serde(default)]
    pub label: String,
    /// A built-in icon name (`back`, `forward`, `reload`, `close`, `menu`, `pin`, `settings`, `plus`) or a short glyph.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// The window header Panda draws natively inside a page panel's own webview, so header and content are one
/// component and move together.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PanelChrome {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default)]
    pub buttons: Vec<ChromeButton>,
    #[serde(default)]
    pub theme: ChromeTheme,
    /// JavaScript the opener injects into the header (it runs in the header's isolated root, with `header`
    /// as the root element and `emit(id)` to report a click). A `<style>` element is the way to add CSS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
}

pub const MAX_CHROME_BUTTONS: usize = 16;
pub const MAX_CHROME_TITLE: usize = 200;
pub const MAX_CHROME_TEXT: usize = 64;
pub const MAX_CHROME_SCRIPT: usize = 64 * 1024;

impl PanelChrome {
    pub fn validate(&self) -> Result<(), &'static str> {
        let plain = |text: &str, max: usize| {
            text.chars().count() <= max && !text.chars().any(char::is_control)
        };
        if self
            .title
            .as_deref()
            .is_some_and(|title| !plain(title, MAX_CHROME_TITLE))
        {
            return Err("chrome title is too long or has control characters");
        }
        if self.buttons.len() > MAX_CHROME_BUTTONS {
            return Err("chrome has too many buttons");
        }
        let mut ids = std::collections::HashSet::new();
        for button in &self.buttons {
            if button.id.is_empty() || !plain(&button.id, MAX_CHROME_TEXT) {
                return Err("chrome button ids must be 1 to 64 characters");
            }
            if !ids.insert(button.id.as_str()) {
                return Err("chrome button ids must be unique");
            }
            let icon = button.icon.as_deref().unwrap_or_default();
            if !plain(&button.label, MAX_CHROME_TEXT) || !plain(icon, MAX_CHROME_TEXT) {
                return Err("chrome button label and icon are too long");
            }
            if button.label.is_empty() && icon.is_empty() {
                return Err("a chrome button needs a label or an icon");
            }
        }
        if self
            .script
            .as_deref()
            .is_some_and(|script| script.len() > MAX_CHROME_SCRIPT)
        {
            return Err("chrome script is too large");
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelLayoutItem {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub z: i32,
    pub visible: bool,
    /// Page zoom of the panel (1 is 100 %), for a dashboard that scales a panel together
    /// with its own window so the page keeps its layout. Absent leaves the zoom alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<f64>,
}

/// Smallest and largest page zoom a layout may ask for (the range WebView2 accepts).
pub const MIN_PANEL_ZOOM: f64 = 0.25;
pub const MAX_PANEL_ZOOM: f64 = 5.0;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PanelLayout {
    pub revision: u64,
    pub items: Vec<PanelLayoutItem>,
}

impl PanelLayout {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.items.len() > 128 {
            return Err("layout_invalid:too_many_items");
        }
        let mut ids = std::collections::HashSet::new();
        for item in &self.items {
            if item.id.is_empty() || !ids.insert(&item.id) {
                return Err("layout_invalid:duplicate_or_empty_id");
            }
            if ![item.x, item.y, item.width, item.height]
                .into_iter()
                .all(f64::is_finite)
                || item.x < 0.0
                || item.y < 0.0
                || item.width <= 0.0
                || item.height <= 0.0
                || item.x + item.width > 16_384.0
                || item.y + item.height > 16_384.0
            {
                return Err("layout_invalid:geometry_out_of_range");
            }
            if item
                .zoom
                .is_some_and(|zoom| !(MIN_PANEL_ZOOM..=MAX_PANEL_ZOOM).contains(&zoom))
            {
                return Err("layout_invalid:zoom_out_of_range");
            }
        }
        // Visible panels may overlap only when their `z` differ: the higher z
        // is drawn on top. Equal z on overlapping panels stays an error.
        for (index, a) in self.items.iter().enumerate() {
            for b in self.items.iter().skip(index + 1) {
                if a.visible
                    && b.visible
                    && a.z == b.z
                    && a.x < b.x + b.width
                    && a.x + a.width > b.x
                    && a.y < b.y + b.height
                    && a.y + a.height > b.y
                {
                    return Err("layout_overlap_unsupported");
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PanelAction {
    Focus,
    Hide,
    Show,
    Maximize,
    /// Hides the panel and stops what its page is doing (WebView2 suspends it; elsewhere media is paused).
    Freeze,
    /// Shows a frozen panel again.
    Unfreeze,
    Close,
    Back,
    Forward,
    Reload,
    Stop,
    Navigate,
}

#[derive(Deserialize)]
pub struct ActionRequest {
    action: PanelAction,
    /// Required by `navigate`, ignored by every other action.
    url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PanelRequest {
    target: Option<Target>,
    /// Embeds this window from `GET /v1/apps/{id}/windows` (Windows only).
    native_window: Option<String>,
    profile: Option<String>,
    slot_id: Option<String>,
    x: Option<f64>,
    y: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
    visible: Option<bool>,
    /// A header Panda draws inside the panel (page panels only).
    chrome: Option<PanelChrome>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Target {
    Web {
        url: String,
    },
    Native {
        #[serde(rename = "nativeWindow", default)]
        native_window: Option<String>,
    },
}

/// Longest native window id accepted (they are decimal handles).
const MAX_NATIVE_ID: usize = 64;

pub async fn open_panel(State(state): State<ApiState>, body: Bytes) -> Response {
    if let Some(response) = panel_management_rejection(&state) {
        return response;
    }
    let request: PanelRequest = match serde_json::from_slice(&body) {
        Ok(request) => request,
        Err(_) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "Invalid panel request",
            )
        }
    };
    if request.slot_id.is_some() {
        return unsupported("Dashboard slots are unavailable");
    }
    let (url, native_window) = match (request.target, request.native_window) {
        (Some(Target::Web { .. }), Some(_)) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "Give either a web target or a nativeWindow, not both",
            )
        }
        (Some(Target::Web { url }), None) => (Some(url), None),
        (Some(Target::Native { native_window }), top) => (None, top.or(native_window)),
        (None, Some(window)) => (None, Some(window)),
        (None, None) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "A panel needs a web target or a nativeWindow",
            )
        }
    };
    let placement = PanelPlacement {
        x: request.x,
        y: request.y,
        width: request.width,
        height: request.height,
        visible: request.visible,
    };
    if let Err(message) = placement.validate() {
        return error(StatusCode::BAD_REQUEST, "invalid_geometry", message);
    }
    if let Some(chrome) = &request.chrome {
        if url.is_none() {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "chrome applies to page panels, not to nativeWindow panels",
            );
        }
        if let Err(message) = chrome.validate() {
            return error(StatusCode::BAD_REQUEST, "invalid_chrome", message);
        }
    }
    let Some(url) = url else {
        return open_native_panel(&state, native_window, &placement);
    };
    let url = match validate_web_url(&url) {
        Ok(url) => url,
        Err(_) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_url",
                "URL must use HTTP or HTTPS",
            )
        }
    };
    let data = match lock_and_load(&state.store) {
        Ok(data) => data,
        Err(e) => return store_error(e),
    };
    let profile = match data.resolve_profile(request.profile.as_deref()) {
        Ok(profile) => profile,
        Err(DomainError::ProfileNotFound) => {
            return error(
                StatusCode::NOT_FOUND,
                "profile_not_found",
                "The requested profile does not exist",
            );
        }
        Err(e) => return error(StatusCode::BAD_REQUEST, "invalid_request", e.to_string()),
    };
    match state.opener.open_panel(
        url.as_str(),
        profile.id,
        &profile.name,
        &placement,
        request.chrome.as_ref(),
    ) {
        Ok(panel_id) => {
            state.events.opened(&panel_id, profile.id);
            (
                StatusCode::CREATED,
                Json(PanelDescriptor {
                    panel_id,
                    kind: PanelKind::Web,
                    native_window: None,
                    url: url.into(),
                    profile_id: profile.id,
                    profile: profile.name.clone(),
                    visible: placement.visible.unwrap_or(true),
                    title: String::new(),
                }),
            )
                .into_response()
        }
        Err(message) if message == "panel_placement_unsupported" => {
            unsupported("Placing a panel is unavailable on this backend")
        }
        Err(message) if message == "panel_chrome_unsupported" => {
            unsupported("Panel chrome is unavailable on this backend")
        }
        Err(message) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "panel_open_failed",
            message,
        ),
    }
}

/// `POST /v1/panels` with a `nativeWindow`: embeds an app window.
fn open_native_panel(
    state: &ApiState,
    native_window: Option<String>,
    placement: &PanelPlacement,
) -> Response {
    if let Some(reason) = state.opener.native_unavailable_reason() {
        return unsupported(reason);
    }
    let window = native_window.unwrap_or_default();
    if window.trim().is_empty()
        || window.len() > MAX_NATIVE_ID
        || window.chars().any(char::is_control)
    {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "nativeWindow must be a window id from GET /v1/apps/{id}/windows",
        );
    }
    match state.opener.open_native_panel(&window, placement) {
        Ok(panel) => {
            state.events.opened(&panel.panel_id, panel.profile_id);
            (StatusCode::CREATED, Json(panel)).into_response()
        }
        Err(message) => native_error(&message, "panel_open_failed"),
    }
}

/// Maps the host's native-window error strings to stable API answers.
pub(crate) fn native_error(message: &str, fallback_code: &'static str) -> Response {
    match message {
        "native_window_not_found" => error(
            StatusCode::NOT_FOUND,
            "native_window_not_found",
            "The window is gone or cannot be embedded; list windows again",
        ),
        "native_window_already_embedded" => error(
            StatusCode::CONFLICT,
            "native_window_already_embedded",
            "The window is already shown in a panel",
        ),
        "app_not_found" => error(
            StatusCode::NOT_FOUND,
            "app_not_found",
            "The app is not running or has no window to embed",
        ),
        other => error(StatusCode::INTERNAL_SERVER_ERROR, fallback_code, other),
    }
}

/// `GET /v1/apps`: running apps with embeddable windows.
pub async fn list_apps(State(state): State<ApiState>) -> Response {
    if let Some(reason) = state.opener.native_unavailable_reason() {
        return unsupported(reason);
    }
    match state.opener.list_native_apps() {
        Ok(apps) => Json(apps).into_response(),
        Err(message) => native_error(&message, "app_list_failed"),
    }
}

/// `GET /v1/apps/{id}/windows`: the windows of one running app.
pub async fn list_app_windows(State(state): State<ApiState>, Path(id): Path<String>) -> Response {
    if let Some(reason) = state.opener.native_unavailable_reason() {
        return unsupported(reason);
    }
    match state.opener.list_native_windows(&id) {
        Ok(windows) => Json(windows).into_response(),
        Err(message) => native_error(&message, "window_list_failed"),
    }
}

pub async fn list_panels(State(state): State<ApiState>) -> Response {
    if let Some(response) = panel_management_rejection(&state) {
        return response;
    }
    match state.opener.list_panels() {
        Ok(panels) => Json(panels).into_response(),
        Err(message) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "panel_list_failed",
            message,
        ),
    }
}

pub async fn get_layout(State(state): State<ApiState>) -> Response {
    if !state.opener.supports_panel_layout() {
        return unsupported("Panel layout is unavailable on this backend");
    }
    match state.opener.get_layout() {
        Ok(layout) => Json(layout).into_response(),
        Err(message) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "layout_read_failed",
            message,
        ),
    }
}

pub async fn set_layout(State(state): State<ApiState>, body: Bytes) -> Response {
    if !state.opener.supports_panel_layout() {
        return unsupported("Panel layout is unavailable on this backend");
    }
    let layout: PanelLayout = match serde_json::from_slice(&body) {
        Ok(layout) => layout,
        Err(_) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "Invalid panel layout",
            )
        }
    };
    if let Err(code) = layout.validate() {
        let (status, message) = match code {
            "layout_overlap_unsupported" => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "Overlapping visible panels need different z values",
            ),
            _ => (StatusCode::BAD_REQUEST, "Invalid panel layout geometry"),
        };
        let stable_code = if code == "layout_overlap_unsupported" {
            code
        } else {
            "layout_invalid"
        };
        return error(status, stable_code, message);
    }
    match state.opener.set_layout(layout) {
        Ok(layout) => Json(layout).into_response(),
        Err(message) if message == "layout_revision_conflict" => error(
            StatusCode::CONFLICT,
            "revision_conflict",
            "The panel layout revision is stale",
        ),
        Err(message) if message == "panel_not_found" => error(
            StatusCode::NOT_FOUND,
            "panel_not_found",
            "A panel in the layout does not exist",
        ),
        Err(message) if message == "layout_overlap_unsupported" => {
            unsupported("Overlapping visible panels are not supported by this backend")
        }
        Err(message) if message.starts_with("layout_invalid:") => error(
            StatusCode::BAD_REQUEST,
            "invalid_layout",
            "The panel layout does not match the current workspace",
        ),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "layout_apply_failed",
            "The panel layout could not be applied",
        ),
    }
}

pub async fn panel_action(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    if let Some(response) = panel_management_rejection(&state) {
        return response;
    }
    let action: ActionRequest = match serde_json::from_slice(&body) {
        Ok(action) => action,
        Err(_) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "Unknown panel action",
            )
        }
    };
    let result = if action.action == PanelAction::Navigate {
        let Some(url) = action.url.as_deref() else {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "The navigate action requires a url",
            );
        };
        match validate_web_url(url) {
            Ok(url) => state.opener.panel_navigate(&id, url.as_str()),
            Err(_) => {
                return error(
                    StatusCode::BAD_REQUEST,
                    "invalid_url",
                    "URL must use HTTP or HTTPS",
                )
            }
        }
    } else {
        state.opener.panel_action(&id, action.action)
    };
    match result {
        Ok(panel) => {
            state
                .events
                .action(&panel.panel_id, panel.profile_id, action.action);
            Json(panel).into_response()
        }
        Err(message) if message == "panel_not_found" => error(
            StatusCode::NOT_FOUND,
            "panel_not_found",
            "The requested panel does not exist",
        ),
        Err(message) if message == "panel_action_unsupported" => {
            unsupported("This action does not apply to this kind of panel")
        }
        Err(message) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "panel_action_failed",
            message,
        ),
    }
}

/// `POST /v1/panels/gesture/begin`: the page is about to pan or zoom its canvas. Idempotent.
pub async fn begin_gesture(State(state): State<ApiState>) -> Response {
    if let Some(response) = gesture_rejection(&state) {
        return response;
    }
    match state.opener.begin_gesture() {
        Ok(gesture) => {
            state.events.gesture(gesture.active, "begin");
            Json(gesture).into_response()
        }
        Err(message) => error(StatusCode::INTERNAL_SERVER_ERROR, "gesture_failed", message),
    }
}

/// `POST /v1/panels/gesture/end`: the real webviews come back at the final rectangles. Idempotent.
pub async fn end_gesture(State(state): State<ApiState>) -> Response {
    if let Some(response) = gesture_rejection(&state) {
        return response;
    }
    match state.opener.end_gesture() {
        Ok(gesture) => {
            state.events.gesture(gesture.active, "end");
            Json(gesture).into_response()
        }
        Err(message) => error(StatusCode::INTERNAL_SERVER_ERROR, "gesture_failed", message),
    }
}

fn gesture_rejection(state: &ApiState) -> Option<Response> {
    (!state.opener.supports_panel_gesture())
        .then(|| unsupported("Panel gestures are unavailable on this backend"))
}

#[derive(Deserialize, Serialize)]
struct FullscreenSettings {
    enabled: bool,
}

pub async fn set_fullscreen(State(state): State<ApiState>, body: Bytes) -> Response {
    if let Some(response) = panel_management_rejection(&state) {
        return response;
    }
    let settings: FullscreenSettings = match serde_json::from_slice(&body) {
        Ok(settings) => settings,
        Err(_) => {
            return error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "Fullscreen requires an enabled boolean",
            )
        }
    };
    match state.opener.set_fullscreen(settings.enabled) {
        Ok(enabled) => {
            state.events.fullscreen(enabled);
            Json(FullscreenSettings { enabled }).into_response()
        }
        Err(message) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "fullscreen_failed",
            message,
        ),
    }
}

pub async fn unsupported_operation(State(_state): State<ApiState>) -> Response {
    unsupported("This backend capability is unavailable")
}

fn panel_management_rejection(state: &ApiState) -> Option<Response> {
    (!state.opener.supports_panel_management())
        .then(|| unsupported("Panel management is unavailable on this backend"))
}

fn unsupported(message: &'static str) -> Response {
    error(
        StatusCode::UNPROCESSABLE_ENTITY,
        "unsupported_capability",
        message,
    )
}

#[cfg(test)]
mod action_tests {
    use super::*;

    #[test]
    fn freeze_and_unfreeze_are_panel_actions() {
        let freeze: ActionRequest = serde_json::from_str(r#"{"action":"freeze"}"#).unwrap();
        assert_eq!(freeze.action, PanelAction::Freeze);
        let thaw: ActionRequest = serde_json::from_str(r#"{"action":"unfreeze"}"#).unwrap();
        assert_eq!(thaw.action, PanelAction::Unfreeze);
        assert!(serde_json::from_str::<ActionRequest>(r#"{"action":"suspend"}"#).is_err());
    }

    #[test]
    fn chrome_parses_with_defaults_and_refuses_unknown_fields() {
        let chrome: PanelChrome = serde_json::from_str(
            r#"{"title":"Notes","buttons":[{"id":"add","label":"Add","icon":"plus"},{"id":"x","icon":"close"}],"theme":"dark","script":"emit('x')"}"#,
        )
        .unwrap();
        assert_eq!(chrome.theme, ChromeTheme::Dark);
        assert_eq!(chrome.buttons[1].label, "");
        assert_eq!(chrome.validate(), Ok(()));
        let empty: PanelChrome = serde_json::from_str("{}").unwrap();
        assert_eq!(empty.theme, ChromeTheme::Auto);
        assert!(empty.buttons.is_empty() && empty.title.is_none() && empty.script.is_none());
        assert_eq!(empty.validate(), Ok(()));
        assert!(serde_json::from_str::<PanelChrome>(r#"{"color":"red"}"#).is_err());
        assert!(serde_json::from_str::<PanelChrome>(r#"{"theme":"sepia"}"#).is_err());
        assert!(serde_json::from_str::<PanelChrome>(r#"{"buttons":[{"id":"a","x":1}]}"#).is_err());
    }

    #[test]
    fn chrome_validation_bounds_every_field() {
        let button = |id: &str, label: &str, icon: Option<&str>| ChromeButton {
            id: id.into(),
            label: label.into(),
            icon: icon.map(str::to_owned),
        };
        let with_buttons = |buttons| PanelChrome {
            buttons,
            ..PanelChrome::default()
        };
        assert!(with_buttons(vec![button("", "A", None)])
            .validate()
            .is_err());
        assert!(with_buttons(vec![button("a", "", None)])
            .validate()
            .is_err());
        assert!(
            with_buttons(vec![button("a", "A", None), button("a", "B", None)])
                .validate()
                .is_err()
        );
        assert!(with_buttons(vec![button("a", "bad\nlabel", None)])
            .validate()
            .is_err());
        assert!(with_buttons(vec![button("a", &"x".repeat(65), None)])
            .validate()
            .is_err());
        let many = (0..=MAX_CHROME_BUTTONS)
            .map(|i| button(&format!("b{i}"), "B", None))
            .collect();
        assert!(with_buttons(many).validate().is_err());
        let titled = |title: String| PanelChrome {
            title: Some(title),
            ..PanelChrome::default()
        };
        assert!(titled("t".repeat(MAX_CHROME_TITLE)).validate().is_ok());
        assert!(titled("t".repeat(MAX_CHROME_TITLE + 1)).validate().is_err());
        let scripted = |len: usize| PanelChrome {
            script: Some("x".repeat(len)),
            ..PanelChrome::default()
        };
        assert!(scripted(MAX_CHROME_SCRIPT).validate().is_ok());
        assert!(scripted(MAX_CHROME_SCRIPT + 1).validate().is_err());
    }

    #[test]
    fn an_open_request_may_carry_chrome() {
        let request: PanelRequest = serde_json::from_str(
            r#"{"target":{"type":"web","url":"https://example.com"},"x":0,"y":0,"width":400,"height":300,"chrome":{"title":"Docs"}}"#,
        )
        .unwrap();
        assert_eq!(request.chrome.unwrap().title.as_deref(), Some("Docs"));
        let plain: PanelRequest =
            serde_json::from_str(r#"{"target":{"type":"web","url":"https://example.com"}}"#)
                .unwrap();
        assert!(plain.chrome.is_none());
    }
}
