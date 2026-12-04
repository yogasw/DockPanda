//! macOS, Linux and mobile: embedding another app's window is not
//! implemented, and every call says so.

use crate::{NativeApp, NativeRect, NativeTarget, NativeWindow};

const REASON: &str = "Native app panels are only available on Windows";

/// `Err(reason)` when this OS cannot embed app windows.
pub fn availability() -> Result<(), &'static str> {
    Err(REASON)
}

pub fn list_apps() -> Result<Vec<NativeApp>, String> {
    Err(REASON.into())
}

pub fn list_windows(_app_id: &str) -> Result<Vec<NativeWindow>, String> {
    Err(REASON.into())
}

pub fn find_window(_target: &NativeTarget) -> Option<NativeWindow> {
    None
}

pub fn launch(_exe_path: &str) -> Result<(), String> {
    Err(REASON.into())
}

pub fn wait_for_window(
    _target: &NativeTarget,
    _timeout: std::time::Duration,
) -> Option<NativeWindow> {
    None
}

/// Holds nothing here; exists so the host code is the same on every OS.
#[derive(Default)]
pub struct Embedder;

impl Embedder {
    pub fn embed(
        &self,
        _window_id: &str,
        _parent: isize,
        _rect: NativeRect,
    ) -> Result<NativeWindow, String> {
        Err(REASON.into())
    }
    pub fn set_bounds(&self, _window_id: &str, _rect: NativeRect) -> Result<(), String> {
        Err(REASON.into())
    }
    pub fn show(&self, _window_id: &str, _rect: NativeRect) -> Result<(), String> {
        Err(REASON.into())
    }
    pub fn hide(&self, _window_id: &str) -> Result<(), String> {
        Err(REASON.into())
    }
    pub fn focus(&self, _window_id: &str) -> Result<(), String> {
        Err(REASON.into())
    }
    pub fn is_alive(&self, _window_id: &str) -> bool {
        false
    }
    pub fn title(&self, _window_id: &str) -> Option<String> {
        None
    }
    pub fn release(&self, _window_id: &str) -> Result<(), String> {
        Ok(())
    }
    pub fn release_all(&self) {}
}
