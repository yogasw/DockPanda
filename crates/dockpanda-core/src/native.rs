//! Pure data model for native desktop app panels: what the host reports about
//! running apps and windows, how a saved shortcut finds its window again, and
//! the DPI math. The OS calls themselves live in `dockpanda-native`.

use crate::DomainError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// A window rectangle in physical screen pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// A top-level window an app shows. `id` is only valid while the window
/// lives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeWindow {
    pub id: String,
    pub title: String,
    #[serde(rename = "class")]
    pub class_name: String,
    pub rect: NativeRect,
}

/// A running program that shows at least one embeddable window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeApp {
    /// Stable for one executable path, so a client can remember it.
    pub id: String,
    /// Process name, like `notepad.exe`.
    pub name: String,
    pub exe_path: String,
    pub window_count: usize,
}

/// Which window a native shortcut reopens: the program, and optionally a part
/// of the window title to tell several windows of it apart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeTarget {
    pub exe_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_title: Option<String>,
}

const MAX_TARGET_FIELD: usize = 1024;

impl NativeTarget {
    pub fn validate(&self) -> Result<(), DomainError> {
        let bad = |value: &str| {
            value.trim().is_empty()
                || value.len() > MAX_TARGET_FIELD
                || value.chars().any(char::is_control)
        };
        if bad(&self.exe_path) || self.window_title.as_deref().is_some_and(bad) {
            return Err(DomainError::InvalidNativeTarget);
        }
        Ok(())
    }

    /// Same program: case-insensitive and tolerant of `/` against `\`.
    pub fn matches_exe(&self, exe_path: &str) -> bool {
        normalize_path(&self.exe_path) == normalize_path(exe_path)
    }

    /// An empty title filter matches every window of the program.
    pub fn matches_title(&self, title: &str) -> bool {
        match self.window_title.as_deref() {
            None => true,
            Some(part) => title.to_lowercase().contains(&part.to_lowercase()),
        }
    }
}

fn normalize_path(path: &str) -> String {
    path.trim().replace('/', "\\").to_lowercase()
}

/// Stable app id for an executable path (`app-` and 16 hex digits).
pub fn app_id(exe_path: &str) -> String {
    let digest = Sha256::digest(normalize_path(exe_path).as_bytes());
    let hex: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!("app-{hex}")
}

/// Converts a logical-pixel rectangle (what the API speaks) to physical pixels
/// for a window scale factor. Sizes never round down to nothing.
pub fn physical_rect(x: f64, y: f64, width: f64, height: f64, scale: f64) -> NativeRect {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    NativeRect {
        x: (x * scale).round() as i32,
        y: (y * scale).round() as i32,
        width: ((width * scale).round() as i32).max(1),
        height: ((height * scale).round() as i32).max(1),
    }
}

/// The horizontal extent `(x, width)` of a page-area panel after leaving `left` and `right`
/// logical pixels free, for a popover drawn over the page. Bad insets (negative, not a number) count
/// as zero, and the panel never shrinks below one pixel.
pub fn inset_span(x: f64, width: f64, left: f64, right: f64) -> (f64, f64) {
    let clean = |value: f64| {
        if value.is_finite() && value > 0.0 {
            value
        } else {
            0.0
        }
    };
    let left = clean(left).min((width - 1.0).max(0.0));
    let right = clean(right).min((width - left - 1.0).max(0.0));
    (x + left, (width - left - right).max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(exe: &str, title: Option<&str>) -> NativeTarget {
        NativeTarget {
            exe_path: exe.into(),
            window_title: title.map(str::to_owned),
        }
    }

    #[test]
    fn app_id_is_stable_and_path_normalized() {
        let id = app_id("C:\\Tools\\Editor.exe");
        assert_eq!(id, app_id("c:/tools/editor.EXE"));
        assert!(id.starts_with("app-") && id.len() == 4 + 16);
        assert_ne!(id, app_id("C:\\Tools\\Other.exe"));
    }

    #[test]
    fn target_matches_program_and_title_loosely() {
        let t = target("C:\\Tools\\Editor.exe", Some("notes"));
        assert!(t.matches_exe("c:/tools/editor.exe"));
        assert!(!t.matches_exe("C:\\Tools\\Editor2.exe"));
        assert!(t.matches_title("My NOTES - Editor"));
        assert!(!t.matches_title("Untitled"));
        assert!(target("a.exe", None).matches_title("anything"));
    }

    #[test]
    fn target_validation_rejects_empty_and_control_characters() {
        assert!(target("C:\\a.exe", None).validate().is_ok());
        assert!(target("  ", None).validate().is_err());
        assert!(target("C:\\a.exe", Some("x\ny")).validate().is_err());
        assert!(target("C:\\a.exe", Some("")).validate().is_err());
        assert!(target(&"a".repeat(2000), None).validate().is_err());
    }

    #[test]
    fn physical_rect_scales_and_keeps_a_minimum_size() {
        let r = physical_rect(10.0, 20.0, 300.5, 200.0, 1.5);
        assert_eq!(
            r,
            NativeRect {
                x: 15,
                y: 30,
                width: 451,
                height: 300
            }
        );
        assert_eq!(physical_rect(0.0, 0.0, 0.1, 0.1, 1.0).width, 1);
        assert_eq!(physical_rect(1.0, 1.0, 5.0, 5.0, f64::NAN).width, 5);
    }

    #[test]
    fn window_serializes_with_class_key() {
        let json = serde_json::to_value(NativeWindow {
            id: "7".into(),
            title: "t".into(),
            class_name: "Edit".into(),
            rect: NativeRect::default(),
        })
        .unwrap();
        assert_eq!(json["class"], "Edit");
        assert!(json.get("className").is_none());
    }

    #[test]
    fn inset_span_leaves_room_on_either_side() {
        assert_eq!(inset_span(0.0, 1000.0, 0.0, 0.0), (0.0, 1000.0));
        assert_eq!(inset_span(0.0, 1000.0, 0.0, 372.0), (0.0, 628.0));
        assert_eq!(inset_span(10.0, 1000.0, 300.0, 0.0), (310.0, 700.0));
        assert_eq!(inset_span(0.0, 1000.0, 100.0, 200.0), (100.0, 700.0));
    }

    #[test]
    fn inset_span_ignores_bad_insets_and_keeps_a_pixel() {
        assert_eq!(inset_span(0.0, 500.0, -50.0, f64::NAN), (0.0, 500.0));
        assert_eq!(inset_span(0.0, 500.0, f64::INFINITY, 0.0), (0.0, 500.0));
        assert_eq!(inset_span(0.0, 500.0, 0.0, 9999.0), (0.0, 1.0));
        assert_eq!(inset_span(0.0, 500.0, 9999.0, 9999.0), (499.0, 1.0));
        assert_eq!(inset_span(0.0, 0.5, 10.0, 10.0), (0.0, 1.0));
    }
}
