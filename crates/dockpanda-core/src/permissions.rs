//! Per-origin permissions for pages that run inside DockPanda.
//!
//! A page calls the SDK through the host bridge and is identified by its real
//! origin. The default for an origin is Allow. The user can flip an origin to
//! Block, and a few sensitive scopes (see [`KNOWN_SCOPES`]) are asked once: the
//! first use shows an Allow / Deny card and the answer is remembered. There are
//! no tokens: the origin is the whole identity.

use crate::{
    connect::{KNOWN_SCOPES, SCOPE_APPS_LAUNCH},
    normalize_origin, unix_now, DomainError, PersistedState,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Upper bound on stored origins, so a bad page cannot grow the state file.
pub const MAX_ORIGINS: usize = 256;

/// What the user decided about a whole origin.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Policy {
    /// The default: the SDK works, sensitive scopes are asked once.
    #[default]
    Allow,
    /// Every SDK call from the origin is refused.
    Block,
}

/// The user's answer to a sensitive scope.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ScopeAnswer {
    Allowed,
    Denied,
}

/// What one origin may do. Stored in the state file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OriginPermission {
    /// Normalized web origin, like `https://app.example.com`.
    pub origin: String,
    #[serde(default)]
    pub policy: Policy,
    /// Answers to sensitive scopes. A scope that is absent has not been asked yet.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scopes: BTreeMap<String, ScopeAnswer>,
    /// Unix seconds.
    pub first_seen_at: u64,
    #[serde(default)]
    pub last_used_at: Option<u64>,
}

/// The verdict for one call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Access {
    Allowed,
    /// The origin is blocked (`origin_blocked`).
    Blocked,
    /// The user denied this scope earlier (`permission_denied`).
    Denied(String),
    /// The scope was never asked: show the card once.
    Ask(String),
}

/// True for a scope name DockPanda knows.
pub fn is_known_scope(scope: &str) -> bool {
    KNOWN_SCOPES.contains(&scope)
}

/// The scope a bridge operation needs, if any. Everything else is plain Allow.
pub fn scope_for_op(op: &str) -> Option<&'static str> {
    match op {
        "installedApps.list" | "installedApps.launch" => Some(SCOPE_APPS_LAUNCH),
        _ => None,
    }
}

/// Normalizes the origin the host read from the page. Pages without a usable
/// web origin (`null`, `file:`, `about:`, an extension) are not served.
pub fn page_origin(raw: &str) -> Result<String, DomainError> {
    normalize_origin(raw)
}

impl PersistedState {
    /// Decides one call from `origin` that needs `scope` (or nothing).
    pub fn check_access(&self, origin: &str, scope: Option<&str>) -> Result<Access, DomainError> {
        let origin = page_origin(origin)?;
        if let Some(scope) = scope {
            if !is_known_scope(scope) {
                return Err(DomainError::InvalidScope);
            }
        }
        let Some(entry) = self.origin_permissions.iter().find(|p| p.origin == origin) else {
            return Ok(match scope {
                Some(scope) => Access::Ask(scope.to_owned()),
                None => Access::Allowed,
            });
        };
        if entry.policy == Policy::Block {
            return Ok(Access::Blocked);
        }
        Ok(match scope {
            None => Access::Allowed,
            Some(scope) => match entry.scopes.get(scope) {
                Some(ScopeAnswer::Allowed) => Access::Allowed,
                Some(ScopeAnswer::Denied) => Access::Denied(scope.to_owned()),
                None => Access::Ask(scope.to_owned()),
            },
        })
    }

    /// Records that an origin used the SDK, so it shows up in the settings
    /// list. A full list is not an error: the call still works.
    pub fn record_origin_use(&mut self, origin: &str, now: u64) -> Result<bool, DomainError> {
        let origin = page_origin(origin)?;
        if let Some(entry) = self
            .origin_permissions
            .iter_mut()
            .find(|p| p.origin == origin)
        {
            // At most one write a minute per origin.
            if entry.last_used_at.is_some_and(|t| now < t + 60) {
                return Ok(false);
            }
            entry.last_used_at = Some(now);
            return Ok(true);
        }
        if self.origin_permissions.len() >= MAX_ORIGINS {
            return Ok(false);
        }
        self.origin_permissions.push(OriginPermission {
            origin,
            policy: Policy::Allow,
            scopes: BTreeMap::new(),
            first_seen_at: now,
            last_used_at: Some(now),
        });
        Ok(true)
    }

    fn origin_entry(
        &mut self,
        origin: &str,
        now: u64,
    ) -> Result<&mut OriginPermission, DomainError> {
        let origin = page_origin(origin)?;
        let index = match self
            .origin_permissions
            .iter()
            .position(|p| p.origin == origin)
        {
            Some(index) => index,
            None => {
                if self.origin_permissions.len() >= MAX_ORIGINS {
                    return Err(DomainError::TooManyOrigins);
                }
                self.origin_permissions.push(OriginPermission {
                    origin,
                    policy: Policy::Allow,
                    scopes: BTreeMap::new(),
                    first_seen_at: now,
                    last_used_at: None,
                });
                self.origin_permissions.len() - 1
            }
        };
        Ok(&mut self.origin_permissions[index])
    }

    /// Flips an origin between Allow and Block (the settings list).
    pub fn set_origin_policy(
        &mut self,
        origin: &str,
        policy: Policy,
    ) -> Result<&OriginPermission, DomainError> {
        let entry = self.origin_entry(origin, unix_now())?;
        entry.policy = policy;
        Ok(entry)
    }

    /// Remembers the user's answer to the Allow / Deny card.
    pub fn answer_scope(
        &mut self,
        origin: &str,
        scope: &str,
        answer: ScopeAnswer,
    ) -> Result<&OriginPermission, DomainError> {
        if !is_known_scope(scope) {
            return Err(DomainError::InvalidScope);
        }
        let entry = self.origin_entry(origin, unix_now())?;
        entry.scopes.insert(scope.to_owned(), answer);
        Ok(entry)
    }

    /// Revokes everything the user said about an origin: it goes back to the
    /// default (Allow, sensitive scopes asked again). Returns whether one existed.
    pub fn forget_origin(&mut self, origin: &str) -> bool {
        let Ok(origin) = page_origin(origin) else {
            return false;
        };
        let before = self.origin_permissions.len();
        self.origin_permissions.retain(|p| p.origin != origin);
        self.origin_permissions.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SITE: &str = "https://app.example.com";

    #[test]
    fn an_unknown_origin_is_allowed_and_sensitive_scopes_are_asked() {
        let state = PersistedState::default();
        assert_eq!(state.check_access(SITE, None), Ok(Access::Allowed));
        assert_eq!(
            state.check_access(SITE, Some(SCOPE_APPS_LAUNCH)),
            Ok(Access::Ask(SCOPE_APPS_LAUNCH.into()))
        );
    }

    #[test]
    fn block_refuses_everything_even_an_allowed_scope() {
        let mut state = PersistedState::default();
        state
            .answer_scope(SITE, SCOPE_APPS_LAUNCH, ScopeAnswer::Allowed)
            .unwrap();
        state.set_origin_policy(SITE, Policy::Block).unwrap();
        assert_eq!(state.check_access(SITE, None), Ok(Access::Blocked));
        assert_eq!(
            state.check_access(SITE, Some(SCOPE_APPS_LAUNCH)),
            Ok(Access::Blocked)
        );
        // Flipping back keeps the remembered answer.
        state.set_origin_policy(SITE, Policy::Allow).unwrap();
        assert_eq!(
            state.check_access(SITE, Some(SCOPE_APPS_LAUNCH)),
            Ok(Access::Allowed)
        );
    }

    #[test]
    fn the_answer_to_the_card_is_remembered_per_origin() {
        let mut state = PersistedState::default();
        state
            .answer_scope(SITE, SCOPE_APPS_LAUNCH, ScopeAnswer::Denied)
            .unwrap();
        assert_eq!(
            state.check_access(SITE, Some(SCOPE_APPS_LAUNCH)),
            Ok(Access::Denied(SCOPE_APPS_LAUNCH.into()))
        );
        // Plain calls still work after a Deny, and another origin is untouched.
        assert_eq!(state.check_access(SITE, None), Ok(Access::Allowed));
        assert_eq!(
            state.check_access("https://other.example.com", Some(SCOPE_APPS_LAUNCH)),
            Ok(Access::Ask(SCOPE_APPS_LAUNCH.into()))
        );
    }

    #[test]
    fn revoking_an_origin_resets_it_to_the_default() {
        let mut state = PersistedState::default();
        state.set_origin_policy(SITE, Policy::Block).unwrap();
        assert!(state.forget_origin(SITE));
        assert!(!state.forget_origin(SITE));
        assert_eq!(state.check_access(SITE, None), Ok(Access::Allowed));
    }

    #[test]
    fn origins_are_normalized_and_only_web_origins_are_served() {
        let mut state = PersistedState::default();
        state
            .set_origin_policy("https://APP.example.com:443/", Policy::Block)
            .unwrap();
        assert_eq!(state.check_access(SITE, None), Ok(Access::Blocked));
        for bad in [
            "null",
            "",
            "file:///tmp/x.html",
            "about:blank",
            "tauri://localhost",
            "https://u:p@example.com",
            "https://example.com/path",
        ] {
            assert!(state.check_access(bad, None).is_err(), "{bad}");
            assert!(state.record_origin_use(bad, 1).is_err(), "{bad}");
        }
    }

    #[test]
    fn unknown_scopes_are_rejected() {
        let mut state = PersistedState::default();
        assert_eq!(
            state.check_access(SITE, Some("files.read")),
            Err(DomainError::InvalidScope)
        );
        assert_eq!(
            state
                .answer_scope(SITE, "files.read", ScopeAnswer::Allowed)
                .map(|_| ()),
            Err(DomainError::InvalidScope)
        );
    }

    #[test]
    fn use_is_recorded_once_a_minute_and_the_list_is_bounded() {
        let mut state = PersistedState::default();
        assert_eq!(state.record_origin_use(SITE, 100), Ok(true));
        assert_eq!(state.record_origin_use(SITE, 130), Ok(false));
        assert_eq!(state.record_origin_use(SITE, 161), Ok(true));
        assert_eq!(state.origin_permissions[0].first_seen_at, 100);
        for i in 0..MAX_ORIGINS {
            let _ = state.record_origin_use(&format!("https://s{i}.example.com"), 1);
        }
        assert_eq!(state.origin_permissions.len(), MAX_ORIGINS);
        // A full list still serves new origins, but a deliberate Block is refused loudly.
        assert_eq!(
            state.record_origin_use("https://new.example.com", 1),
            Ok(false)
        );
        assert_eq!(
            state
                .set_origin_policy("https://new.example.com", Policy::Block)
                .map(|_| ()),
            Err(DomainError::TooManyOrigins)
        );
    }

    #[test]
    fn old_state_files_load_and_the_scope_for_an_op_is_known() {
        let state: PersistedState =
            serde_json::from_str(r#"{"schema_version":1,"profiles":{},"shortcuts":{}}"#).unwrap();
        assert!(state.origin_permissions.is_empty());
        assert_eq!(
            scope_for_op("installedApps.launch"),
            Some(SCOPE_APPS_LAUNCH)
        );
        assert_eq!(scope_for_op("shortcuts.list"), None);
    }
}
