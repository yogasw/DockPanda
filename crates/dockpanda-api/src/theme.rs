//! The look of the DockPanda shell (`/v1/theme`). A connected app replaces the
//! theme as a whole; the shell applies it and `theme.changed` tells every
//! client. Validation lives in `dockpanda_core::Theme`.

use super::{authorized, error, lock_and_load, store_error, ApiServer, ApiState};
use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use dockpanda_core::{PersistedState, Store, StoreError, Theme, ThemeMode};
use std::sync::Mutex;

fn unauthorized() -> Response {
    error(
        StatusCode::UNAUTHORIZED,
        "unauthorized",
        "A valid local bearer token is required",
    )
}

/// Loads the state, lets `change` edit the theme slot and saves it back
/// under the store lock. Returns the theme as stored afterwards (the default
/// when none is set).
fn update_theme(
    store: &Mutex<Store>,
    change: impl FnOnce(&mut Option<Theme>) -> Result<(), StoreError>,
) -> Result<Theme, StoreError> {
    let store = store
        .lock()
        .map_err(|_| StoreError::Io(std::io::Error::other("state lock poisoned")))?;
    let mut data: PersistedState = store.load()?;
    change(&mut data.theme)?;
    store.save(&data)?;
    Ok(data.theme.clone().unwrap_or_default())
}

pub async fn get_theme(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    if !authorized(&headers, &state) {
        return unauthorized();
    }
    match lock_and_load(&state.store) {
        Ok(data) => Json(data.theme.unwrap_or_default()).into_response(),
        Err(e) => store_error(e),
    }
}

pub async fn put_theme(State(state): State<ApiState>, headers: HeaderMap, body: Bytes) -> Response {
    if !authorized(&headers, &state) {
        return unauthorized();
    }
    let Ok(theme) = serde_json::from_slice::<Theme>(&body) else {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "A theme takes mode (light, dark or system), a tokens object of strings and an optional css string",
        );
    };
    let theme = theme.normalized();
    if let Err(problem) = theme.validate() {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            problem.to_string(),
        );
    }
    match update_theme(&state.store, |slot| {
        *slot = Some(theme);
        Ok(())
    }) {
        Ok(stored) => {
            state.events.theme_changed(&stored);
            Json(stored).into_response()
        }
        Err(e) => store_error(e),
    }
}

pub async fn delete_theme(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    if !authorized(&headers, &state) {
        return unauthorized();
    }
    match update_theme(&state.store, |slot| {
        *slot = None;
        Ok(())
    }) {
        Ok(stored) => {
            state.events.theme_changed(&stored);
            Json(stored).into_response()
        }
        Err(e) => store_error(e),
    }
}

impl ApiServer {
    fn theme_store(&self) -> Result<&std::sync::Arc<Mutex<Store>>, String> {
        self.store
            .get()
            .ok_or("the local API is not running".into())
    }

    /// Called with the stored theme after every change made through the API or
    /// the methods below, so the host can tell the shell.
    pub fn set_theme_notifier(&self, notifier: impl Fn(&Theme) + Send + Sync + 'static) {
        self.events.set_theme_listener(Box::new(notifier));
    }

    /// The stored theme, or the default (system mode, nothing set).
    pub fn theme(&self) -> Result<Theme, String> {
        let data = lock_and_load(self.theme_store()?).map_err(|e| e.to_string())?;
        Ok(data.theme.unwrap_or_default())
    }

    /// Changes only the color mode (the shell's Theme menu) and keeps the
    /// tokens and css a connected app set.
    pub fn set_theme_mode(&self, mode: ThemeMode) -> Result<Theme, String> {
        let stored = update_theme(self.theme_store()?, |slot| {
            slot.get_or_insert_with(Theme::default).mode = mode;
            Ok(())
        })
        .map_err(|e| e.to_string())?;
        self.events.theme_changed(&stored);
        Ok(stored)
    }

    /// Drops the stored theme and returns the built-in look.
    pub fn reset_theme(&self) -> Result<Theme, String> {
        let stored = update_theme(self.theme_store()?, |slot| {
            *slot = None;
            Ok(())
        })
        .map_err(|e| e.to_string())?;
        self.events.theme_changed(&stored);
        Ok(stored)
    }
}
