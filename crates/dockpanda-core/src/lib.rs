//! Domain model and persistence for DockPanda. This crate has no GUI or OS dependencies.

mod store;

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};
pub use store::{Store, StoreError};
use thiserror::Error;
use url::Url;
use uuid::Uuid;

pub const STORE_VERSION: u32 = 1;
pub const DEFAULT_PROFILE_NAME: &str = "default";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Profile {
    pub id: Uuid,
    pub name: String,
    /// Separate persistent webview data directory, keyed by stable ID rather than display name.
    pub data_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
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
}

impl Default for PersistedState {
    fn default() -> Self {
        let id = Uuid::new_v4();
        let profile = Profile {
            id,
            name: DEFAULT_PROFILE_NAME.into(),
            data_dir: PathBuf::from("profiles").join(id.to_string()),
        };
        Self {
            schema_version: STORE_VERSION,
            profiles: [(id, profile)].into(),
            shortcuts: BTreeMap::new(),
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
                data_dir: PathBuf::from("profiles").join(id.to_string()),
            },
        );
        Ok(self.profiles.get(&id).expect("inserted profile"))
    }

    pub fn resolve_profile(&self, name: Option<&str>) -> Result<&Profile, DomainError> {
        self.profile_by_name(name.unwrap_or(DEFAULT_PROFILE_NAME))
            .ok_or(DomainError::ProfileNotFound)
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
    fn profiles_have_stable_ids_and_distinct_storage() {
        let mut state = PersistedState::default();
        let default = state.resolve_profile(None).unwrap().clone();
        let office = state.create_profile("office").unwrap().clone();
        assert_ne!(default.id, office.id);
        assert_ne!(default.data_dir, office.data_dir);
        assert_eq!(state.profile_by_name("OFFICE").unwrap().id, office.id);
        assert_eq!(
            state.create_profile("office"),
            Err(DomainError::DuplicateProfile)
        );
    }
}
