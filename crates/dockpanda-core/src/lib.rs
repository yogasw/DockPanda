//! Domain model and persistence for DockPanda. This crate has no GUI or OS dependencies.

pub mod apps;
pub mod chrome;
mod connect;
mod deeplink;
pub mod manifest;
pub mod native;
pub mod os_shortcut;
pub mod permissions;
mod store;
pub mod theme;
pub mod update;

pub use connect::{
    hash_token, local_origin, new_grant_token, normalize_scopes, unix_now, validate_connect_name,
    ConnectBroker, ConnectError, ConnectKind, ConnectRequest, ConnectStatus, Grant,
    DENY_COOLDOWN_SECS, KNOWN_SCOPES, LOCAL_ORIGIN_PREFIX, MAX_GRANTS, REQUEST_TTL_SECS,
    SCOPE_APPS_LAUNCH,
};
pub use deeplink::{link_from_args, parse_open_link, LinkError, OpenLink, LINK_SCHEME};
pub use manifest::{
    builtin_templates, manifest_from_template, merge_patch, Manifest, ManifestError, Problem,
    Template, TemplateError, MANIFEST_SCHEMA,
};
pub use native::{NativeApp, NativeRect, NativeTarget, NativeWindow};
pub use permissions::{
    is_known_scope, page_origin, scope_for_op, Access, OriginPermission, Policy, ScopeAnswer,
    MAX_ORIGINS,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub use store::{Store, StoreError};
pub use theme::{Theme, ThemeError, ThemeMode};
use thiserror::Error;
use url::Url;
use uuid::Uuid;

pub const STORE_VERSION: u32 = 1;
pub const DEFAULT_PROFILE_NAME: &str = "default";
/// Upper bound on a stored shortcut icon (the whole `data:` URL).
pub const MAX_ICON_BYTES: usize = 256 * 1024;
const ICON_PREFIXES: [&str; 5] = [
    "data:image/png;base64,",
    "data:image/svg+xml;base64,",
    "data:image/webp;base64,",
    "data:image/x-icon;base64,",
    "data:image/vnd.microsoft.icon;base64,",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Profile {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Shortcut {
    pub id: Uuid,
    pub name: String,
    pub url: String,
    /// The app's default profile: what opens when no other is chosen.
    pub profile_id: Uuid,
    /// Every profile this app holds, like the profiles of a browser: the user
    /// picks one when opening it. Always contains `profile_id`. Saved state
    /// from before per-app profiles has none; [`PersistedState::reconcile_app_profiles`]
    /// fills it in on load.
    #[serde(default)]
    pub profile_ids: Vec<Uuid>,
    #[serde(default)]
    pub fullscreen: bool,
    #[serde(default)]
    pub icon_id: Option<String>,
    /// Opens the page with the dashboard bridge (`window.__DOCKPANDA__`) when
    /// its origin is a paired website.
    #[serde(default)]
    pub dashboard: bool,
    /// Site icon as a `data:` URL (png, svg, webp or ico, at most
    /// [`MAX_ICON_BYTES`]). Validated with [`validate_icon`].
    #[serde(default)]
    pub icon: Option<String>,
    /// Theme color of the site (`#rgb` or `#rrggbb`).
    #[serde(default)]
    pub theme_color: Option<String>,
    /// Opens the page as an installed app: the dashboard decides the chrome
    /// (no address bar) where the host supports it.
    #[serde(default)]
    pub standalone: bool,
    /// Shows the address bar for this app in the built-in shell. Off by
    /// default: an installed app feels like an app, not a browser tab.
    #[serde(default)]
    pub show_address_bar: bool,
    /// `web` opens `url` in a page panel; `native` embeds a desktop app's
    /// window found through `native`. Saved state without a kind is `web`.
    #[serde(default)]
    pub kind: ShortcutKind,
    /// What a `native` shortcut reopens. `url` stays empty for those.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native: Option<NativeTarget>,
    /// The app manifest, the source of truth for this shortcut's settings. The
    /// fields above mirror it so older clients keep working
    /// ([`PersistedState::reconcile_manifests`] keeps both in step).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<Manifest>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ShortcutKind {
    #[default]
    Web,
    Native,
}

/// Everything the launcher can set when it saves a site, in one place so the
/// built-in shell and the HTTP API validate the same way.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewShortcut {
    pub name: String,
    pub url: String,
    pub profile: Option<String>,
    pub fullscreen: bool,
    pub icon: Option<String>,
    pub theme_color: Option<String>,
    pub standalone: bool,
    pub show_address_bar: bool,
    /// Creates a profile of its own (`app-<slug>`) and uses it; cannot be
    /// combined with `profile`.
    pub isolated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowRequest {
    pub url: String,
    #[serde(default)]
    pub profile: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpenedWindow {
    #[serde(rename = "windowId")]
    pub window_id: String,
    pub profile: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PersistedState {
    pub schema_version: u32,
    pub profiles: BTreeMap<Uuid, Profile>,
    pub shortcuts: BTreeMap<Uuid, Shortcut>,
    /// Legacy paired-websites list. Read only to migrate into `grants`
    /// ([`PersistedState::migrate_allowed_origins`]); never written back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_origins: Vec<String>,
    /// Sites and apps the user allowed to use the local API, one per origin.
    #[serde(default)]
    pub grants: Vec<Grant>,
    /// What the user decided per page origin for the in-app SDK bridge.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub origin_permissions: Vec<permissions::OriginPermission>,
    /// Desktop window behavior the user (or a connected app) chose.
    #[serde(default)]
    pub settings: Settings,
    /// The look a connected app set for the shell; `None` keeps the built-in one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<Theme>,
}

/// App-wide window behavior. Both options only matter on the desktop host.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Closing the main window hides it to the system tray instead of quitting.
    pub close_to_tray: bool,
    /// The main window stays hidden (in the tray) when the app starts.
    pub start_minimized: bool,
    /// Windows only: keep the native title bar instead of DockPanda's own, which is drawn inside
    /// the shell header. The host reads it when the window is created, so it applies after a restart.
    pub system_title_bar: bool,
}

impl Default for PersistedState {
    fn default() -> Self {
        let id = Uuid::new_v4();
        let profile = Profile {
            id,
            name: DEFAULT_PROFILE_NAME.into(),
        };
        Self {
            schema_version: STORE_VERSION,
            profiles: [(id, profile)].into(),
            shortcuts: BTreeMap::new(),
            allowed_origins: Vec::new(),
            grants: Vec::new(),
            origin_permissions: Vec::new(),
            settings: Settings::default(),
            theme: None,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("URL must be an absolute HTTP or HTTPS URL")]
    InvalidUrl,
    #[error("profile name is empty or invalid")]
    InvalidProfileName,
    #[error("profile already exists")]
    DuplicateProfile,
    #[error("profile was not found")]
    ProfileNotFound,
    #[error("shortcut name is empty or invalid")]
    InvalidShortcutName,
    #[error("shortcut was not found")]
    ShortcutNotFound,
    #[error("origin must be an HTTP or HTTPS scheme and host, like https://app.example.com")]
    InvalidOrigin,
    #[error("too many connected apps")]
    TooManyGrants,
    #[error("too many remembered origins")]
    TooManyOrigins,
    #[error("app name must be 1 to 64 characters without control characters")]
    InvalidConnectName,
    #[error("the app does not hold that profile")]
    ProfileNotInApp,
    #[error("an app keeps at least one profile")]
    LastAppProfile,
    #[error("unknown permission scope")]
    InvalidScope,
    #[error("icon must be a base64 data: URL of a png, svg, webp or ico image, at most 256 KB")]
    InvalidIcon,
    #[error("theme color must look like #rgb or #rrggbb")]
    InvalidThemeColor,
    #[error("isolated and profile cannot be used together")]
    ProfileConflict,
    #[error("native app target needs an executable path and an optional window title, without control characters")]
    InvalidNativeTarget,
}

/// Checks a shortcut icon: a base64 `data:` URL with an allowed image type and
/// a bounded size. Returns it unchanged.
pub fn validate_icon(icon: &str) -> Result<&str, DomainError> {
    let prefix = ICON_PREFIXES
        .iter()
        .find(|prefix| icon.starts_with(*prefix))
        .ok_or(DomainError::InvalidIcon)?;
    let body = &icon[prefix.len()..];
    if icon.len() > MAX_ICON_BYTES
        || body.is_empty()
        || !body
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
    {
        return Err(DomainError::InvalidIcon);
    }
    Ok(icon)
}

/// Checks a theme color and returns it lower-cased.
pub fn validate_theme_color(color: &str) -> Result<String, DomainError> {
    let color = color.trim();
    let digits = color
        .strip_prefix('#')
        .ok_or(DomainError::InvalidThemeColor)?;
    if !matches!(digits.len(), 3 | 6) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(DomainError::InvalidThemeColor);
    }
    Ok(color.to_ascii_lowercase())
}

fn slugify(name: &str) -> String {
    let mut slug = String::new();
    for ch in name.chars() {
        if ch.is_alphanumeric() {
            slug.extend(ch.to_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "app".into()
    } else {
        // Profile names are capped at 64 bytes; "app-" takes four and a clash
        // suffix a few more.
        let mut out = String::new();
        for ch in slug.chars() {
            if out.len() + ch.len_utf8() > 48 {
                break;
            }
            out.push(ch);
        }
        out.trim_end_matches('-').to_owned()
    }
}

/// Normalizes a website origin ("https://Example.com:443/" → "https://example.com").
/// Rejects paths, queries, fragments and credentials so a pairing always means
/// exactly one origin.
pub fn normalize_origin(raw: &str) -> Result<String, DomainError> {
    let raw = raw.trim();
    let url = Url::parse(raw).map_err(|_| DomainError::InvalidOrigin)?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !matches!(url.path(), "" | "/")
    {
        return Err(DomainError::InvalidOrigin);
    }
    Ok(url.origin().ascii_serialization())
}

pub fn validate_web_url(raw: &str) -> Result<Url, DomainError> {
    let url = Url::parse(raw).map_err(|_| DomainError::InvalidUrl)?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(DomainError::InvalidUrl);
    }
    Ok(url)
}

impl PersistedState {
    pub fn profile_by_name(&self, name: &str) -> Option<&Profile> {
        self.profiles
            .values()
            .find(|p| p.name.eq_ignore_ascii_case(name))
    }

    pub fn create_profile(&mut self, name: &str) -> Result<&Profile, DomainError> {
        let name = name.trim();
        if name.is_empty() || name.len() > 64 || name.chars().any(char::is_control) {
            return Err(DomainError::InvalidProfileName);
        }
        if self.profile_by_name(name).is_some() {
            return Err(DomainError::DuplicateProfile);
        }
        let id = Uuid::new_v4();
        self.profiles.insert(
            id,
            Profile {
                id,
                name: name.to_owned(),
            },
        );
        Ok(self.profiles.get(&id).expect("inserted profile"))
    }

    /// Creates a profile of its own for an installed app: `app-<slug>`, with
    /// `-2`, `-3`… appended when the name is taken.
    pub fn create_app_profile(&mut self, name: &str) -> Result<&Profile, DomainError> {
        let base = format!("app-{}", slugify(name));
        let mut candidate = base.clone();
        let mut n = 2;
        while self.profile_by_name(&candidate).is_some() {
            candidate = format!("{base}-{n}");
            n += 1;
        }
        self.create_profile(&candidate)
    }

    pub fn resolve_profile(&self, name: Option<&str>) -> Result<&Profile, DomainError> {
        self.profile_by_name(name.unwrap_or(DEFAULT_PROFILE_NAME))
            .ok_or(DomainError::ProfileNotFound)
    }

    pub fn create_shortcut(
        &mut self,
        name: &str,
        url: &str,
        profile_name: Option<&str>,
    ) -> Result<&Shortcut, DomainError> {
        let name = name.trim();
        if name.is_empty() || name.len() > 128 || name.chars().any(char::is_control) {
            return Err(DomainError::InvalidShortcutName);
        }
        let url = validate_web_url(url)?.to_string();
        let profile_id = self.resolve_profile(profile_name)?.id;
        let id = Uuid::new_v4();
        self.shortcuts.insert(
            id,
            Shortcut {
                id,
                name: name.to_owned(),
                url,
                profile_id,
                profile_ids: vec![profile_id],
                fullscreen: false,
                icon_id: None,
                dashboard: false,
                icon: None,
                theme_color: None,
                standalone: false,
                show_address_bar: false,
                kind: ShortcutKind::Web,
                native: None,
                manifest: None,
            },
        );
        Ok(self.shortcuts.get(&id).expect("inserted shortcut"))
    }

    /// Saves a desktop app as a shortcut that reopens its window after a
    /// restart. It uses the default profile; the profile does not apply to
    /// native windows.
    pub fn create_native_shortcut(
        &mut self,
        name: &str,
        target: NativeTarget,
    ) -> Result<&Shortcut, DomainError> {
        target.validate()?;
        let id = self
            .create_shortcut(name, "https://native.invalid/", None)?
            .id;
        let record = self.shortcuts.get_mut(&id).expect("created shortcut");
        record.url = String::new();
        record.kind = ShortcutKind::Native;
        record.native = Some(NativeTarget {
            exe_path: target.exe_path.trim().to_owned(),
            window_title: target.window_title,
        });
        Ok(self.shortcuts.get(&id).expect("created shortcut"))
    }

    /// Saves a site with its app fields. Nothing is changed when any field is
    /// invalid, so a failed call leaves no stray profile behind.
    pub fn create_app_shortcut(&mut self, new: NewShortcut) -> Result<&Shortcut, DomainError> {
        if let Some(icon) = &new.icon {
            validate_icon(icon)?;
        }
        let theme_color = new
            .theme_color
            .as_deref()
            .map(validate_theme_color)
            .transpose()?;
        if new.isolated && new.profile.is_some() {
            return Err(DomainError::ProfileConflict);
        }
        let mut next = self.clone();
        let profile = if new.isolated {
            Some(next.create_app_profile(&new.name)?.name.clone())
        } else {
            new.profile.clone()
        };
        let id = next
            .create_shortcut(&new.name, &new.url, profile.as_deref())?
            .id;
        let record = next.shortcuts.get_mut(&id).expect("created shortcut");
        record.fullscreen = new.fullscreen;
        record.icon = new.icon;
        record.theme_color = theme_color;
        record.standalone = new.standalone;
        record.show_address_bar = new.show_address_bar;
        *self = next;
        Ok(self.shortcuts.get(&id).expect("created shortcut"))
    }

    /// Makes every shortcut's profile list consistent: the default profile is
    /// in it (first when the list was empty), profiles that no longer exist
    /// are dropped, and duplicates go. Returns true when something changed.
    /// This is the migration for state saved before per-app profiles.
    pub fn reconcile_app_profiles(&mut self) -> bool {
        let known: std::collections::HashSet<Uuid> = self.profiles.keys().copied().collect();
        let mut changed = false;
        for shortcut in self.shortcuts.values_mut() {
            let mut next: Vec<Uuid> = Vec::new();
            if !shortcut.profile_ids.contains(&shortcut.profile_id)
                && known.contains(&shortcut.profile_id)
            {
                next.push(shortcut.profile_id);
            }
            for id in &shortcut.profile_ids {
                if known.contains(id) && !next.contains(id) {
                    next.push(*id);
                }
            }
            if next != shortcut.profile_ids {
                shortcut.profile_ids = next;
                changed = true;
            }
        }
        changed
    }

    /// The profiles an app holds, default first.
    pub fn shortcut_profiles(&self, id: Uuid) -> Result<Vec<&Profile>, DomainError> {
        let shortcut = self
            .shortcuts
            .get(&id)
            .ok_or(DomainError::ShortcutNotFound)?;
        let mut ids = vec![shortcut.profile_id];
        ids.extend(
            shortcut
                .profile_ids
                .iter()
                .copied()
                .filter(|p| *p != shortcut.profile_id),
        );
        Ok(ids.iter().filter_map(|p| self.profiles.get(p)).collect())
    }

    /// Gives an app another profile. `label` makes a new one (its name is
    /// `label`, or `<app>-<label>` when another app already uses that name);
    /// `existing` attaches a profile that already exists. Exactly one is used.
    pub fn add_shortcut_profile(
        &mut self,
        id: Uuid,
        label: Option<&str>,
        existing: Option<&str>,
    ) -> Result<&Shortcut, DomainError> {
        let app_name = self
            .shortcuts
            .get(&id)
            .ok_or(DomainError::ShortcutNotFound)?
            .name
            .clone();
        let profile_id = match (label, existing) {
            (Some(label), None) => {
                let label = label.trim();
                let taken = |s: &Self, n: &str| s.profile_by_name(n).is_some();
                let mut name = label.to_owned();
                if taken(self, &name) {
                    name = format!("{}-{}", slugify(&app_name), slugify(label));
                }
                let mut n = 2;
                let base = name.clone();
                while taken(self, &name) && n < 1000 {
                    name = format!("{base}-{n}");
                    n += 1;
                }
                self.create_profile(&name)?.id
            }
            (None, Some(name)) => self.resolve_profile(Some(name))?.id,
            _ => return Err(DomainError::InvalidProfileName),
        };
        let shortcut = self.shortcuts.get_mut(&id).expect("checked above");
        if !shortcut.profile_ids.contains(&profile_id) {
            shortcut.profile_ids.push(profile_id);
        }
        Ok(shortcut)
    }

    /// Takes a profile off an app. The profile itself and its stored data stay.
    /// An app keeps at least one; removing its default makes the next one the default.
    pub fn remove_shortcut_profile(
        &mut self,
        id: Uuid,
        profile_id: Uuid,
    ) -> Result<&Shortcut, DomainError> {
        let shortcut = self
            .shortcuts
            .get_mut(&id)
            .ok_or(DomainError::ShortcutNotFound)?;
        if !shortcut.profile_ids.contains(&profile_id) && shortcut.profile_id != profile_id {
            return Err(DomainError::ProfileNotInApp);
        }
        let remaining: Vec<Uuid> = shortcut
            .profile_ids
            .iter()
            .copied()
            .filter(|p| *p != profile_id)
            .collect();
        let Some(first) = remaining.first().copied() else {
            return Err(DomainError::LastAppProfile);
        };
        if shortcut.profile_id == profile_id {
            shortcut.profile_id = first;
        }
        shortcut.profile_ids = remaining;
        Ok(shortcut)
    }

    /// The profile an app opens with: the default, or the named one when the
    /// app holds it. Opening never changes which profile is the default.
    pub fn profile_for_open(&self, id: Uuid, name: Option<&str>) -> Result<&Profile, DomainError> {
        let shortcut = self
            .shortcuts
            .get(&id)
            .ok_or(DomainError::ShortcutNotFound)?;
        let Some(name) = name else {
            return self
                .profiles
                .get(&shortcut.profile_id)
                .ok_or(DomainError::ProfileNotFound);
        };
        let profile = self.resolve_profile(Some(name))?;
        if profile.id != shortcut.profile_id && !shortcut.profile_ids.contains(&profile.id) {
            return Err(DomainError::ProfileNotInApp);
        }
        Ok(profile)
    }

    /// Changes how the shell presents one app: which profile it uses and
    /// whether its address bar is shown. `None` leaves a field as it is.
    pub fn update_shortcut_view(
        &mut self,
        id: Uuid,
        profile: Option<&str>,
        show_address_bar: Option<bool>,
    ) -> Result<&Shortcut, DomainError> {
        let profile_id = match profile {
            Some(name) => Some(self.resolve_profile(Some(name))?.id),
            None => None,
        };
        let shortcut = self
            .shortcuts
            .get_mut(&id)
            .ok_or(DomainError::ShortcutNotFound)?;
        if let Some(profile_id) = profile_id {
            shortcut.profile_id = profile_id;
            if !shortcut.profile_ids.contains(&profile_id) {
                shortcut.profile_ids.push(profile_id);
            }
        }
        if let Some(value) = show_address_bar {
            shortcut.show_address_bar = value;
        }
        Ok(shortcut)
    }

    /// Initialization script for a dashboard page. It defines
    /// `window.__DOCKPANDA__` only when the page's own origin has a grant, so
    /// no other page ever sees the token.
    pub fn dashboard_bridge_script(&self, endpoint: &str, token: &str, version: &str) -> String {
        let origins: Vec<String> = self
            .grants
            .iter()
            .filter(|g| !g.is_local())
            .map(|g| g.origin.clone())
            .collect();
        dashboard_bridge_script(&origins, endpoint, token, version)
    }

    /// True when a web origin has a grant (it may call the API from a browser page).
    pub fn origin_allowed(&self, origin: &str) -> bool {
        normalize_origin(origin).is_ok_and(|o| self.grants.iter().any(|g| g.origin == o))
    }

    /// Removes a shortcut and returns it, so callers can close its panel.
    pub fn remove_shortcut(&mut self, id: Uuid) -> Result<Shortcut, DomainError> {
        self.shortcuts
            .remove(&id)
            .ok_or(DomainError::ShortcutNotFound)
    }

    pub fn update_shortcut_name(&mut self, id: Uuid, name: &str) -> Result<&Shortcut, DomainError> {
        let name = name.trim();
        if name.is_empty() || name.len() > 128 || name.chars().any(char::is_control) {
            return Err(DomainError::InvalidShortcutName);
        }
        let shortcut = self
            .shortcuts
            .get_mut(&id)
            .ok_or(DomainError::ShortcutNotFound)?;
        shortcut.name = name.to_owned();
        Ok(shortcut)
    }
}

/// Builds the script behind [`PersistedState::dashboard_bridge_script`]. Every
/// value is embedded as a JSON literal; the origin test runs inside the script,
/// before anything is defined, and the object is frozen and not enumerable.
pub fn dashboard_bridge_script(
    origins: &[String],
    endpoint: &str,
    token: &str,
    version: &str,
) -> String {
    let literal = |value: &str| serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into());
    let origins = serde_json::to_string(origins).unwrap_or_else(|_| "[]".into());
    format!(
        "(function(){{\
var paired={origins};\
if(window.top!==window||paired.indexOf(location.origin)===-1)return;\
if(Object.prototype.hasOwnProperty.call(window,'__DOCKPANDA__'))return;\
Object.defineProperty(window,'__DOCKPANDA__',{{value:Object.freeze({{endpoint:{endpoint},token:{token},version:{version}}}),enumerable:false,configurable:false,writable:false}});\
}})();",
        endpoint = literal(endpoint),
        token = literal(token),
        version = literal(version),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_shortcuts_default_to_off_and_the_bridge_checks_the_origin_first() {
        let old: Shortcut = serde_json::from_str(
            r#"{"id":"00000000-0000-0000-0000-000000000001","name":"a","url":"https://example.com/","profileId":"00000000-0000-0000-0000-000000000002"}"#,
        )
        .unwrap();
        assert!(!old.dashboard);
        let mut state = PersistedState::default();
        state
            .upsert_grant("https://wick.example.com", "Wick", hash_token("t"), 1)
            .unwrap();
        let script =
            state.dashboard_bridge_script("http://127.0.0.1:19340/v1", "tok\"</script>", "0.2.0");
        let check = script.find("paired.indexOf(location.origin)").unwrap();
        let define = script.find("defineProperty").unwrap();
        assert!(check < define);
        assert!(script.contains(r#"["https://wick.example.com"]"#));
        assert!(script.contains("Object.freeze"));
        assert!(script.contains("enumerable:false"));
        assert!(script.contains(r#""tok\"</script>""#));
        assert!(!script.contains('\n'));
    }

    #[test]
    fn accepts_only_absolute_http_urls() {
        assert!(validate_web_url("https://example.com/path").is_ok());
        for value in [
            "",
            "example.com",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ftp://example.com",
        ] {
            assert_eq!(validate_web_url(value), Err(DomainError::InvalidUrl));
        }
    }

    #[test]
    fn old_shortcuts_load_without_the_app_fields() {
        let old: Shortcut = serde_json::from_str(
            r#"{"id":"00000000-0000-0000-0000-000000000001","name":"a","url":"https://example.com/","profileId":"00000000-0000-0000-0000-000000000002"}"#,
        )
        .unwrap();
        assert!(old.icon.is_none() && old.theme_color.is_none() && !old.standalone);
        assert!(!old.show_address_bar);
        let json = serde_json::to_value(&old).unwrap();
        assert!(json.get("themeColor").is_some() && json["standalone"] == false);
    }

    #[test]
    fn validates_icons() {
        assert!(validate_icon("data:image/png;base64,iVBORw0KGgo=").is_ok());
        assert!(validate_icon("data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=").is_ok());
        assert!(validate_icon("data:image/webp;base64,UklGRg==").is_ok());
        assert!(validate_icon("data:image/x-icon;base64,AAABAA==").is_ok());
        for bad in [
            "",
            "https://example.com/a.png",
            "data:text/html;base64,PGI+",
            "data:image/gif;base64,R0lG",
            "data:image/png,rawbytes",
            "data:image/png;base64,",
            "data:image/png;base64,a b\"onload=",
            "javascript:alert(1)",
        ] {
            assert_eq!(validate_icon(bad), Err(DomainError::InvalidIcon), "{bad}");
        }
        let big = format!("data:image/png;base64,{}", "A".repeat(MAX_ICON_BYTES));
        assert_eq!(validate_icon(&big), Err(DomainError::InvalidIcon));
        let limit = "data:image/png;base64,";
        let fits = format!("{limit}{}", "A".repeat(MAX_ICON_BYTES - limit.len()));
        assert!(validate_icon(&fits).is_ok());
    }

    #[test]
    fn validates_theme_colors() {
        assert_eq!(validate_theme_color("#FFF").unwrap(), "#fff");
        assert_eq!(validate_theme_color(" #1A2b3C ").unwrap(), "#1a2b3c");
        for bad in [
            "",
            "fff",
            "#ffff",
            "#12345g",
            "red",
            "#",
            "rgb(0,0,0)",
            "#ffffff;x",
        ] {
            assert_eq!(
                validate_theme_color(bad),
                Err(DomainError::InvalidThemeColor),
                "{bad}"
            );
        }
    }

    #[test]
    fn app_profiles_get_unique_slugged_names() {
        let mut state = PersistedState::default();
        assert_eq!(
            state.create_app_profile("Acme Mail!").unwrap().name,
            "app-acme-mail"
        );
        assert_eq!(
            state.create_app_profile("Acme Mail").unwrap().name,
            "app-acme-mail-2"
        );
        assert_eq!(
            state.create_app_profile("acme  mail").unwrap().name,
            "app-acme-mail-3"
        );
        assert_eq!(state.create_app_profile("???").unwrap().name, "app-app");
        assert_eq!(
            state.create_app_profile("Café Ünï").unwrap().name,
            "app-café-ünï"
        );
        assert_eq!(state.profiles.len(), 6);
    }

    #[test]
    fn app_view_changes_profile_and_address_bar() {
        let mut state = PersistedState::default();
        let id = state
            .create_app_shortcut(NewShortcut {
                name: "Acme Mail".into(),
                url: "https://mail.example.com".into(),
                show_address_bar: true,
                ..NewShortcut::default()
            })
            .unwrap()
            .id;
        assert!(state.shortcuts[&id].show_address_bar);
        let work = state.create_profile("work").unwrap().id;
        let moved = state
            .update_shortcut_view(id, Some("work"), Some(false))
            .unwrap();
        assert_eq!(moved.profile_id, work);
        assert!(!moved.show_address_bar);
        // A missing field is left alone, and failures change nothing.
        let kept = state.update_shortcut_view(id, None, None).unwrap().clone();
        assert_eq!(kept.profile_id, work);
        let before = state.clone();
        assert_eq!(
            state.update_shortcut_view(id, Some("nope"), Some(true)),
            Err(DomainError::ProfileNotFound)
        );
        assert_eq!(
            state.update_shortcut_view(Uuid::new_v4(), None, Some(true)),
            Err(DomainError::ShortcutNotFound)
        );
        assert_eq!(state, before);
        let json = serde_json::to_value(&state.shortcuts[&id]).unwrap();
        assert_eq!(json["showAddressBar"], false);
    }

    #[test]
    fn app_shortcuts_validate_everything_before_changing_state() {
        let mut state = PersistedState::default();
        let ok = state
            .create_app_shortcut(NewShortcut {
                name: "Acme Mail".into(),
                url: "https://mail.example.com".into(),
                icon: Some("data:image/png;base64,iVBORw0KGgo=".into()),
                theme_color: Some("#ABC".into()),
                standalone: true,
                isolated: true,
                ..NewShortcut::default()
            })
            .unwrap()
            .clone();
        assert!(ok.standalone && ok.icon.is_some());
        assert_eq!(ok.theme_color.as_deref(), Some("#abc"));
        assert_eq!(state.profiles[&ok.profile_id].name, "app-acme-mail");
        let profiles = state.profiles.len();
        let bad = |new: NewShortcut, state: &mut PersistedState| {
            let before = state.clone();
            assert!(state.create_app_shortcut(new).is_err());
            assert_eq!(*state, before, "a failed call changes nothing");
        };
        let base = NewShortcut {
            name: "X".into(),
            url: "https://x.example.com".into(),
            isolated: true,
            ..NewShortcut::default()
        };
        bad(
            NewShortcut {
                icon: Some("http://e.com/a.png".into()),
                ..base.clone()
            },
            &mut state,
        );
        bad(
            NewShortcut {
                theme_color: Some("red".into()),
                ..base.clone()
            },
            &mut state,
        );
        bad(
            NewShortcut {
                url: "ftp://x".into(),
                ..base.clone()
            },
            &mut state,
        );
        bad(
            NewShortcut {
                profile: Some("default".into()),
                ..base.clone()
            },
            &mut state,
        );
        bad(
            NewShortcut {
                name: " ".into(),
                ..base
            },
            &mut state,
        );
        assert_eq!(state.profiles.len(), profiles);
    }

    #[test]
    fn removes_shortcuts_once() {
        let mut state = PersistedState::default();
        let id = state
            .create_shortcut("wick", "https://wick.example.com", None)
            .unwrap()
            .id;
        let removed = state.remove_shortcut(id).unwrap();
        assert_eq!(removed.name, "wick");
        assert!(state.shortcuts.is_empty());
        assert_eq!(
            state.remove_shortcut(id),
            Err(DomainError::ShortcutNotFound)
        );
    }

    #[test]
    fn old_state_without_origins_still_loads() {
        let json = r#"{"schema_version":1,"profiles":{},"shortcuts":{}}"#;
        let state: PersistedState = serde_json::from_str(json).unwrap();
        assert!(state.allowed_origins.is_empty());
        assert!(state.grants.is_empty());
    }

    #[test]
    fn profiles_have_stable_ids_and_distinct_storage() {
        let mut state = PersistedState::default();
        let default = state.resolve_profile(None).unwrap().clone();
        let office = state.create_profile("office").unwrap().clone();
        assert_ne!(default.id, office.id);
        assert_ne!(default.id, office.id);
        assert_eq!(state.profile_by_name("OFFICE").unwrap().id, office.id);
        assert_eq!(
            state.create_profile("office"),
            Err(DomainError::DuplicateProfile)
        );
    }

    #[test]
    fn settings_default_to_off_and_old_state_files_still_load() {
        let state = PersistedState::default();
        assert_eq!(state.settings, Settings::default());
        assert!(!state.settings.close_to_tray && !state.settings.start_minimized);
        let mut json = serde_json::to_value(&state).unwrap();
        json.as_object_mut().unwrap().remove("settings");
        let old: PersistedState = serde_json::from_value(json).unwrap();
        assert_eq!(old.settings, Settings::default());
        let partial: Settings = serde_json::from_str(r#"{"closeToTray":true}"#).unwrap();
        assert!(partial.close_to_tray && !partial.start_minimized && !partial.system_title_bar);
        let titled: Settings = serde_json::from_str(r#"{"systemTitleBar":true}"#).unwrap();
        assert!(titled.system_title_bar && !titled.close_to_tray);
        assert_eq!(
            serde_json::to_value(titled).unwrap()["systemTitleBar"],
            true
        );
    }

    #[test]
    fn native_shortcuts_round_trip_and_old_state_stays_web() {
        let mut state = PersistedState::default();
        let target = NativeTarget {
            exe_path: " C:\\Tools\\Editor.exe ".into(),
            window_title: Some("notes".into()),
        };
        let shortcut = state
            .create_native_shortcut("Editor", target)
            .unwrap()
            .clone();
        assert_eq!(shortcut.kind, ShortcutKind::Native);
        assert!(shortcut.url.is_empty());
        assert_eq!(
            shortcut.native.as_ref().unwrap().exe_path,
            "C:\\Tools\\Editor.exe"
        );
        let json = serde_json::to_string(&state).unwrap();
        let back: PersistedState = serde_json::from_str(&json).unwrap();
        assert_eq!(back, state);
        assert!(state
            .create_native_shortcut(
                "Bad",
                NativeTarget {
                    exe_path: String::new(),
                    window_title: None
                }
            )
            .is_err());
        let web = state
            .create_shortcut("Site", "https://a.example.com", None)
            .unwrap()
            .clone();
        let mut value = serde_json::to_value(&web).unwrap();
        value.as_object_mut().unwrap().remove("kind");
        let old: Shortcut = serde_json::from_value(value).unwrap();
        assert_eq!(old.kind, ShortcutKind::Web);
        assert!(old.native.is_none());
    }
}
