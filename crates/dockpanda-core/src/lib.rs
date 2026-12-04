//! Domain model and persistence for DockPanda. This crate has no GUI or OS dependencies.

mod deeplink;
mod store;

pub use deeplink::{link_from_args, parse_open_link, LinkError, OpenLink, LINK_SCHEME};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub use store::{Store, StoreError};
use thiserror::Error;
use url::Url;
use uuid::Uuid;

pub const STORE_VERSION: u32 = 1;
pub const DEFAULT_PROFILE_NAME: &str = "default";
/// Upper bound on paired websites, so a bad client cannot grow the state file.
pub const MAX_ALLOWED_ORIGINS: usize = 32;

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
    pub profile_id: Uuid,
    #[serde(default)]
    pub fullscreen: bool,
    #[serde(default)]
    pub icon_id: Option<String>,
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
    /// Websites paired by the user. Only these origins may call the loopback
    /// API from a browser page (CORS). Absent in older state files.
    #[serde(default)]
    pub allowed_origins: Vec<String>,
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
    #[error("too many paired websites")]
    TooManyOrigins,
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
                fullscreen: false,
                icon_id: None,
            },
        );
        Ok(self.shortcuts.get(&id).expect("inserted shortcut"))
    }

    /// Replaces the paired websites. Entries are normalized and deduplicated.
    pub fn set_allowed_origins(&mut self, origins: &[String]) -> Result<&[String], DomainError> {
        let mut out: Vec<String> = Vec::new();
        for raw in origins {
            let origin = normalize_origin(raw)?;
            if !out.contains(&origin) {
                out.push(origin);
            }
        }
        if out.len() > MAX_ALLOWED_ORIGINS {
            return Err(DomainError::TooManyOrigins);
        }
        self.allowed_origins = out;
        Ok(&self.allowed_origins)
    }

    pub fn origin_allowed(&self, origin: &str) -> bool {
        normalize_origin(origin).is_ok_and(|o| self.allowed_origins.contains(&o))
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn pairs_only_clean_origins() {
        let mut state = PersistedState::default();
        let list = state
            .set_allowed_origins(&[
                "https://Wick.Example.com:443/".into(),
                "http://localhost:8080".into(),
                "https://wick.example.com".into(),
            ])
            .unwrap()
            .to_vec();
        assert_eq!(list, ["https://wick.example.com", "http://localhost:8080"]);
        assert!(state.origin_allowed("https://wick.example.com"));
        assert!(!state.origin_allowed("https://evil.example.com"));
        for bad in [
            "wick.example.com",
            "https://wick.example.com/path",
            "https://user@wick.example.com",
            "https://wick.example.com/?q=1",
            "file:///tmp",
            "null",
        ] {
            assert_eq!(
                state.set_allowed_origins(&[bad.into()]),
                Err(DomainError::InvalidOrigin),
                "{bad}"
            );
        }
        let many: Vec<String> = (0..=MAX_ALLOWED_ORIGINS)
            .map(|i| format!("https://h{i}.example.com"))
            .collect();
        assert_eq!(
            state.set_allowed_origins(&many),
            Err(DomainError::TooManyOrigins)
        );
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
}
