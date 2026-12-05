//! The app manifest (`dockpanda.manifest/v1`): every per-server setting in one
//! declarative JSON document. A manifest can be written by hand, generated,
//! edited through the SDK or created from a template. It is parsed from a JSON
//! value so that every problem is reported with a JSON pointer, and so that
//! unknown top-level keys survive a round trip (forward compatibility).
//!
//! The classic shortcut fields (`name`, `url`, `icon`, ...) stay on the stored
//! shortcut as a mirror of the manifest: [`PersistedState::reconcile_manifests`]
//! keeps both in step, so older clients keep working.

use crate::{
    validate_icon, validate_theme_color, validate_web_url, DomainError, NativeTarget,
    PersistedState, Shortcut, ShortcutKind, Theme, DEFAULT_PROFILE_NAME,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{json, Map, Value};
use thiserror::Error;
use uuid::Uuid;

/// The value of the optional `schema` key.
pub const MANIFEST_SCHEMA: &str = "dockpanda.manifest/v1";
pub const MAX_KEY_BINDINGS: usize = 32;
pub const MAX_PERMISSIONS: usize = 32;
/// Largest `extensions` object, serialized.
pub const MAX_EXTENSIONS_BYTES: usize = 16 * 1024;
/// Largest manifest without its icon, serialized (64 KB). The icon has its own
/// limit ([`crate::MAX_ICON_BYTES`] for a data URL).
pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;
pub const MAX_ICON_URL_CHARS: usize = 2048;
const MAX_DESCRIPTION_CHARS: usize = 512;
const MAX_NAVIGATE_PATH: usize = 512;
const WINDOW_MIN: u32 = 200;
const WINDOW_MAX: u32 = 10_000;

const KNOWN_KEYS: [&str; 17] = [
    "schema",
    "name",
    "url",
    "native",
    "icon",
    "iconId",
    "description",
    "themeColor",
    "profile",
    "isolated",
    "dashboard",
    "display",
    "shortcuts",
    "window",
    "theme",
    "permissions",
    "extensions",
];
const SIMPLE_ACTIONS: [&str; 8] = [
    "reload",
    "back",
    "forward",
    "fullscreen",
    "toggleSidebar",
    "toggleHeader",
    "focusAddress",
    "openDevtools",
];
const NAMED_KEYS: [&str; 15] = [
    "Left",
    "Right",
    "Up",
    "Down",
    "Enter",
    "Escape",
    "Tab",
    "Space",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Backspace",
    "Delete",
    "Insert",
];

/// One validation problem: where (a JSON pointer such as `/display/addressBar`)
/// and what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub pointer: String,
    pub message: String,
}

/// `display`. The chrome keys (`auto_hide_*`, `reveal_on_edge`,
/// `hide_window_controls`, `hide_panel_icons`) default to `true`: a key that
/// is missing from a manifest is on, while a stored manifest always carries
/// its explicit values. The built-in shell applies all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    /// Opens the page as an installed app (no browser chrome where supported).
    pub standalone: bool,
    pub address_bar: bool,
    pub fullscreen: bool,
    pub auto_hide_sidebar: bool,
    pub auto_hide_header: bool,
    pub reveal_on_edge: bool,
    pub hide_window_controls: bool,
    pub hide_panel_icons: bool,
    pub start_minimized: bool,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            standalone: false,
            address_bar: false,
            fullscreen: false,
            auto_hide_sidebar: true,
            auto_hide_header: true,
            reveal_on_edge: true,
            hide_window_controls: true,
            hide_panel_icons: true,
            start_minimized: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBinding {
    /// Canonical spelling, such as `Ctrl+Shift+R`.
    pub key: String,
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowOptions {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub close_to_tray: bool,
    /// Browser-like page zoom in the app's panel: touchpad pinch, Ctrl+wheel,
    /// Ctrl+plus/minus and Ctrl+0. Defaults to `true`.
    pub pinch_zoom: bool,
    /// Keep a small offline copy of the app's start page and static files so the
    /// app still opens while its server is unreachable. Defaults to `true`.
    pub offline_cache: bool,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            width: None,
            height: None,
            close_to_tray: false,
            pinch_zoom: true,
            offline_cache: true,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    pub name: String,
    /// Empty for a native shortcut.
    pub url: String,
    pub native: Option<NativeTarget>,
    pub icon: Option<String>,
    pub icon_id: Option<String>,
    pub description: Option<String>,
    pub theme_color: Option<String>,
    pub profile: Option<String>,
    /// An instruction when a manifest is applied (create a profile of its
    /// own); a stored manifest names the resulting profile instead.
    pub isolated: bool,
    pub dashboard: bool,
    pub display: Display,
    pub shortcuts: Vec<KeyBinding>,
    pub window: WindowOptions,
    pub theme: Option<Theme>,
    pub permissions: Vec<String>,
    pub extensions: Map<String, Value>,
    /// Top-level keys this version does not know, kept as they came.
    pub unknown: Map<String, Value>,
}

/// The classic shortcut fields a manifest maps to, one to one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Legacy {
    pub name: String,
    pub url: String,
    pub profile: String,
    pub fullscreen: bool,
    pub icon: Option<String>,
    pub icon_id: Option<String>,
    pub dashboard: bool,
    pub theme_color: Option<String>,
    pub standalone: bool,
    pub show_address_bar: bool,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ManifestError {
    #[error("the manifest is invalid")]
    Invalid(Vec<Problem>),
    #[error("profile was not found")]
    ProfileNotFound,
    #[error("shortcut was not found")]
    ShortcutNotFound,
    #[error(transparent)]
    Domain(#[from] DomainError),
}

struct Collector {
    problems: Vec<Problem>,
}

impl Collector {
    fn add(&mut self, pointer: impl Into<String>, message: impl Into<String>) {
        self.problems.push(Problem {
            pointer: pointer.into(),
            message: message.into(),
        });
    }

    fn text(&mut self, obj: &Map<String, Value>, key: &str, max: usize) -> Option<String> {
        let value = obj.get(key)?;
        if value.is_null() {
            return None;
        }
        let Some(text) = value.as_str() else {
            self.add(format!("/{key}"), "must be a string");
            return None;
        };
        let text = text.trim();
        if text.is_empty() || text.chars().count() > max || text.chars().any(char::is_control) {
            self.add(
                format!("/{key}"),
                format!("must be 1 to {max} characters without control characters"),
            );
            return None;
        }
        Some(text.to_owned())
    }

    fn flag(&mut self, obj: &Map<String, Value>, key: &str, base: &str) -> bool {
        self.flag_or(obj, key, base, false)
    }

    /// Like [`Collector::flag`] for a key whose default is `fallback`: a missing
    /// or `null` key takes the default; a wrong type is a problem.
    fn flag_or(&mut self, obj: &Map<String, Value>, key: &str, base: &str, fallback: bool) -> bool {
        match obj.get(key) {
            None | Some(Value::Null) => fallback,
            Some(Value::Bool(value)) => *value,
            Some(_) => {
                self.add(format!("{base}/{key}"), "must be true or false");
                fallback
            }
        }
    }

    fn only_known(&mut self, obj: &Map<String, Value>, known: &[&str], base: &str) {
        for key in obj.keys().filter(|key| !known.contains(&key.as_str())) {
            self.add(format!("{base}/{}", escape_pointer(key)), "unknown field");
        }
    }
}

fn escape_pointer(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

/// Spells a key chord the one canonical way (`ctrl+shift+r` → `Ctrl+Shift+R`).
fn normalize_key(raw: &str) -> Result<String, String> {
    let parts: Vec<&str> = raw.split('+').map(str::trim).collect();
    let (key, modifiers) = parts.split_last().ok_or("is empty")?;
    let mut order = [false; 5]; // Ctrl, Alt, Shift, Meta, Mod
    for modifier in modifiers {
        let index = match modifier.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => 0,
            "alt" | "option" => 1,
            "shift" => 2,
            "meta" | "cmd" | "super" => 3,
            "mod" => 4,
            _ => return Err(format!("unknown modifier {modifier:?}")),
        };
        if order[index] {
            return Err("repeats a modifier".into());
        }
        order[index] = true;
    }
    if order[4] && (order[0] || order[3]) {
        return Err("Mod cannot be combined with Ctrl or Meta".into());
    }
    let mut text = String::new();
    for (index, label) in ["Ctrl", "Alt", "Shift", "Meta", "Mod"].iter().enumerate() {
        if order[index] {
            text.push_str(label);
            text.push('+');
        }
    }
    let chars: Vec<char> = key.chars().collect();
    let function_key = key
        .strip_prefix(['F', 'f'])
        .and_then(|digits| digits.parse::<u8>().ok())
        .filter(|n| (1..=24).contains(n) && !key[1..].starts_with('0'));
    let canonical = if let Some(n) = function_key {
        format!("F{n}")
    } else if let Some(named) = NAMED_KEYS
        .iter()
        .find(|named| named.eq_ignore_ascii_case(key))
    {
        (*named).to_owned()
    } else if chars.len() == 1 && chars[0].is_ascii_alphanumeric() {
        chars[0].to_ascii_uppercase().to_string()
    } else if chars.len() == 1 && "[],./-=;'`".contains(chars[0]) {
        chars[0].to_string()
    } else {
        return Err(format!("unknown key {key:?}"));
    };
    let printable = chars.len() == 1;
    if printable && text.is_empty() {
        return Err("a printable key needs a modifier such as Ctrl or Alt".into());
    }
    Ok(text + &canonical)
}

fn valid_action(action: &str) -> Result<(), String> {
    if SIMPLE_ACTIONS.contains(&action) {
        return Ok(());
    }
    if let Some(path) = action.strip_prefix("navigate:") {
        let ok = path.starts_with('/')
            && !path.starts_with("//")
            && path.len() <= MAX_NAVIGATE_PATH
            && !path
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || c == '\\');
        return if ok {
            Ok(())
        } else {
            Err("navigate: needs a path that starts with a single / and has no spaces".into())
        };
    }
    Err(format!(
        "unknown action; use one of {} or navigate:<path>",
        SIMPLE_ACTIONS.join(", ")
    ))
}

fn valid_permission(name: &str) -> bool {
    let mut chars = name.chars();
    name.len() <= 48
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-'))
}

impl Manifest {
    /// Parses and validates a manifest. All problems are collected, with JSON
    /// pointers; nothing is changed when there is one.
    pub fn parse(value: &Value) -> Result<Manifest, Vec<Problem>> {
        let mut c = Collector { problems: vec![] };
        let Some(obj) = value.as_object() else {
            return Err(vec![Problem {
                pointer: String::new(),
                message: "a manifest must be a JSON object".into(),
            }]);
        };
        let mut m = Manifest::default();
        match obj.get("schema") {
            None | Some(Value::Null) => {}
            Some(Value::String(text)) if text == MANIFEST_SCHEMA => {}
            Some(_) => c.add(
                "/schema",
                format!("must be {MANIFEST_SCHEMA:?} when present"),
            ),
        }
        m.name = c.text(obj, "name", 128).unwrap_or_default();
        if obj.get("name").is_none_or(Value::is_null) {
            c.add("/name", "name is required");
        }
        if let Some(native) = obj.get("native").filter(|v| !v.is_null()) {
            match serde_json::from_value::<NativeTarget>(native.clone()) {
                Ok(target) if target.validate().is_ok() => m.native = Some(target),
                _ => c.add(
                    "/native",
                    "needs exePath and an optional windowTitle, without control characters",
                ),
            }
        }
        match obj.get("url") {
            None | Some(Value::Null) if m.native.is_some() => {}
            None | Some(Value::Null) => c.add("/url", "url is required"),
            Some(Value::String(text)) if m.native.is_some() && text.is_empty() => {}
            Some(Value::String(_)) if m.native.is_some() => {
                c.add("/url", "a native shortcut has no url");
            }
            Some(Value::String(text)) => match validate_web_url(text) {
                Ok(url) => m.url = url.to_string(),
                Err(_) => c.add("/url", "must be an absolute HTTP or HTTPS URL"),
            },
            Some(_) => c.add("/url", "must be a string"),
        }
        if let Some(icon) = c.text_unbounded(obj, "icon") {
            if icon.starts_with("data:") {
                if validate_icon(&icon).is_err() {
                    c.add("/icon", DomainError::InvalidIcon.to_string());
                } else {
                    m.icon = Some(icon);
                }
            } else if icon.chars().count() <= MAX_ICON_URL_CHARS && validate_web_url(&icon).is_ok()
            {
                m.icon = Some(icon);
            } else {
                c.add(
                    "/icon",
                    "must be an http(s) URL or a base64 data: URL of an image",
                );
            }
        }
        m.icon_id = c.text(obj, "iconId", 256);
        m.description = c.text(obj, "description", MAX_DESCRIPTION_CHARS);
        if let Some(color) = c.text(obj, "themeColor", 16) {
            match validate_theme_color(&color) {
                Ok(color) => m.theme_color = Some(color),
                Err(e) => c.add("/themeColor", e.to_string()),
            }
        }
        m.profile = c.text(obj, "profile", 64);
        m.isolated = c.flag(obj, "isolated", "");
        m.dashboard = c.flag(obj, "dashboard", "");
        if m.isolated && m.profile.is_some() {
            c.add("/isolated", "isolated and profile cannot be used together");
        }
        if m.native.is_some() && (m.isolated || m.dashboard || m.profile.is_some()) {
            c.add(
                "/native",
                "a native shortcut has no profile, isolated or dashboard option",
            );
        }
        parse_display(&mut c, obj, &mut m);
        parse_shortcuts(&mut c, obj, &mut m);
        parse_window(&mut c, obj, &mut m);
        if let Some(theme) = obj.get("theme").filter(|v| !v.is_null()) {
            match serde_json::from_value::<Theme>(theme.clone()) {
                Ok(theme) => {
                    let theme = theme.normalized();
                    match theme.validate() {
                        Ok(()) => m.theme = Some(theme),
                        Err(e) => c.add("/theme", e.to_string()),
                    }
                }
                Err(_) => c.add(
                    "/theme",
                    "takes mode (light, dark or system), a tokens object of strings and an optional css string",
                ),
            }
        }
        parse_permissions(&mut c, obj, &mut m);
        match obj.get("extensions") {
            None | Some(Value::Null) => {}
            Some(Value::Object(map)) => {
                if serde_json::to_vec(map).map_or(0, |bytes| bytes.len()) > MAX_EXTENSIONS_BYTES {
                    c.add("/extensions", "must be at most 16384 bytes");
                } else {
                    m.extensions = map.clone();
                }
            }
            Some(_) => c.add("/extensions", "must be an object"),
        }
        for (key, item) in obj {
            if !KNOWN_KEYS.contains(&key.as_str()) {
                m.unknown.insert(key.clone(), item.clone());
            }
        }
        let icon_len = obj.get("icon").and_then(Value::as_str).map_or(0, str::len);
        let total = serde_json::to_vec(value).map_or(0, |bytes| bytes.len());
        if total.saturating_sub(icon_len) > MAX_MANIFEST_BYTES {
            c.add(
                "",
                "a manifest without its icon must be at most 65536 bytes",
            );
        }
        if c.problems.is_empty() {
            Ok(m)
        } else {
            Err(c.problems)
        }
    }

    /// The manifest as JSON: known keys first, then the unknown ones.
    pub fn to_value(&self) -> Value {
        let mut out = Map::new();
        out.insert("schema".into(), json!(MANIFEST_SCHEMA));
        out.insert("name".into(), json!(self.name));
        if !self.url.is_empty() {
            out.insert("url".into(), json!(self.url));
        }
        if let Some(native) = &self.native {
            out.insert(
                "native".into(),
                serde_json::to_value(native).unwrap_or_default(),
            );
        }
        for (key, value) in [
            ("description", &self.description),
            ("icon", &self.icon),
            ("iconId", &self.icon_id),
            ("themeColor", &self.theme_color),
            ("profile", &self.profile),
        ] {
            if let Some(value) = value {
                out.insert(key.into(), json!(value));
            }
        }
        if self.isolated {
            out.insert("isolated".into(), json!(true));
        }
        if self.dashboard {
            out.insert("dashboard".into(), json!(true));
        }
        let d = &self.display;
        out.insert(
            "display".into(),
            json!({
                "standalone": d.standalone,
                "addressBar": d.address_bar,
                "fullscreen": d.fullscreen,
                "autoHideSidebar": d.auto_hide_sidebar,
                "autoHideHeader": d.auto_hide_header,
                "revealOnEdge": d.reveal_on_edge,
                "hideWindowControls": d.hide_window_controls,
                "hidePanelIcons": d.hide_panel_icons,
                "startMinimized": d.start_minimized,
            }),
        );
        out.insert(
            "shortcuts".into(),
            Value::Array(
                self.shortcuts
                    .iter()
                    .map(|b| json!({ "key": b.key, "action": b.action }))
                    .collect(),
            ),
        );
        let mut window = Map::new();
        if let Some(width) = self.window.width {
            window.insert("width".into(), json!(width));
        }
        if let Some(height) = self.window.height {
            window.insert("height".into(), json!(height));
        }
        window.insert("closeToTray".into(), json!(self.window.close_to_tray));
        window.insert("pinchZoom".into(), json!(self.window.pinch_zoom));
        window.insert("offlineCache".into(), json!(self.window.offline_cache));
        out.insert("window".into(), Value::Object(window));
        if let Some(theme) = &self.theme {
            out.insert(
                "theme".into(),
                serde_json::to_value(theme).unwrap_or_default(),
            );
        }
        out.insert("permissions".into(), json!(self.permissions));
        if !self.extensions.is_empty() {
            out.insert("extensions".into(), Value::Object(self.extensions.clone()));
        }
        for (key, value) in &self.unknown {
            out.insert(key.clone(), value.clone());
        }
        Value::Object(out)
    }

    /// The classic fields this manifest maps to. Only a `data:` icon is
    /// mirrored; an http(s) icon lives in the manifest alone.
    pub fn legacy(&self) -> Legacy {
        Legacy {
            name: self.name.clone(),
            url: self.url.clone(),
            profile: self
                .profile
                .clone()
                .unwrap_or_else(|| DEFAULT_PROFILE_NAME.to_owned()),
            fullscreen: self.display.fullscreen,
            icon: self.icon.clone().filter(|icon| icon.starts_with("data:")),
            icon_id: self.icon_id.clone(),
            dashboard: self.dashboard,
            theme_color: self.theme_color.clone(),
            standalone: self.display.standalone,
            show_address_bar: self.display.address_bar,
        }
    }

    /// Takes the classic fields over (an older client changed them).
    fn take_legacy(&mut self, legacy: &Legacy) {
        self.name = legacy.name.clone();
        self.url = legacy.url.clone();
        self.profile = Some(legacy.profile.clone());
        self.display.fullscreen = legacy.fullscreen;
        // Keep an http(s) icon the classic fields cannot hold.
        if legacy.icon.is_some() || self.icon.as_deref().is_none_or(|i| i.starts_with("data:")) {
            self.icon = legacy.icon.clone();
        }
        self.icon_id = legacy.icon_id.clone();
        self.dashboard = legacy.dashboard;
        self.theme_color = legacy.theme_color.clone();
        self.display.standalone = legacy.standalone;
        self.display.address_bar = legacy.show_address_bar;
    }

    fn from_legacy(shortcut: &Shortcut, legacy: &Legacy) -> Manifest {
        let mut manifest = Manifest {
            native: shortcut.native.clone(),
            ..Manifest::default()
        };
        manifest.take_legacy(legacy);
        if shortcut.kind == ShortcutKind::Native {
            manifest.profile = None;
        }
        manifest
    }
}

impl Collector {
    /// Like [`Collector::text`] without the length limit (icons are checked
    /// against their own limits).
    fn text_unbounded(&mut self, obj: &Map<String, Value>, key: &str) -> Option<String> {
        match obj.get(key)? {
            Value::Null => None,
            Value::String(text) if !text.trim().is_empty() => Some(text.trim().to_owned()),
            _ => {
                self.add(format!("/{key}"), "must be a non-empty string");
                None
            }
        }
    }
}

fn parse_display(c: &mut Collector, obj: &Map<String, Value>, m: &mut Manifest) {
    let Some(value) = obj.get("display").filter(|v| !v.is_null()) else {
        return;
    };
    let Some(display) = value.as_object() else {
        c.add("/display", "must be an object");
        return;
    };
    c.only_known(
        display,
        &[
            "standalone",
            "addressBar",
            "fullscreen",
            "autoHideSidebar",
            "autoHideHeader",
            "revealOnEdge",
            "hideWindowControls",
            "hidePanelIcons",
            "startMinimized",
        ],
        "/display",
    );
    let on = Display::default();
    m.display = Display {
        standalone: c.flag(display, "standalone", "/display"),
        address_bar: c.flag(display, "addressBar", "/display"),
        fullscreen: c.flag(display, "fullscreen", "/display"),
        auto_hide_sidebar: c.flag_or(display, "autoHideSidebar", "/display", on.auto_hide_sidebar),
        auto_hide_header: c.flag_or(display, "autoHideHeader", "/display", on.auto_hide_header),
        reveal_on_edge: c.flag_or(display, "revealOnEdge", "/display", on.reveal_on_edge),
        hide_window_controls: c.flag_or(
            display,
            "hideWindowControls",
            "/display",
            on.hide_window_controls,
        ),
        hide_panel_icons: c.flag_or(display, "hidePanelIcons", "/display", on.hide_panel_icons),
        start_minimized: c.flag(display, "startMinimized", "/display"),
    };
}

fn parse_shortcuts(c: &mut Collector, obj: &Map<String, Value>, m: &mut Manifest) {
    let Some(value) = obj.get("shortcuts").filter(|v| !v.is_null()) else {
        return;
    };
    let Some(items) = value.as_array() else {
        c.add("/shortcuts", "must be an array");
        return;
    };
    if items.len() > MAX_KEY_BINDINGS {
        c.add(
            "/shortcuts",
            format!("at most {MAX_KEY_BINDINGS} shortcuts"),
        );
        return;
    }
    for (index, item) in items.iter().enumerate() {
        let base = format!("/shortcuts/{index}");
        let Some(entry) = item.as_object() else {
            c.add(&base, "must be an object with key and action");
            continue;
        };
        c.only_known(entry, &["key", "action"], &base);
        let key = entry.get("key").and_then(Value::as_str);
        let action = entry.get("action").and_then(Value::as_str);
        let (Some(key), Some(action)) = (key, action) else {
            c.add(&base, "needs a key and an action, both strings");
            continue;
        };
        let key = match normalize_key(key) {
            Ok(key) => key,
            Err(e) => {
                c.add(format!("{base}/key"), e);
                continue;
            }
        };
        if let Err(e) = valid_action(action) {
            c.add(format!("{base}/action"), e);
            continue;
        }
        if m.shortcuts.iter().any(|existing| existing.key == key) {
            c.add(format!("{base}/key"), format!("{key} is bound twice"));
            continue;
        }
        m.shortcuts.push(KeyBinding {
            key,
            action: action.to_owned(),
        });
    }
}

fn parse_window(c: &mut Collector, obj: &Map<String, Value>, m: &mut Manifest) {
    let Some(value) = obj.get("window").filter(|v| !v.is_null()) else {
        return;
    };
    let Some(window) = value.as_object() else {
        c.add("/window", "must be an object");
        return;
    };
    c.only_known(
        window,
        &[
            "width",
            "height",
            "closeToTray",
            "pinchZoom",
            "offlineCache",
        ],
        "/window",
    );
    let mut size = |key: &str| -> Option<u32> {
        match window.get(key) {
            None | Some(Value::Null) => None,
            Some(v) => match v
                .as_u64()
                .filter(|n| (u64::from(WINDOW_MIN)..=u64::from(WINDOW_MAX)).contains(n))
            {
                Some(n) => Some(n as u32),
                None => {
                    c.add(
                        format!("/window/{key}"),
                        format!("must be a whole number from {WINDOW_MIN} to {WINDOW_MAX}"),
                    );
                    None
                }
            },
        }
    };
    m.window.width = size("width");
    m.window.height = size("height");
    m.window.close_to_tray = c.flag(window, "closeToTray", "/window");
    m.window.pinch_zoom = c.flag_or(window, "pinchZoom", "/window", true);
    m.window.offline_cache = c.flag_or(window, "offlineCache", "/window", true);
}

fn parse_permissions(c: &mut Collector, obj: &Map<String, Value>, m: &mut Manifest) {
    let Some(value) = obj.get("permissions").filter(|v| !v.is_null()) else {
        return;
    };
    let Some(items) = value.as_array() else {
        c.add("/permissions", "must be an array of strings");
        return;
    };
    if items.len() > MAX_PERMISSIONS {
        c.add(
            "/permissions",
            format!("at most {MAX_PERMISSIONS} permissions"),
        );
        return;
    }
    for (index, item) in items.iter().enumerate() {
        match item.as_str() {
            Some(name) if valid_permission(name) => {
                if m.permissions.iter().any(|p| p == name) {
                    c.add(format!("/permissions/{index}"), "listed twice");
                } else {
                    m.permissions.push(name.to_owned());
                }
            }
            _ => c.add(
                format!("/permissions/{index}"),
                "must match ^[a-z][A-Za-z0-9._:-]{0,47}$",
            ),
        }
    }
}

impl Serialize for Manifest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Manifest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        Manifest::parse(&value).map_err(|problems| {
            serde::de::Error::custom(format!(
                "invalid manifest: {} {}",
                problems[0].pointer, problems[0].message
            ))
        })
    }
}

/// RFC 7396 JSON merge patch: objects merge key by key, `null` removes a key,
/// anything else replaces the target.
pub fn merge_patch(target: &mut Value, patch: &Value) {
    let Value::Object(patch) = patch else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    let Value::Object(target) = target else {
        return;
    };
    for (key, value) in patch {
        if value.is_null() {
            target.remove(key);
        } else {
            merge_patch(target.entry(key.clone()).or_insert(Value::Null), value);
        }
    }
}

/// A built-in starting point. `manifest` is partial: it never carries a `url`,
/// so the caller supplies one in the overrides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub manifest: Value,
}

pub fn builtin_templates() -> Vec<Template> {
    vec![
        Template {
            id: "web-app",
            name: "Plain web app",
            description: "A website as an app: its own icon in the rail, no address bar.",
            manifest: json!({
                "schema": MANIFEST_SCHEMA,
                "name": "Web app",
                "display": { "standalone": true },
                "shortcuts": [{ "key": "Ctrl+R", "action": "reload" }]
            }),
        },
        Template {
            id: "wick-workspace",
            name: "wick workspace",
            description: "A wick server with its own profile, asking to connect as a dashboard.",
            manifest: json!({
                "schema": MANIFEST_SCHEMA,
                "name": "wick",
                "isolated": true,
                "dashboard": true,
                "display": { "standalone": true },
                "permissions": ["windows", "panels", "theme"],
                "shortcuts": [
                    { "key": "Ctrl+R", "action": "reload" },
                    { "key": "Alt+Left", "action": "back" }
                ]
            }),
        },
        Template {
            id: "kiosk",
            name: "Kiosk / fullscreen",
            description:
                "Fullscreen with the rail and header hidden until the pointer touches the edge.",
            manifest: json!({
                "schema": MANIFEST_SCHEMA,
                "name": "Kiosk",
                "display": {
                    "standalone": true,
                    "fullscreen": true,
                    "autoHideSidebar": true,
                    "autoHideHeader": true
                },
                "shortcuts": [
                    { "key": "F11", "action": "fullscreen" },
                    { "key": "Ctrl+Shift+H", "action": "toggleHeader" },
                    { "key": "Ctrl+Shift+B", "action": "toggleSidebar" }
                ]
            }),
        },
        Template {
            id: "chat-app",
            name: "Chat app with unread badge",
            description:
                "Shows an unread dot in the rail and stays in the tray when the window closes.",
            manifest: json!({
                "schema": MANIFEST_SCHEMA,
                "name": "Chat",
                "isolated": true,
                "display": { "standalone": true },
                "window": { "closeToTray": true },
                "permissions": ["notifications"],
                "shortcuts": [{ "key": "Ctrl+R", "action": "reload" }],
                "extensions": { "unreadBadge": true }
            }),
        },
    ]
}

/// Builds the manifest of a template with the caller's overrides (a merge
/// patch) on top.
pub fn manifest_from_template(
    template_id: &str,
    overrides: &Value,
) -> Result<Manifest, TemplateError> {
    let template = builtin_templates()
        .into_iter()
        .find(|t| t.id == template_id)
        .ok_or(TemplateError::Unknown)?;
    if !(overrides.is_object() || overrides.is_null()) {
        return Err(TemplateError::Invalid(vec![Problem {
            pointer: "/overrides".into(),
            message: "must be an object".into(),
        }]));
    }
    let mut merged = template.manifest;
    if overrides.is_object() {
        merge_patch(&mut merged, overrides);
    }
    Manifest::parse(&merged).map_err(TemplateError::Invalid)
}

#[derive(Debug, PartialEq, Eq)]
pub enum TemplateError {
    Unknown,
    Invalid(Vec<Problem>),
}

impl PersistedState {
    /// Brings every stored manifest and the classic shortcut fields in step:
    /// a shortcut without a manifest gets one built from its fields, and a
    /// shortcut whose fields an older client changed passes the change on to
    /// its manifest. Returns whether anything changed.
    pub fn reconcile_manifests(&mut self) -> bool {
        let mut changed = false;
        let ids: Vec<Uuid> = self.shortcuts.keys().copied().collect();
        for id in ids {
            let Some(manifest) = self.reconciled_manifest(id) else {
                continue;
            };
            let shortcut = self.shortcuts.get_mut(&id).expect("listed shortcut");
            if shortcut.manifest.as_ref() != Some(&manifest) {
                shortcut.manifest = Some(manifest);
                changed = true;
            }
        }
        changed
    }

    fn legacy_of(&self, shortcut: &Shortcut) -> Option<Legacy> {
        let profile = self.profiles.get(&shortcut.profile_id)?.name.clone();
        Some(Legacy {
            name: shortcut.name.clone(),
            url: shortcut.url.clone(),
            profile,
            fullscreen: shortcut.fullscreen,
            icon: shortcut.icon.clone(),
            icon_id: shortcut.icon_id.clone(),
            dashboard: shortcut.dashboard,
            theme_color: shortcut.theme_color.clone(),
            standalone: shortcut.standalone,
            show_address_bar: shortcut.show_address_bar,
        })
    }

    fn reconciled_manifest(&self, id: Uuid) -> Option<Manifest> {
        let shortcut = self.shortcuts.get(&id)?;
        let legacy = self.legacy_of(shortcut)?;
        Some(match &shortcut.manifest {
            None => Manifest::from_legacy(shortcut, &legacy),
            Some(stored) => {
                let mut manifest = stored.clone();
                if shortcut.kind == ShortcutKind::Native {
                    // A native shortcut has no profile; compare the rest.
                    let mut mirror = manifest.legacy();
                    mirror.profile = legacy.profile.clone();
                    if mirror != legacy {
                        manifest.take_legacy(&legacy);
                        manifest.profile = None;
                    }
                } else if manifest.legacy() != legacy {
                    manifest.take_legacy(&legacy);
                }
                manifest
            }
        })
    }

    /// The manifest of a shortcut: the stored one, brought in step with the
    /// classic fields.
    pub fn manifest_of(&self, id: Uuid) -> Result<Manifest, ManifestError> {
        self.reconciled_manifest(id)
            .ok_or(ManifestError::ShortcutNotFound)
    }

    /// Whether a page panel for `url` under `profile_id` gets browser-like page
    /// zoom (`window.pinchZoom`). The panel belongs to the web shortcuts that
    /// open the same address with the same profile; it is on unless one of
    /// them turned it off, and a panel no shortcut owns (a plain address, an
    /// API-opened panel) is on.
    pub fn pinch_zoom_for(&self, url: &str, profile_id: Uuid) -> bool {
        let Ok(wanted) = validate_web_url(url) else {
            return true;
        };
        self.shortcuts
            .iter()
            .filter(|(_, s)| s.kind != ShortcutKind::Native && s.profile_id == profile_id)
            .filter(|(_, s)| validate_web_url(&s.url).is_ok_and(|own| own == wanted))
            .all(|(id, _)| {
                self.manifest_of(*id)
                    .map_or(true, |manifest| manifest.window.pinch_zoom)
            })
    }

    /// Whether the host keeps an offline copy for a page panel for `url` under
    /// `profile_id` (`window.offlineCache`). Only apps and shortcuts have the
    /// setting: the panel belongs to the web shortcuts that open the same address
    /// with the same profile, and the copy is kept unless one of them turned it
    /// off. A panel no shortcut owns (a plain address, an API-opened panel) keeps
    /// no copy.
    pub fn offline_cache_for(&self, url: &str, profile_id: Uuid) -> bool {
        let Ok(wanted) = validate_web_url(url) else {
            return false;
        };
        let mut owners = self
            .shortcuts
            .iter()
            .filter(|(_, s)| s.kind != ShortcutKind::Native && s.profile_id == profile_id)
            .filter(|(_, s)| validate_web_url(&s.url).is_ok_and(|own| own == wanted))
            .peekable();
        owners.peek().is_some()
            && owners.all(|(id, _)| {
                self.manifest_of(*id)
                    .map_or(true, |manifest| manifest.window.offline_cache)
            })
    }

    /// Creates (`target` is `None`) or replaces a shortcut from a manifest.
    /// Nothing changes when anything fails, so no stray profile is left.
    pub fn apply_manifest(
        &mut self,
        target: Option<Uuid>,
        mut manifest: Manifest,
    ) -> Result<Uuid, ManifestError> {
        let mut next = self.clone();
        if let Some(id) = target {
            let existing = next
                .shortcuts
                .get(&id)
                .ok_or(ManifestError::ShortcutNotFound)?;
            let native = existing.kind == ShortcutKind::Native;
            if native != manifest.native.is_some() {
                return Err(ManifestError::Invalid(vec![Problem {
                    pointer: if native { "/native" } else { "/url" }.into(),
                    message: "a shortcut cannot change between a website and a native app".into(),
                }]));
            }
            if manifest.profile.is_none() && !manifest.isolated && !native {
                manifest.profile = next
                    .profiles
                    .get(&existing.profile_id)
                    .map(|p| p.name.clone());
            }
        }
        let id = match (&manifest.native, target) {
            (Some(native), None) => {
                next.create_native_shortcut(&manifest.name, native.clone())?
                    .id
            }
            (Some(_), Some(id)) => id,
            (None, _) => {
                if manifest.isolated {
                    manifest.profile = Some(next.create_app_profile(&manifest.name)?.name.clone());
                    manifest.isolated = false;
                }
                let profile = manifest.profile.clone();
                let profile_id = next
                    .resolve_profile(profile.as_deref())
                    .map_err(|_| ManifestError::ProfileNotFound)?
                    .id;
                manifest.profile = Some(next.profiles[&profile_id].name.clone());
                match target {
                    Some(id) => id,
                    None => {
                        next.create_shortcut(&manifest.name, &manifest.url, profile.as_deref())?
                            .id
                    }
                }
            }
        };
        let profile_id = match manifest.native {
            Some(_) => next.shortcuts[&id].profile_id,
            None => next.resolve_profile(manifest.profile.as_deref())?.id,
        };
        let legacy = manifest.legacy();
        let record = next.shortcuts.get_mut(&id).expect("shortcut exists");
        record.name = legacy.name;
        if manifest.native.is_none() {
            record.url = legacy.url;
            record.profile_id = profile_id;
        } else {
            record.native = manifest.native.clone();
        }
        record.fullscreen = legacy.fullscreen;
        record.icon = legacy.icon;
        record.icon_id = legacy.icon_id;
        record.dashboard = legacy.dashboard;
        record.theme_color = legacy.theme_color;
        record.standalone = legacy.standalone;
        record.show_address_bar = legacy.show_address_bar;
        record.manifest = Some(manifest);
        *self = next;
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(value: Value) -> Result<Manifest, Vec<Problem>> {
        Manifest::parse(&value)
    }

    fn pointers(value: Value) -> Vec<String> {
        parse(value)
            .unwrap_err()
            .into_iter()
            .map(|p| p.pointer)
            .collect()
    }

    #[test]
    fn a_minimal_manifest_gets_every_default() {
        let m = parse(json!({ "name": "Acme", "url": "https://app.example.com" })).unwrap();
        assert_eq!(m.display, Display::default());
        assert!(m.shortcuts.is_empty() && m.permissions.is_empty() && m.theme.is_none());
        let again = Manifest::parse(&m.to_value()).unwrap();
        assert_eq!(again, m, "the full form parses back to the same manifest");
    }

    #[test]
    fn chrome_and_zoom_keys_default_to_on_and_explicit_values_win() {
        let m = parse(json!({ "name": "Acme", "url": "https://app.example.com" })).unwrap();
        let d = &m.display;
        assert!(d.auto_hide_sidebar && d.auto_hide_header && d.reveal_on_edge);
        assert!(d.hide_window_controls && d.hide_panel_icons && m.window.pinch_zoom);
        assert!(!d.standalone && !d.address_bar && !d.fullscreen && !d.start_minimized);
        // A manifest saved before these keys existed keeps what it spelled out
        // and takes the new defaults only for the keys it lacks.
        let old = parse(json!({
            "name": "Acme", "url": "https://app.example.com",
            "display": { "autoHideSidebar": false, "autoHideHeader": false },
            "window": { "closeToTray": true }
        }))
        .unwrap();
        assert!(!old.display.auto_hide_sidebar && !old.display.auto_hide_header);
        assert!(old.display.reveal_on_edge && old.display.hide_window_controls);
        assert!(old.display.hide_panel_icons && old.window.pinch_zoom && old.window.close_to_tray);
        let off = parse(json!({
            "name": "Acme", "url": "https://app.example.com",
            "display": { "revealOnEdge": false, "hideWindowControls": false, "hidePanelIcons": false },
            "window": { "pinchZoom": false }
        }))
        .unwrap();
        assert!(!off.display.reveal_on_edge && !off.display.hide_window_controls);
        assert!(!off.display.hide_panel_icons && !off.window.pinch_zoom);
        let again = Manifest::parse(&off.to_value()).unwrap();
        assert_eq!(again, off, "explicit false survives a round trip");
        assert_eq!(
            pointers(
                json!({ "name": "a", "url": "https://a.example.com", "window": { "pinchZoom": "yes" } })
            ),
            ["/window/pinchZoom"]
        );
        assert_eq!(
            pointers(
                json!({ "name": "a", "url": "https://a.example.com", "display": { "revealOnEdge": 1 } })
            ),
            ["/display/revealOnEdge"]
        );
    }

    #[test]
    fn schema_defaults_match_the_parser_defaults() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../contracts/manifest.schema.json");
        let schema: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let m = parse(json!({ "name": "Acme", "url": "https://app.example.com" })).unwrap();
        let full = m.to_value();
        for group in ["display", "window"] {
            for (key, field) in schema["properties"][group]["properties"]
                .as_object()
                .unwrap()
            {
                if let Some(default) = field.get("default") {
                    assert_eq!(&full[group][key], default, "{group}.{key}");
                }
            }
        }
    }

    #[test]
    fn a_panel_zooms_like_a_browser_unless_its_app_turned_it_off() {
        let (mut state, id) = state_with_shortcut();
        let url = state.shortcuts[&id].url.clone();
        let profile = state.shortcuts[&id].profile_id;
        assert!(state.pinch_zoom_for(&url, profile), "on by default");
        let mut manifest = state.manifest_of(id).unwrap();
        manifest.window.pinch_zoom = false;
        state.shortcuts.get_mut(&id).unwrap().manifest = Some(manifest);
        assert!(
            !state.pinch_zoom_for(&url, profile),
            "the app turned it off"
        );
        assert!(
            !state.pinch_zoom_for(url.trim_end_matches('/'), profile),
            "same address, normalized"
        );
        assert!(
            state.pinch_zoom_for("https://other.example.com", profile),
            "another address"
        );
        assert!(
            state.pinch_zoom_for(&url, Uuid::new_v4()),
            "another profile"
        );
        assert!(state.pinch_zoom_for("not a url", profile));
    }

    #[test]
    fn an_app_keeps_an_offline_copy_unless_it_turned_it_off() {
        let (mut state, id) = state_with_shortcut();
        let url = state.shortcuts[&id].url.clone();
        let profile = state.shortcuts[&id].profile_id;
        assert!(state.offline_cache_for(&url, profile), "on by default");
        assert!(
            !state.offline_cache_for("https://other.example.com", profile),
            "a plain address is no app: no copy"
        );
        assert!(
            !state.offline_cache_for(&url, Uuid::new_v4()),
            "another profile"
        );
        assert!(!state.offline_cache_for("not a url", profile));
        let mut manifest = state.manifest_of(id).unwrap();
        manifest.window.offline_cache = false;
        state.shortcuts.get_mut(&id).unwrap().manifest = Some(manifest);
        assert!(!state.offline_cache_for(&url, profile), "turned off");
        assert!(
            !state.offline_cache_for(url.trim_end_matches('/'), profile),
            "same address, normalized"
        );
    }

    #[test]
    fn the_offline_switch_is_a_validated_window_flag() {
        let m = parse(json!({ "name": "a", "url": "https://a.example.com" })).unwrap();
        assert!(m.window.offline_cache && m.to_value()["window"]["offlineCache"] == json!(true));
        let off = parse(json!({
            "name": "a", "url": "https://a.example.com", "window": { "offlineCache": false }
        }))
        .unwrap();
        assert!(!off.window.offline_cache);
        assert_eq!(
            pointers(json!({
                "name": "a", "url": "https://a.example.com", "window": { "offlineCache": "yes" }
            })),
            ["/window/offlineCache"]
        );
    }

    #[test]
    fn name_and_url_are_required_and_problems_carry_pointers() {
        assert_eq!(pointers(json!({})), ["/name", "/url"]);
        assert_eq!(pointers(json!([])), [""]);
        let bad = pointers(json!({
            "name": "x", "url": "ftp://example.com", "themeColor": "blue",
            "display": { "addressBar": "yes", "sidebar": true },
            "window": { "width": 20 }, "permissions": ["Bad Name"]
        }));
        for expected in [
            "/url",
            "/themeColor",
            "/display/addressBar",
            "/display/sidebar",
            "/window/width",
            "/permissions/0",
        ] {
            assert!(bad.contains(&expected.to_owned()), "{expected} in {bad:?}");
        }
    }

    #[test]
    fn unknown_top_level_keys_round_trip_but_nested_unknowns_are_rejected() {
        let input = json!({
            "name": "Acme", "url": "https://app.example.com",
            "x-future": { "a": [1, 2, 3] }, "extensions": { "free": "form" }
        });
        let m = parse(input.clone()).unwrap();
        let out = m.to_value();
        assert_eq!(out["x-future"], input["x-future"]);
        assert_eq!(out["extensions"], input["extensions"]);
        assert_eq!(Manifest::parse(&out).unwrap(), m);
        assert!(parse(
            json!({ "name": "a", "url": "https://a.example.com", "window": { "depth": 1 } })
        )
        .is_err());
    }

    #[test]
    fn shortcut_keys_are_normalized_and_actions_checked() {
        let m = parse(json!({
            "name": "a", "url": "https://a.example.com",
            "shortcuts": [
                { "key": "ctrl+shift+r", "action": "reload" },
                { "key": "f11", "action": "fullscreen" },
                { "key": "alt+left", "action": "back" },
                { "key": "Mod+K", "action": "navigate:/search?q=a" }
            ]
        }))
        .unwrap();
        let keys: Vec<_> = m.shortcuts.iter().map(|b| b.key.as_str()).collect();
        assert_eq!(keys, ["Ctrl+Shift+R", "F11", "Alt+Left", "Mod+K"]);
        for (key, action) in [
            ("R", "reload"),
            ("Ctrl+R", "explode"),
            ("Ctrl+R", "navigate:https://evil.example.com"),
            ("Ctrl+R", "navigate://evil.example.com"),
            ("Ctrl+Ctrl+R", "reload"),
            ("Mod+Ctrl+R", "reload"),
            ("Ctrl+F25", "reload"),
        ] {
            let pointers = pointers(json!({
                "name": "a", "url": "https://a.example.com",
                "shortcuts": [{ "key": key, "action": action }]
            }));
            assert!(pointers[0].starts_with("/shortcuts/0/"), "{key} {action}");
        }
        let twice = pointers(json!({
            "name": "a", "url": "https://a.example.com",
            "shortcuts": [{ "key": "Ctrl+R", "action": "reload" }, { "key": "ctrl+r", "action": "back" }]
        }));
        assert_eq!(twice, ["/shortcuts/1/key"]);
    }

    #[test]
    fn the_theme_follows_the_theme_api_rules() {
        let ok = parse(json!({
            "name": "a", "url": "https://a.example.com",
            "theme": { "mode": "dark", "tokens": { "--accent": "#f60" } }
        }))
        .unwrap();
        assert_eq!(ok.theme.unwrap().tokens["--accent"], "#f60");
        let bad = pointers(json!({
            "name": "a", "url": "https://a.example.com",
            "theme": { "tokens": { "--accent": "url(https://evil.example.com/a.png)" } }
        }));
        assert_eq!(bad, ["/theme"]);
    }

    #[test]
    fn icons_take_a_data_url_or_an_http_url() {
        let data = "data:image/png;base64,iVBORw0KGgo=";
        assert!(
            parse(json!({ "name": "a", "url": "https://a.example.com", "icon": data })).is_ok()
        );
        assert!(parse(json!({ "name": "a", "url": "https://a.example.com", "icon": "https://a.example.com/i.png" })).is_ok());
        assert_eq!(
            pointers(
                json!({ "name": "a", "url": "https://a.example.com", "icon": "javascript:alert(1)" })
            ),
            ["/icon"]
        );
        assert_eq!(
            pointers(
                json!({ "name": "a", "url": "https://a.example.com", "icon": "data:text/html;base64,AAAA" })
            ),
            ["/icon"]
        );
    }

    #[test]
    fn merge_patch_follows_rfc_7396() {
        let mut target = json!({ "a": { "b": 1, "c": 2 }, "d": [1], "e": 5 });
        merge_patch(
            &mut target,
            &json!({ "a": { "b": null, "x": 9 }, "d": [2, 3], "e": null }),
        );
        assert_eq!(target, json!({ "a": { "c": 2, "x": 9 }, "d": [2, 3] }));
    }

    fn state_with_shortcut() -> (PersistedState, Uuid) {
        let mut state = PersistedState::default();
        let id = state
            .create_app_shortcut(crate::NewShortcut {
                name: "Acme Mail".into(),
                url: "https://mail.example.com".into(),
                fullscreen: true,
                theme_color: Some("#abc".into()),
                standalone: true,
                show_address_bar: true,
                ..Default::default()
            })
            .unwrap()
            .id;
        (state, id)
    }

    #[test]
    fn existing_shortcuts_get_a_manifest_with_every_old_field_mapped_one_to_one() {
        let (mut state, id) = state_with_shortcut();
        assert!(state.shortcuts[&id].manifest.is_none());
        assert!(state.reconcile_manifests());
        assert!(
            !state.reconcile_manifests(),
            "reconciling twice changes nothing"
        );
        let m = state.manifest_of(id).unwrap();
        assert_eq!(m.name, "Acme Mail");
        assert_eq!(m.url, "https://mail.example.com/");
        assert_eq!(m.theme_color.as_deref(), Some("#abc"));
        assert!(m.display.fullscreen && m.display.standalone && m.display.address_bar);
        assert_eq!(m.profile.as_deref(), Some("default"));
        assert_eq!(m.legacy().name, state.shortcuts[&id].name);
    }

    #[test]
    fn an_older_client_changing_a_field_reaches_the_manifest() {
        let (mut state, id) = state_with_shortcut();
        state.reconcile_manifests();
        state.shortcuts.get_mut(&id).unwrap().show_address_bar = false;
        state.shortcuts.get_mut(&id).unwrap().name = "Renamed".into();
        let m = state.manifest_of(id).unwrap();
        assert_eq!((m.name.as_str(), m.display.address_bar), ("Renamed", false));
        assert!(state.reconcile_manifests());
        assert_eq!(
            state.shortcuts[&id].manifest.as_ref().unwrap().name,
            "Renamed"
        );
    }

    #[test]
    fn applying_a_manifest_updates_the_classic_fields_and_keeps_unknown_keys() {
        let (mut state, id) = state_with_shortcut();
        let manifest = parse(json!({
            "name": "Mail 2", "url": "https://mail2.example.com", "isolated": true,
            "display": { "addressBar": false, "autoHideSidebar": true },
            "shortcuts": [{ "key": "Ctrl+R", "action": "reload" }],
            "x-future": 1
        }))
        .unwrap();
        state.apply_manifest(Some(id), manifest).unwrap();
        let shortcut = &state.shortcuts[&id];
        assert_eq!(shortcut.name, "Mail 2");
        assert!(!shortcut.show_address_bar);
        assert_eq!(state.profiles[&shortcut.profile_id].name, "app-mail-2");
        let stored = state.manifest_of(id).unwrap();
        assert_eq!(stored.profile.as_deref(), Some("app-mail-2"));
        assert!(
            !stored.isolated,
            "isolated is an instruction, the profile name is the state"
        );
        assert_eq!(stored.to_value()["x-future"], 1);
        assert!(state.manifest_of(Uuid::new_v4()).is_err());
    }

    #[test]
    fn a_failed_apply_changes_nothing() {
        let (mut state, id) = state_with_shortcut();
        let before = state.clone();
        let manifest =
            parse(json!({ "name": "x", "url": "https://x.example.com", "profile": "nope" }))
                .unwrap();
        assert_eq!(
            state.apply_manifest(Some(id), manifest.clone()),
            Err(ManifestError::ProfileNotFound)
        );
        assert_eq!(
            state.apply_manifest(None, manifest),
            Err(ManifestError::ProfileNotFound)
        );
        assert_eq!(state, before);
    }

    #[test]
    fn templates_need_a_url_and_accept_overrides() {
        for template in builtin_templates() {
            let m = manifest_from_template(template.id, &json!({ "url": "https://t.example.com" }));
            assert!(m.is_ok(), "{}", template.id);
        }
        assert!(matches!(
            manifest_from_template("web-app", &json!({})),
            Err(TemplateError::Invalid(_))
        ));
        assert_eq!(
            manifest_from_template("nope", &json!({})),
            Err(TemplateError::Unknown)
        );
        let kiosk = manifest_from_template(
            "kiosk",
            &json!({ "url": "https://k.example.com", "display": { "autoHideHeader": false } }),
        )
        .unwrap();
        assert!(kiosk.display.auto_hide_sidebar && !kiosk.display.auto_hide_header);
    }

    #[test]
    fn a_native_manifest_has_no_url_or_profile() {
        let mut state = PersistedState::default();
        let m = parse(json!({ "name": "Editor", "native": { "exePath": "C:/Apps/editor.exe" } }))
            .unwrap();
        let id = state.apply_manifest(None, m).unwrap();
        let view = state.manifest_of(id).unwrap();
        assert!(view.url.is_empty() && view.profile.is_none() && view.native.is_some());
        assert!(parse(json!({ "name": "Editor", "url": "https://a.example.com", "native": { "exePath": "x" } })).is_err());
    }

    #[test]
    fn the_json_schema_lists_exactly_the_keys_the_parser_knows() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../contracts/manifest.schema.json");
        let schema: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let mut documented: Vec<&str> = schema["properties"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let mut known = KNOWN_KEYS.to_vec();
        documented.sort_unstable();
        known.sort_unstable();
        assert_eq!(documented, known);
    }

    /// Every field the UI and the autocomplete show must describe itself, so a new field
    /// needs no shell code: a title, a description, a group, and a default for every toggle.
    #[test]
    fn every_schema_field_carries_what_the_generated_ui_needs() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../contracts/manifest.schema.json");
        let schema: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let groups: Vec<&str> = schema["x-groups"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| g["id"].as_str().unwrap())
            .collect();
        fn walk(node: &Value, path: &str, groups: &[&str], top: bool, problems: &mut Vec<String>) {
            for (key, field) in node["properties"].as_object().into_iter().flatten() {
                let at = format!("{path}/{key}");
                for needed in ["title", "description"] {
                    if field
                        .get(needed)
                        .and_then(Value::as_str)
                        .is_none_or(str::is_empty)
                    {
                        problems.push(format!("{at}: missing {needed}"));
                    }
                }
                if field["type"] == "boolean"
                    && (field.get("default").is_none() || field["x-widget"] != "toggle")
                {
                    problems.push(format!(
                        "{at}: a boolean needs a default and x-widget toggle"
                    ));
                }
                if top && field["x-widget"] != "hidden" {
                    match field.get("x-group").and_then(Value::as_str) {
                        Some(group) if groups.contains(&group) => {}
                        other => problems.push(format!("{at}: x-group {other:?} is not declared")),
                    }
                }
                if field["type"] == "object" {
                    walk(field, &at, groups, false, problems);
                }
            }
        }
        let mut problems = Vec::new();
        walk(&schema, "", &groups, true, &mut problems);
        assert!(problems.is_empty(), "{problems:#?}");
    }
}
