//! One permission decision per page origin.
//!
//! A page opened inside DockPanda is identified by its real origin. The first
//! time it uses the SDK the user answers a single Allow / Don't allow card and
//! DockPanda remembers the answer. Allow means every SDK function works for the
//! origin; Don't allow (Block) means every call is refused. There are no scopes
//! and no tokens: the origin is the whole identity.

use crate::{normalize_origin, unix_now, DomainError, PersistedState};
use serde::{Deserialize, Serialize};

/// Upper bound on stored origins, so a bad page cannot grow the state file.
pub const MAX_ORIGINS: usize = 256;

/// What the user decided about an origin.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Policy {
    Allow,
    Block,
}

/// A remembered decision. Stored in the state file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OriginPermission {
    /// Normalized web origin, like `https://app.example.com`.
    pub origin: String,
    pub policy: Policy,
    /// Unix seconds.
    pub decided_at: u64,
    #[serde(default)]
    pub last_used_at: Option<u64>,
}

/// The verdict for one call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Allowed,
    /// The user chose Don't allow (`permission_denied`).
    Blocked,
    /// Nothing is remembered yet: show the card once.
    Ask,
}

/// Normalizes the origin the host read from the page. Pages without a usable
/// web origin (`null`, `file:`, `about:`, an extension) are not served.
pub fn page_origin(raw: &str) -> Result<String, DomainError> {
    normalize_origin(raw)
}

impl PersistedState {
    /// Decides one call from `origin`.
    pub fn check_access(&self, origin: &str) -> Result<Access, DomainError> {
        let origin = page_origin(origin)?;
        Ok(
            match self.origin_permissions.iter().find(|p| p.origin == origin) {
                None => Access::Ask,
                Some(entry) if entry.policy == Policy::Allow => Access::Allowed,
                Some(_) => Access::Blocked,
            },
        )
    }

    /// The remembered decision for an origin, if the user made one.
    pub fn origin_policy(&self, origin: &str) -> Option<Policy> {
        let origin = page_origin(origin).ok()?;
        self.origin_permissions
            .iter()
            .find(|p| p.origin == origin)
            .map(|p| p.policy)
    }

    /// Remembers the user's decision (the card, or the toggle in the menu).
    pub fn set_origin_policy(
        &mut self,
        origin: &str,
        policy: Policy,
    ) -> Result<&OriginPermission, DomainError> {
        let origin = page_origin(origin)?;
        let now = unix_now();
        let index = match self
            .origin_permissions
            .iter()
            .position(|p| p.origin == origin)
        {
            Some(index) => {
                let entry = &mut self.origin_permissions[index];
                entry.policy = policy;
                entry.decided_at = now;
                index
            }
            None => {
                if self.origin_permissions.len() >= MAX_ORIGINS {
                    return Err(DomainError::TooManyOrigins);
                }
                self.origin_permissions.push(OriginPermission {
                    origin,
                    policy,
                    decided_at: now,
                    last_used_at: None,
                });
                self.origin_permissions.len() - 1
            }
        };
        Ok(&self.origin_permissions[index])
    }

    /// Records a use of an allowed origin (at most one write a minute).
    /// Returns whether the state changed and should be saved.
    pub fn record_origin_use(&mut self, origin: &str, now: u64) -> bool {
        let Ok(origin) = page_origin(origin) else {
            return false;
        };
        let Some(entry) = self
            .origin_permissions
            .iter_mut()
            .find(|p| p.origin == origin)
        else {
            return false;
        };
        if entry.last_used_at.is_some_and(|t| now < t + 60) {
            return false;
        }
        entry.last_used_at = Some(now);
        true
    }

    /// Forgets the decision: the next use asks again. Returns whether one existed.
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
    fn nothing_is_allowed_until_the_user_answers() {
        let state = PersistedState::default();
        assert_eq!(state.check_access(SITE), Ok(Access::Ask));
        assert_eq!(state.origin_policy(SITE), None);
    }

    #[test]
    fn allow_and_block_are_remembered_per_origin() {
        let mut state = PersistedState::default();
        state.set_origin_policy(SITE, Policy::Allow).unwrap();
        state
            .set_origin_policy("https://bad.example.com", Policy::Block)
            .unwrap();
        assert_eq!(state.check_access(SITE), Ok(Access::Allowed));
        assert_eq!(
            state.check_access("https://bad.example.com"),
            Ok(Access::Blocked)
        );
        assert_eq!(
            state.check_access("https://other.example.com"),
            Ok(Access::Ask)
        );
    }

    #[test]
    fn the_toggle_flips_one_decision_without_adding_a_second_entry() {
        let mut state = PersistedState::default();
        state.set_origin_policy(SITE, Policy::Allow).unwrap();
        state.set_origin_policy(SITE, Policy::Block).unwrap();
        assert_eq!(state.check_access(SITE), Ok(Access::Blocked));
        state.set_origin_policy(SITE, Policy::Allow).unwrap();
        assert_eq!(state.check_access(SITE), Ok(Access::Allowed));
        assert_eq!(state.origin_permissions.len(), 1);
    }

    #[test]
    fn forgetting_an_origin_asks_again() {
        let mut state = PersistedState::default();
        state.set_origin_policy(SITE, Policy::Block).unwrap();
        assert!(state.forget_origin(SITE));
        assert!(!state.forget_origin(SITE));
        assert_eq!(state.check_access(SITE), Ok(Access::Ask));
    }

    #[test]
    fn origins_are_normalized_and_only_web_origins_are_served() {
        let mut state = PersistedState::default();
        state
            .set_origin_policy("https://APP.example.com:443/", Policy::Block)
            .unwrap();
        assert_eq!(state.check_access(SITE), Ok(Access::Blocked));
        for bad in [
            "null",
            "",
            "file:///tmp/x.html",
            "about:blank",
            "tauri://localhost",
            "https://u:p@example.com",
            "https://example.com/path",
        ] {
            assert!(state.check_access(bad).is_err(), "{bad}");
            assert!(
                state.set_origin_policy(bad, Policy::Allow).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn use_is_recorded_once_a_minute_and_the_list_is_bounded() {
        let mut state = PersistedState::default();
        assert!(
            !state.record_origin_use(SITE, 100),
            "unknown origins are not recorded"
        );
        state.set_origin_policy(SITE, Policy::Allow).unwrap();
        assert!(state.record_origin_use(SITE, 100));
        assert!(!state.record_origin_use(SITE, 130));
        assert!(state.record_origin_use(SITE, 161));
        for i in 0..MAX_ORIGINS {
            let _ = state.set_origin_policy(&format!("https://s{i}.example.com"), Policy::Allow);
        }
        assert_eq!(state.origin_permissions.len(), MAX_ORIGINS);
        assert_eq!(
            state
                .set_origin_policy("https://new.example.com", Policy::Block)
                .map(|_| ()),
            Err(DomainError::TooManyOrigins)
        );
    }

    #[test]
    fn old_state_files_load() {
        let state: PersistedState =
            serde_json::from_str(r#"{"schema_version":1,"profiles":{},"shortcuts":{}}"#).unwrap();
        assert!(state.origin_permissions.is_empty());
    }
}
