//! Embeds the windows of running desktop apps inside the launcher window.
//!
//! Windows is the only supported OS: a top-level window becomes a child of the
//! launcher window (`SetParent`), and goes back to the desktop when released.
//! Every other OS reports why it is unavailable, so callers can surface the
//! reason instead of failing late.

pub use dockpanda_core::native::{NativeApp, NativeRect, NativeTarget, NativeWindow};

/// Error strings callers match on (the API turns them into 404/409 answers).
pub const APP_NOT_FOUND: &str = "app_not_found";
pub const WINDOW_NOT_FOUND: &str = "native_window_not_found";
pub const ALREADY_EMBEDDED: &str = "native_window_already_embedded";

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
pub use other::*;
