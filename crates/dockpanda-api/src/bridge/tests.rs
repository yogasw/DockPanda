use super::*;
use crate::{AppKind, InstalledApp, WindowOpener};
use dockpanda_core::{Policy, SCOPE_APPS_LAUNCH};
use std::sync::atomic::{AtomicUsize, Ordering};

const SITE: &str = "https://app.example.com";

struct Opener {
    launched: AtomicUsize,
}

impl WindowOpener for Opener {
    fn supports_panel_management(&self) -> bool {
        true
    }
    fn open(&self, _: &str, _: Uuid, _: &str) -> Result<String, String> {
        Ok("win-1".into())
    }
    fn supports_installed_apps(&self) -> bool {
        true
    }
    fn list_installed_apps(&self) -> Result<Vec<InstalledApp>, String> {
        Ok(vec![InstalledApp {
            id: "app_0123456789abcdef".into(),
            name: "Notes".into(),
            icon: None,
            kind: AppKind::Bundle,
        }])
    }
    fn launch_installed_app(
        &self,
        id: &str,
    ) -> Result<InstalledApp, dockpanda_core::apps::AppsError> {
        self.launched.fetch_add(1, Ordering::SeqCst);
        Ok(InstalledApp {
            id: id.into(),
            name: "Notes".into(),
            icon: None,
            kind: AppKind::Bundle,
        })
    }
}

fn server(dir: &std::path::Path) -> (ApiServer, Arc<Opener>) {
    let opener = Arc::new(Opener {
        launched: AtomicUsize::new(0),
    });
    let api = ApiServer::new("internal".into()).with_ask_ttl(Duration::from_millis(400));
    let _ = api.router(Store::new(dir.join("state.json")), opener.clone());
    (api, opener)
}

async fn call(api: &ApiServer, origin: &str, op: &str, args: Value) -> Result<Value, BridgeError> {
    api.bridge_call(origin, op, args).await
}

#[tokio::test]
async fn an_unknown_origin_can_use_the_sdk_without_any_setup() {
    let dir = tempfile::tempdir().unwrap();
    let (api, _) = server(dir.path());
    let opened = call(
        &api,
        SITE,
        "windows.open",
        json!({"body": {"url": "https://example.com"}}),
    )
    .await
    .unwrap();
    assert_eq!(opened["windowId"], "win-1");
    let caps = call(&api, SITE, "capabilities.get", Value::Null)
        .await
        .unwrap();
    assert_eq!(caps["features"]["windows"]["available"], true);
    // The origin now shows up in the settings list, still on the default policy.
    let list = api.list_origins().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].origin, SITE);
    assert_eq!(list[0].policy, Policy::Allow);
}

#[tokio::test]
async fn path_values_and_the_body_come_from_the_arguments() {
    let dir = tempfile::tempdir().unwrap();
    let (api, _) = server(dir.path());
    let created = call(
        &api,
        SITE,
        "shortcuts.create",
        json!({"body": {"name": "Docs", "url": "https://docs.example.com"}}),
    )
    .await
    .unwrap();
    let id = created["id"].as_str().unwrap().to_owned();
    let renamed = call(
        &api,
        SITE,
        "shortcuts.update",
        json!({"path": {"id": id}, "body": {"name": "Docs 2"}}),
    )
    .await
    .unwrap();
    assert_eq!(renamed["name"], "Docs 2");
    let list = call(&api, SITE, "shortcuts.list", Value::Null)
        .await
        .unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    let missing = call(&api, SITE, "shortcuts.remove", json!({}))
        .await
        .unwrap_err();
    assert_eq!(missing.code, "invalid_arguments");
    let gone = call(&api, SITE, "shortcuts.remove", json!({"path": {"id": id}}))
        .await
        .unwrap();
    assert_eq!(gone, Value::Null);
    // A handler's own error keeps its stable code and HTTP-like status.
    let error = call(&api, SITE, "shortcuts.open", json!({"path": {"id": id}}))
        .await
        .unwrap_err();
    assert_eq!(
        (error.status, error.code.as_str()),
        (404, "shortcut_not_found")
    );
}

#[tokio::test]
async fn a_blocked_origin_is_refused_and_flipping_it_back_restores_access() {
    let dir = tempfile::tempdir().unwrap();
    let (api, _) = server(dir.path());
    api.set_origin_policy(SITE, Policy::Block).unwrap();
    let error = call(&api, SITE, "profiles.list", Value::Null)
        .await
        .unwrap_err();
    assert_eq!((error.status, error.code.as_str()), (403, "origin_blocked"));
    // Another origin is unaffected.
    call(
        &api,
        "https://other.example.com",
        "profiles.list",
        Value::Null,
    )
    .await
    .unwrap();
    api.set_origin_policy(SITE, Policy::Allow).unwrap();
    call(&api, SITE, "profiles.list", Value::Null)
        .await
        .unwrap();
    // Revoke forgets the origin entirely.
    assert!(api.revoke_origin(SITE).unwrap());
    assert!(!api.revoke_origin(SITE).unwrap());
}

#[tokio::test]
async fn origins_without_a_web_origin_and_unknown_operations_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (api, _) = server(dir.path());
    for origin in [
        "null",
        "",
        "file:///tmp/a.html",
        "tauri://localhost",
        "about:blank",
    ] {
        let error = call(&api, origin, "profiles.list", Value::Null)
            .await
            .unwrap_err();
        assert_eq!(error.code, "origin_unsupported", "{origin}");
    }
    let error = call(&api, SITE, "grants.list", Value::Null)
        .await
        .unwrap_err();
    assert_eq!(error.code, "unknown_operation");
    let error = call(&api, SITE, "profiles.list", json!(["not", "an", "object"]))
        .await
        .unwrap_err();
    assert_eq!(error.code, "invalid_arguments");
}

/// Answers the first card that appears.
fn answer_cards(api: &ApiServer, allow: bool) -> Arc<Mutex<Vec<ScopePrompt>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (sink, handle) = (seen.clone(), api.clone());
    api.set_ask_notifier(move |prompt| {
        sink.lock().unwrap().push(prompt.clone());
        let handle = handle.clone();
        std::thread::spawn(move || {
            handle.resolve_ask(&prompt.request_id, allow).unwrap();
        });
    });
    seen
}

#[tokio::test]
async fn a_sensitive_scope_is_asked_once_and_allow_is_remembered() {
    let dir = tempfile::tempdir().unwrap();
    let (api, opener) = server(dir.path());
    let seen = answer_cards(&api, true);
    let id = "app_0123456789abcdef";
    let list = call(&api, SITE, "installedApps.list", Value::Null)
        .await
        .unwrap();
    assert_eq!(list["apps"][0]["id"], id);
    call(
        &api,
        SITE,
        "installedApps.launch",
        json!({"path": {"id": id}}),
    )
    .await
    .unwrap();
    call(
        &api,
        SITE,
        "installedApps.launch",
        json!({"path": {"id": id}}),
    )
    .await
    .unwrap();
    assert_eq!(opener.launched.load(Ordering::SeqCst), 2);
    let cards = seen.lock().unwrap();
    assert_eq!(cards.len(), 1, "the card shows once");
    assert_eq!(
        (cards[0].origin.as_str(), cards[0].scope.as_str()),
        (SITE, SCOPE_APPS_LAUNCH)
    );
    assert!(api.pending_ask().is_none());
}

#[tokio::test]
async fn deny_rejects_the_call_and_is_remembered_without_asking_again() {
    let dir = tempfile::tempdir().unwrap();
    let (api, opener) = server(dir.path());
    let seen = answer_cards(&api, false);
    let args = json!({"path": {"id": "app_0123456789abcdef"}});
    let error = call(&api, SITE, "installedApps.launch", args.clone())
        .await
        .unwrap_err();
    assert_eq!(
        (error.status, error.code.as_str()),
        (403, "permission_denied")
    );
    let error = call(&api, SITE, "installedApps.launch", args)
        .await
        .unwrap_err();
    assert_eq!(error.code, "permission_denied");
    assert_eq!(opener.launched.load(Ordering::SeqCst), 0);
    assert_eq!(seen.lock().unwrap().len(), 1);
    // Plain calls still work after a Deny, and another origin is asked on its own.
    call(&api, SITE, "profiles.list", Value::Null)
        .await
        .unwrap();
    // Revoking in settings makes the page ask again.
    api.revoke_origin(SITE).unwrap();
    let _ = call(&api, SITE, "installedApps.list", Value::Null).await;
    assert_eq!(seen.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn an_unanswered_card_times_out_without_remembering_anything() {
    let dir = tempfile::tempdir().unwrap();
    let (api, opener) = server(dir.path());
    let error = call(
        &api,
        SITE,
        "installedApps.launch",
        json!({"path": {"id": "app_0123456789abcdef"}}),
    )
    .await
    .unwrap_err();
    assert_eq!(error.code, "permission_timeout");
    assert_eq!(opener.launched.load(Ordering::SeqCst), 0);
    assert!(api.pending_ask().is_none());
    assert!(api.list_origins().unwrap().is_empty());
}

#[tokio::test]
async fn blocking_while_a_card_is_open_wins_over_allow() {
    let dir = tempfile::tempdir().unwrap();
    let (api, opener) = server(dir.path());
    let handle = api.clone();
    api.set_ask_notifier(move |prompt| {
        let handle = handle.clone();
        std::thread::spawn(move || {
            handle.set_origin_policy(SITE, Policy::Block).unwrap();
            handle.resolve_ask(&prompt.request_id, true).unwrap();
        });
    });
    let error = call(
        &api,
        SITE,
        "installedApps.launch",
        json!({"path": {"id": "app_0123456789abcdef"}}),
    )
    .await
    .unwrap_err();
    assert_eq!(error.code, "origin_blocked");
    assert_eq!(opener.launched.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn events_are_polled_with_a_resume_id() {
    let dir = tempfile::tempdir().unwrap();
    let (api, _) = server(dir.path());
    let waiting = {
        let api = api.clone();
        tokio::spawn(async move {
            api.bridge_call(SITE, "events.poll", json!({"body": {"waitMs": 2000}}))
                .await
        })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    api.emit_capabilities_changed("test");
    let first = waiting.await.unwrap().unwrap();
    let events = first["events"].as_array().unwrap();
    assert_eq!(events[0]["type"], "capabilities.changed");
    let id = events[0]["id"].as_str().unwrap().to_owned();
    api.emit_capabilities_changed("again");
    let next = call(
        &api,
        SITE,
        "events.poll",
        json!({"body": {"lastEventId": id, "waitMs": 50}}),
    )
    .await
    .unwrap();
    assert_eq!(next["events"][0]["payload"]["reason"], "again");
    let quiet = call(&api, SITE, "events.poll", json!({"body": {"waitMs": 30}}))
        .await
        .unwrap();
    assert_eq!(quiet["events"].as_array().unwrap().len(), 0);
}

#[test]
fn path_segments_are_encoded_and_the_operation_list_has_no_token_or_grant_calls() {
    assert_eq!(encode_segment("a/b ?%"), "a%2Fb%20%3F%25");
    let names = operation_names();
    assert!(names.contains(&"shortcuts.open") && names.contains(&"events.poll"));
    assert!(!names
        .iter()
        .any(|n| n.starts_with("grants") || n.starts_with("connect")));
}

/// The host runs calls on a multi-threaded runtime.
#[test]
fn a_bridge_call_future_is_send() {
    fn is_send<T: Send>(_: &T) {}
    let api = ApiServer::new("internal".into());
    let future = api.bridge_call(SITE, "profiles.list", Value::Null);
    is_send(&future);
}

/// `contracts/bridge-operations.json` is what the SDK tests replay; it must list exactly
/// the operations this host answers.
#[test]
fn the_contract_file_lists_every_operation() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .unwrap();
    let text =
        std::fs::read_to_string(root.join("contracts").join("bridge-operations.json")).unwrap();
    let listed: Vec<Value> = serde_json::from_str(&text).unwrap();
    let mut from_file: Vec<&str> = listed.iter().map(|o| o["name"].as_str().unwrap()).collect();
    let mut from_code = operation_names();
    from_file.sort_unstable();
    from_code.sort_unstable();
    assert_eq!(from_file, from_code);
    for entry in &listed {
        let found = ops()
            .into_iter()
            .find(|o| Some(o.name) == entry["name"].as_str())
            .unwrap();
        assert_eq!(found.method.as_str(), entry["method"].as_str().unwrap());
        assert_eq!(found.path, entry["path"].as_str().unwrap());
    }
}
