//! Per-origin grants and the in-memory pairing broker.
//!
//! A site or app asks to connect, the user answers Allow or Deny in DockPanda,
//! and an allowed requester receives its own token exactly once. Only a
//! SHA-256 hash of that token is stored, next to the origin it belongs to.

use crate::{normalize_origin, DomainError, PersistedState};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, sync::Mutex};
use uuid::Uuid;

/// Upper bound on stored grants, so a bad client cannot grow the state file.
pub const MAX_GRANTS: usize = 64;
/// A request nobody answers expires after this many seconds.
pub const REQUEST_TTL_SECS: u64 = 180;
/// An origin the user denied cannot ask again for this many seconds.
pub const DENY_COOLDOWN_SECS: u64 = 24 * 60 * 60;
/// Prefix of the synthetic origin used by local scripts that have no browser origin.
pub const LOCAL_ORIGIN_PREFIX: &str = "local:";
/// How long a resolved request stays readable after it expired.
const RESOLVED_RETENTION_SECS: u64 = 600;
const MAX_NAME_CHARS: usize = 64;

/// What the user allowed one origin to do. The token itself is never stored.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Grant {
    /// Normalized web origin, or `local:<name>` for a local script.
    pub origin: String,
    /// SHA-256 of the grant token, lowercase hex. Empty for a grant migrated
    /// from the old paired-websites list: it has no token until the site
    /// connects again.
    pub token_hash: String,
    pub name: String,
    /// Unix seconds.
    pub created_at: u64,
    #[serde(default)]
    pub last_used_at: Option<u64>,
    /// Extra permissions the user allowed beyond the basics (see [`KNOWN_SCOPES`]).
    /// A grant stored before scopes existed has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scopes: Vec<String>,
}

/// List and launch the OS apps installed on this computer.
pub const SCOPE_APPS_LAUNCH: &str = "apps.launch";
/// Every scope an app may ask for when it connects.
pub const KNOWN_SCOPES: [&str; 1] = [SCOPE_APPS_LAUNCH];

/// Validates the scopes a connect request asks for: only known names, each
/// once, in the order [`KNOWN_SCOPES`] lists them.
pub fn normalize_scopes(requested: &[String]) -> Result<Vec<String>, DomainError> {
    if requested
        .iter()
        .any(|s| !KNOWN_SCOPES.contains(&s.as_str()))
    {
        return Err(DomainError::InvalidScope);
    }
    Ok(KNOWN_SCOPES
        .iter()
        .filter(|known| requested.iter().any(|s| s == **known))
        .map(|s| (*s).to_owned())
        .collect())
}

impl Grant {
    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes.iter().any(|s| s == scope)
    }

    pub fn is_local(&self) -> bool {
        self.origin.starts_with(LOCAL_ORIGIN_PREFIX)
    }
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

/// Lowercase hex SHA-256 of a grant token.
pub fn hash_token(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A fresh random per-origin token.
pub fn new_grant_token() -> String {
    format!("dpg_{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

/// Validates the display name an app gives itself: 1 to 64 characters, no
/// control characters.
pub fn validate_connect_name(raw: &str) -> Result<String, DomainError> {
    let name = raw.trim();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err(DomainError::InvalidConnectName);
    }
    Ok(name.to_owned())
}

/// The key a requester is known by: its origin, or `local:<name>`.
pub fn local_origin(name: &str) -> String {
    format!("{LOCAL_ORIGIN_PREFIX}{}", name.to_lowercase())
}

impl PersistedState {
    /// Moves the legacy paired-websites list into grants without tokens.
    /// Returns true when something changed (the caller should save).
    pub fn migrate_allowed_origins(&mut self) -> bool {
        if self.allowed_origins.is_empty() {
            return false;
        }
        for raw in std::mem::take(&mut self.allowed_origins) {
            let Ok(origin) = normalize_origin(&raw) else {
                continue;
            };
            if self.grants.iter().any(|g| g.origin == origin) || self.grants.len() >= MAX_GRANTS {
                continue;
            }
            self.grants.push(Grant {
                name: origin.clone(),
                origin,
                token_hash: String::new(),
                created_at: unix_now(),
                last_used_at: None,
                scopes: Vec::new(),
            });
        }
        true
    }

    /// Creates or replaces the grant of `origin` (one grant per origin).
    pub fn upsert_grant(
        &mut self,
        origin: &str,
        name: &str,
        token_hash: String,
        now: u64,
    ) -> Result<&Grant, DomainError> {
        self.upsert_grant_scoped(origin, name, token_hash, now, &[])
    }

    /// Like [`Self::upsert_grant`], and adds `scopes` to the ones the origin
    /// already has (connecting again never takes a permission away; revoking does).
    pub fn upsert_grant_scoped(
        &mut self,
        origin: &str,
        name: &str,
        token_hash: String,
        now: u64,
        scopes: &[String],
    ) -> Result<&Grant, DomainError> {
        let scopes = normalize_scopes(scopes)?;
        let origin = if origin.starts_with(LOCAL_ORIGIN_PREFIX) {
            origin.to_owned()
        } else {
            normalize_origin(origin)?
        };
        let name = validate_connect_name(name)?;
        let index = match self.grants.iter().position(|g| g.origin == origin) {
            Some(index) => {
                let grant = &mut self.grants[index];
                grant.name = name;
                grant.token_hash = token_hash;
                grant.created_at = now;
                grant.last_used_at = None;
                let merged: Vec<String> = KNOWN_SCOPES
                    .iter()
                    .filter(|k| grant.has_scope(k) || scopes.iter().any(|s| s == **k))
                    .map(|s| (*s).to_owned())
                    .collect();
                grant.scopes = merged;
                index
            }
            None => {
                if self.grants.len() >= MAX_GRANTS {
                    return Err(DomainError::TooManyGrants);
                }
                self.grants.push(Grant {
                    origin,
                    token_hash,
                    name,
                    created_at: now,
                    last_used_at: None,
                    scopes,
                });
                self.grants.len() - 1
            }
        };
        Ok(&self.grants[index])
    }

    /// Finds the grant a bearer token belongs to. A web grant matches only
    /// when the request's `Origin` equals the grant's origin; a local grant
    /// matches only a request without an `Origin` header.
    pub fn grant_for_token(&self, token: &str, request_origin: Option<&str>) -> Option<&Grant> {
        if token.is_empty() {
            return None;
        }
        let hash = hash_token(token);
        let request_origin = match request_origin {
            Some(raw) => Some(normalize_origin(raw).ok()?),
            None => None,
        };
        self.grants.iter().find(|g| {
            !g.token_hash.is_empty()
                && g.token_hash == hash
                && match (&request_origin, g.is_local()) {
                    (None, true) => true,
                    (Some(origin), false) => *origin == g.origin,
                    _ => false,
                }
        })
    }

    /// The grant of a web origin, if the user allowed it.
    pub fn grant_for_origin(&self, raw_origin: &str) -> Option<&Grant> {
        let origin = normalize_origin(raw_origin).ok()?;
        self.grants.iter().find(|g| g.origin == origin)
    }

    /// Records a use. Returns true when the stored value changed enough to be
    /// worth saving (at most once a minute per grant).
    pub fn touch_grant(&mut self, origin: &str, now: u64) -> bool {
        let Some(grant) = self.grants.iter_mut().find(|g| g.origin == origin) else {
            return false;
        };
        if grant.last_used_at.is_some_and(|t| now < t + 60) {
            return false;
        }
        grant.last_used_at = Some(now);
        true
    }

    /// Revokes the grant of `origin`. Returns whether one existed.
    pub fn remove_grant(&mut self, origin: &str) -> bool {
        let before = self.grants.len();
        self.grants.retain(|g| g.origin != origin);
        self.grants.len() != before
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectKind {
    Browser,
    Local,
}

/// A pairing request waiting for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectRequest {
    pub id: Uuid,
    /// Normalized origin, or `local:<name>`.
    pub origin: String,
    pub name: String,
    pub kind: ConnectKind,
    pub created_at: u64,
    /// Extra permissions the requester asked for (already validated).
    pub scopes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectStatus {
    Pending,
    /// The token is present only on the first poll after Allow.
    Allowed(Option<String>),
    Denied,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectError {
    /// Another request is already waiting for the user.
    RequestPending,
    /// The user denied this requester recently.
    RecentlyDenied {
        retry_after_secs: u64,
    },
    NotFound,
    /// Storing the grant failed, so nothing was allowed.
    Persist(String),
}

enum EntryState {
    Pending,
    Allowed { token: Option<String> },
    Denied,
}

struct Entry {
    request: ConnectRequest,
    state: EntryState,
}

#[derive(Default)]
struct Inner {
    entries: HashMap<Uuid, Entry>,
    denied_at: HashMap<String, u64>,
}

/// Pending pairing requests. Memory only: a restart forgets them.
#[derive(Default)]
pub struct ConnectBroker {
    inner: Mutex<Inner>,
}

impl ConnectBroker {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Queues a request. At most one request waits at a time.
    pub fn submit(
        &self,
        origin: String,
        name: String,
        kind: ConnectKind,
        now: u64,
    ) -> Result<ConnectRequest, ConnectError> {
        self.submit_scoped(origin, name, kind, now, Vec::new())
    }

    /// Queues a request that also asks for extra permissions.
    pub fn submit_scoped(
        &self,
        origin: String,
        name: String,
        kind: ConnectKind,
        now: u64,
        scopes: Vec<String>,
    ) -> Result<ConnectRequest, ConnectError> {
        let mut inner = self.lock();
        sweep(&mut inner, now);
        if let Some(&at) = inner.denied_at.get(&origin) {
            if now < at + DENY_COOLDOWN_SECS {
                return Err(ConnectError::RecentlyDenied {
                    retry_after_secs: at + DENY_COOLDOWN_SECS - now,
                });
            }
        }
        if inner
            .entries
            .values()
            .any(|e| matches!(e.state, EntryState::Pending))
        {
            return Err(ConnectError::RequestPending);
        }
        let request = ConnectRequest {
            id: Uuid::new_v4(),
            origin,
            name,
            kind,
            created_at: now,
            scopes,
        };
        inner.entries.insert(
            request.id,
            Entry {
                request: request.clone(),
                state: EntryState::Pending,
            },
        );
        Ok(request)
    }

    /// The request the user should answer now, if any.
    pub fn pending(&self, now: u64) -> Option<ConnectRequest> {
        let mut inner = self.lock();
        sweep(&mut inner, now);
        inner
            .entries
            .values()
            .find(|e| matches!(e.state, EntryState::Pending))
            .map(|e| e.request.clone())
    }

    /// Reads a request's status for the requester that made it. A browser
    /// request is visible only to the same `Origin`, a local one only to a
    /// caller without `Origin`. The token is handed out once.
    pub fn status(
        &self,
        id: Uuid,
        caller_origin: Option<&str>,
        now: u64,
    ) -> Result<ConnectStatus, ConnectError> {
        let mut inner = self.lock();
        sweep(&mut inner, now);
        let entry = inner.entries.get_mut(&id).ok_or(ConnectError::NotFound)?;
        let visible = match (entry.request.kind, caller_origin) {
            (ConnectKind::Browser, Some(origin)) => {
                normalize_origin(origin).is_ok_and(|o| o == entry.request.origin)
            }
            (ConnectKind::Local, None) => true,
            _ => false,
        };
        if !visible {
            return Err(ConnectError::NotFound);
        }
        Ok(match &mut entry.state {
            EntryState::Pending => ConnectStatus::Pending,
            EntryState::Allowed { token } => ConnectStatus::Allowed(token.take()),
            EntryState::Denied => ConnectStatus::Denied,
        })
    }

    /// The user allowed the request. A new token is made and `persist` stores
    /// its grant before the requester can read it.
    pub fn approve(
        &self,
        id: Uuid,
        now: u64,
        persist: impl FnOnce(&ConnectRequest, String) -> Result<(), String>,
    ) -> Result<ConnectRequest, ConnectError> {
        let mut inner = self.lock();
        sweep(&mut inner, now);
        let entry = inner.entries.get_mut(&id).ok_or(ConnectError::NotFound)?;
        if !matches!(entry.state, EntryState::Pending) {
            return Err(ConnectError::NotFound);
        }
        let token = new_grant_token();
        persist(&entry.request, hash_token(&token)).map_err(ConnectError::Persist)?;
        entry.state = EntryState::Allowed { token: Some(token) };
        Ok(entry.request.clone())
    }

    /// The user denied the request; its origin may not ask again for 24 hours.
    pub fn deny(&self, id: Uuid, now: u64) -> Result<ConnectRequest, ConnectError> {
        let mut inner = self.lock();
        sweep(&mut inner, now);
        let entry = inner.entries.get_mut(&id).ok_or(ConnectError::NotFound)?;
        if !matches!(entry.state, EntryState::Pending) {
            return Err(ConnectError::NotFound);
        }
        entry.state = EntryState::Denied;
        let request = entry.request.clone();
        inner.denied_at.insert(request.origin.clone(), now);
        Ok(request)
    }
}

/// Expires unanswered requests (they read as denied, with no cooldown) and
/// forgets resolved ones after a while.
fn sweep(inner: &mut Inner, now: u64) {
    for entry in inner.entries.values_mut() {
        if matches!(entry.state, EntryState::Pending)
            && now >= entry.request.created_at + REQUEST_TTL_SECS
        {
            entry.state = EntryState::Denied;
        }
    }
    inner
        .entries
        .retain(|_, e| now < e.request.created_at + REQUEST_TTL_SECS + RESOLVED_RETENTION_SECS);
    inner
        .denied_at
        .retain(|_, at| now < *at + DENY_COOLDOWN_SECS);
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: u64 = 1_000_000;

    fn submit(b: &ConnectBroker, origin: &str, now: u64) -> Result<ConnectRequest, ConnectError> {
        b.submit(origin.into(), "Acme".into(), ConnectKind::Browser, now)
    }

    #[test]
    fn tokens_are_hashed_and_scoped_to_their_origin() {
        let mut state = PersistedState::default();
        let token = new_grant_token();
        state
            .upsert_grant("https://App.Example.com/", "Acme", hash_token(&token), T0)
            .unwrap();
        let stored = serde_json::to_string(&state).unwrap();
        assert!(!stored.contains(&token));
        assert_eq!(state.grants[0].origin, "https://app.example.com");
        assert_eq!(state.grants[0].token_hash.len(), 64);

        let ok = state.grant_for_token(&token, Some("https://app.example.com"));
        assert_eq!(ok.unwrap().name, "Acme");
        assert!(state
            .grant_for_token(&token, Some("https://evil.example.com"))
            .is_none());
        assert!(state.grant_for_token(&token, None).is_none());
        assert!(state
            .grant_for_token("dpg_wrong", Some("https://app.example.com"))
            .is_none());
        assert!(state
            .grant_for_token("", Some("https://app.example.com"))
            .is_none());
    }

    #[test]
    fn local_grants_work_only_without_an_origin() {
        let mut state = PersistedState::default();
        let token = new_grant_token();
        state
            .upsert_grant(
                &local_origin("My Script"),
                "My Script",
                hash_token(&token),
                T0,
            )
            .unwrap();
        assert!(state.grant_for_token(&token, None).is_some());
        assert!(state
            .grant_for_token(&token, Some("https://app.example.com"))
            .is_none());
    }

    #[test]
    fn upsert_replaces_the_token_of_the_same_origin_and_caps_the_list() {
        let mut state = PersistedState::default();
        state
            .upsert_grant("https://a.example.com", "A", hash_token("one"), T0)
            .unwrap();
        state
            .upsert_grant("https://a.example.com", "A2", hash_token("two"), T0 + 5)
            .unwrap();
        assert_eq!(state.grants.len(), 1);
        assert!(state
            .grant_for_token("one", Some("https://a.example.com"))
            .is_none());
        assert!(state
            .grant_for_token("two", Some("https://a.example.com"))
            .is_some());
        for i in 1..MAX_GRANTS {
            state
                .upsert_grant(
                    &format!("https://s{i}.example.com"),
                    "S",
                    hash_token("x"),
                    T0,
                )
                .unwrap();
        }
        assert_eq!(
            state
                .upsert_grant("https://over.example.com", "S", hash_token("x"), T0)
                .unwrap_err(),
            DomainError::TooManyGrants
        );
        assert_eq!(
            state
                .upsert_grant("not a url", "S", hash_token("x"), T0)
                .unwrap_err(),
            DomainError::InvalidOrigin
        );
        assert_eq!(
            state
                .upsert_grant("https://a.example.com", "  ", hash_token("x"), T0)
                .unwrap_err(),
            DomainError::InvalidConnectName
        );
    }

    #[test]
    fn touch_is_throttled_and_remove_reports_whether_it_existed() {
        let mut state = PersistedState::default();
        state
            .upsert_grant("https://a.example.com", "A", hash_token("t"), T0)
            .unwrap();
        assert!(state.touch_grant("https://a.example.com", T0 + 1));
        assert!(!state.touch_grant("https://a.example.com", T0 + 30));
        assert!(state.touch_grant("https://a.example.com", T0 + 61));
        assert!(!state.touch_grant("https://nope.example.com", T0));
        assert!(state.remove_grant("https://a.example.com"));
        assert!(!state.remove_grant("https://a.example.com"));
    }

    #[test]
    fn legacy_paired_websites_become_grants_without_tokens() {
        let json = r#"{"schema_version":1,"profiles":{},"shortcuts":{},
            "allowed_origins":["https://wick.example.com","bad","https://wick.example.com"]}"#;
        let mut state: PersistedState = serde_json::from_str(json).unwrap();
        assert!(state.migrate_allowed_origins());
        assert!(state.allowed_origins.is_empty());
        assert_eq!(state.grants.len(), 1);
        assert_eq!(state.grants[0].origin, "https://wick.example.com");
        assert!(state.grants[0].token_hash.is_empty());
        assert!(state.origin_allowed("https://wick.example.com"));
        // It has no token, so nothing authenticates as it until it reconnects.
        assert!(state
            .grant_for_token("", Some("https://wick.example.com"))
            .is_none());
        assert!(!state.migrate_allowed_origins());
        assert!(!serde_json::to_string(&state)
            .unwrap()
            .contains("allowed_origins"));
    }

    #[test]
    fn approve_stores_the_grant_and_hands_the_token_out_once() {
        let broker = ConnectBroker::new();
        let request = submit(&broker, "https://a.example.com", T0).unwrap();
        assert_eq!(broker.pending(T0).unwrap().id, request.id);
        let origin = Some("https://a.example.com");
        assert_eq!(
            broker.status(request.id, origin, T0).unwrap(),
            ConnectStatus::Pending
        );

        let mut stored = None;
        broker
            .approve(request.id, T0 + 1, |_, hash| {
                stored = Some(hash);
                Ok(())
            })
            .unwrap();
        let ConnectStatus::Allowed(Some(token)) =
            broker.status(request.id, origin, T0 + 2).unwrap()
        else {
            panic!("expected the token on the first poll");
        };
        assert_eq!(stored.unwrap(), hash_token(&token));
        assert_eq!(
            broker.status(request.id, origin, T0 + 3).unwrap(),
            ConnectStatus::Allowed(None)
        );
        assert!(broker.pending(T0 + 3).is_none());
        assert_eq!(
            broker
                .approve(request.id, T0 + 4, |_, _| Ok(()))
                .unwrap_err(),
            ConnectError::NotFound
        );
    }

    #[test]
    fn a_failed_store_allows_nothing() {
        let broker = ConnectBroker::new();
        let request = submit(&broker, "https://a.example.com", T0).unwrap();
        let err = broker
            .approve(request.id, T0, |_, _| Err("disk full".into()))
            .unwrap_err();
        assert_eq!(err, ConnectError::Persist("disk full".into()));
        assert_eq!(
            broker
                .status(request.id, Some("https://a.example.com"), T0)
                .unwrap(),
            ConnectStatus::Pending
        );
    }

    #[test]
    fn only_one_request_waits_at_a_time() {
        let broker = ConnectBroker::new();
        let first = submit(&broker, "https://a.example.com", T0).unwrap();
        assert_eq!(
            submit(&broker, "https://b.example.com", T0 + 1).unwrap_err(),
            ConnectError::RequestPending
        );
        broker.deny(first.id, T0 + 2).unwrap();
        assert!(submit(&broker, "https://b.example.com", T0 + 3).is_ok());
    }

    #[test]
    fn a_denied_origin_waits_24_hours_before_asking_again() {
        let broker = ConnectBroker::new();
        let request = submit(&broker, "https://a.example.com", T0).unwrap();
        broker.deny(request.id, T0).unwrap();
        assert_eq!(
            broker
                .status(request.id, Some("https://a.example.com"), T0)
                .unwrap(),
            ConnectStatus::Denied
        );
        assert_eq!(
            submit(&broker, "https://a.example.com", T0 + 3600).unwrap_err(),
            ConnectError::RecentlyDenied {
                retry_after_secs: DENY_COOLDOWN_SECS - 3600
            }
        );
        assert!(submit(&broker, "https://b.example.com", T0 + 3600).is_ok());
        let other = broker.pending(T0 + 3600).unwrap();
        broker.deny(other.id, T0 + 3600).unwrap();
        assert!(submit(&broker, "https://a.example.com", T0 + DENY_COOLDOWN_SECS).is_ok());
    }

    #[test]
    fn an_unanswered_request_expires_without_a_cooldown() {
        let broker = ConnectBroker::new();
        let request = submit(&broker, "https://a.example.com", T0).unwrap();
        let later = T0 + REQUEST_TTL_SECS;
        assert!(broker.pending(later).is_none());
        assert_eq!(
            broker
                .status(request.id, Some("https://a.example.com"), later)
                .unwrap(),
            ConnectStatus::Denied
        );
        assert!(submit(&broker, "https://a.example.com", later).is_ok());
        assert_eq!(
            broker
                .status(request.id, Some("https://a.example.com"), later + 10_000)
                .unwrap_err(),
            ConnectError::NotFound
        );
    }

    #[test]
    fn a_request_is_visible_only_to_its_requester() {
        let broker = ConnectBroker::new();
        let web = submit(&broker, "https://a.example.com", T0).unwrap();
        for caller in [None, Some("https://evil.example.com"), Some("garbage")] {
            assert_eq!(
                broker.status(web.id, caller, T0).unwrap_err(),
                ConnectError::NotFound
            );
        }
        broker.deny(web.id, T0).unwrap();
        let local = broker
            .submit(local_origin("Tool"), "Tool".into(), ConnectKind::Local, T0)
            .unwrap();
        assert!(broker.status(local.id, None, T0).is_ok());
        assert_eq!(
            broker
                .status(local.id, Some("https://a.example.com"), T0)
                .unwrap_err(),
            ConnectError::NotFound
        );
    }

    #[test]
    fn scopes_are_validated_merged_and_default_to_none() {
        assert_eq!(normalize_scopes(&[]).unwrap(), Vec::<String>::new());
        assert_eq!(
            normalize_scopes(&["apps.launch".into(), "apps.launch".into()]).unwrap(),
            vec!["apps.launch".to_owned()]
        );
        assert_eq!(
            normalize_scopes(&["apps.launch".into(), "root".into()]),
            Err(DomainError::InvalidScope)
        );
        let mut state = PersistedState::default();
        let plain = state
            .upsert_grant("https://a.example.com", "A", hash_token("one"), T0)
            .unwrap()
            .clone();
        assert!(plain.scopes.is_empty() && !plain.has_scope(SCOPE_APPS_LAUNCH));
        let scoped = state
            .upsert_grant_scoped(
                "https://a.example.com",
                "A",
                hash_token("two"),
                T0 + 1,
                &["apps.launch".into()],
            )
            .unwrap()
            .clone();
        assert!(scoped.has_scope(SCOPE_APPS_LAUNCH));
        // Connecting again without the scope keeps it.
        let again = state
            .upsert_grant("https://a.example.com", "A", hash_token("three"), T0 + 2)
            .unwrap();
        assert!(again.has_scope(SCOPE_APPS_LAUNCH));
        assert_eq!(
            state.upsert_grant_scoped(
                "https://b.example.com",
                "B",
                hash_token("x"),
                T0,
                &["nope".into()]
            ),
            Err(DomainError::InvalidScope)
        );
    }

    #[test]
    fn grants_stored_before_scopes_still_load() {
        let old =
            r#"{"origin":"https://a.example.com","token_hash":"h","name":"A","created_at":1}"#;
        let grant: Grant = serde_json::from_str(old).unwrap();
        assert!(grant.scopes.is_empty());
        let json = serde_json::to_string(&grant).unwrap();
        assert!(!json.contains("scopes"));
    }

    #[test]
    fn a_request_carries_its_scopes_to_approval() {
        let b = ConnectBroker::new();
        let request = b
            .submit_scoped(
                "https://a.example.com".into(),
                "A".into(),
                ConnectKind::Browser,
                T0,
                vec!["apps.launch".into()],
            )
            .unwrap();
        assert_eq!(request.scopes, vec!["apps.launch".to_owned()]);
        assert_eq!(b.pending(T0).unwrap().scopes, request.scopes);
    }
}
