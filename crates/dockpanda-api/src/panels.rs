use super::{authorized, error, lock_and_load, store_error, ApiState};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use dockpanda_core::{validate_web_url, DomainError};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelDescriptor {
    pub panel_id: String,
    pub url: String,
    pub profile_id: Uuid,
    pub profile: String,
    pub visible: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PanelAction {
    Focus,
    Hide,
    Show,
    Maximize,
    Close,
}

#[derive(Deserialize)]
pub struct ActionRequest {
    action: PanelAction,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PanelRequest {
    target: Target,
    profile: Option<String>,
    slot_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Target {
    Web { url: String },
    Native {},
}

pub async fn open_panel(
    State(state): State<ApiState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Some(response) = panel_management_rejection(&state, &headers) {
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
    let Target::Web { url } = request.target else {
        return unsupported("The desktop backend does not embed native applications");
    };
    if request.slot_id.is_some() {
        return unsupported("Dashboard slots are unavailable");
    }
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
    match state.opener.open(url.as_str(), profile.id, &profile.name) {
        Ok(panel_id) => {
            state.events.opened(&panel_id, profile.id);
            (
                StatusCode::CREATED,
                Json(PanelDescriptor {
                    panel_id,
                    url: url.into(),
                    profile_id: profile.id,
                    profile: profile.name.clone(),
                    visible: true,
                }),
            )
                .into_response()
        }
        Err(message) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "panel_open_failed",
            message,
        ),
    }
}

pub async fn list_panels(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    if let Some(response) = panel_management_rejection(&state, &headers) {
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

pub async fn panel_action(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Some(response) = panel_management_rejection(&state, &headers) {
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
    match state.opener.panel_action(&id, action.action) {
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
        Err(message) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "panel_action_failed",
            message,
        ),
    }
}

#[derive(Deserialize, Serialize)]
struct FullscreenSettings {
    enabled: bool,
}

pub async fn set_fullscreen(
    State(state): State<ApiState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Some(response) = panel_management_rejection(&state, &headers) {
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
        Ok(enabled) => Json(FullscreenSettings { enabled }).into_response(),
        Err(message) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "fullscreen_failed",
            message,
        ),
    }
}

pub async fn unsupported_operation(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    if !authorized(&headers, &state.token) {
        return unauthorized();
    }
    unsupported("This backend capability is unavailable")
}

fn panel_management_rejection(state: &ApiState, headers: &HeaderMap) -> Option<Response> {
    if !authorized(headers, &state.token) {
        return Some(unauthorized());
    }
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

fn unauthorized() -> Response {
    error(
        StatusCode::UNAUTHORIZED,
        "unauthorized",
        "A valid local bearer token is required",
    )
}
