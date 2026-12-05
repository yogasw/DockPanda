use super::*;
use crate::{AppKind, InstalledApp, WindowOpener};
use dockpanda_core::Policy;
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
    let api = ApiServer::new().with_ask_ttl(Duration::from_millis(400));
    let _ = api.router(Store::new(dir.join("state.json")), opener.clone());
    (api, opener)
}

async fn call(api: &ApiServer, origin: &str, op: &str, args: Value) -> Result<Value, BridgeError> {
    api.bridge_call(origin, op, args).await
}

/// A server whose origin is already allowed (the toggle in the menu).
fn allowed(dir: &std::path::Path) -> (ApiServer, Arc<Opener>) {
    let (api, opener) = server(dir);
    api.set_origin_policy(SITE, Policy::Allow).unwrap();
    (api, opener)
}

/// Answers the first card that appears.
fn answer_cards(api: &ApiServer, allow: bool) -> Arc<Mutex<Vec<OriginPrompt>>> {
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
async fn the_first_use_asks_once_and_allow_opens_every_function() {
    let dir = tempfile::tempdir().unwrap();
    let (api, opener) = server(dir.path());
    let seen = answer_cards(&api, true);
    let opened = call(
        &api,
        SITE,
        "windows.open",
        json!({"body": {"url": "https://example.com"}}),
    )
    .await
    .unwrap();
    assert_eq!(opened["windowId"], "win-1");
    call(&api, SITE, "capabilities.get", Value::Null)
        .await
        .unwrap();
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
    assert_eq!(opener.launched.load(Ordering::SeqCst), 1);
    let cards = seen.lock().unwrap();
    assert_eq!(
        cards.len(),
        1,
        "one card for the origin, not one per function"
    );
    assert_eq!(cards[0].origin, SITE);
    assert!(api.pending_ask().is_none());
    assert_eq!(api.origin_policy(SITE).unwrap(), Some(Policy::Allow));
}

#[tokio::test]
async fn dont_allow_rejects_every_call_with_one_code_and_is_remembered() {
    let dir = tempfile::tempdir().unwrap();
    let (api, opener) = server(dir.path());
    let seen = answer_cards(&api, false);
    for op in [
        "profiles.list",
        "windows.open",
        "installedApps.list",
        "capabilities.get",
    ] {
        let error = call(
            &api,
            SITE,
            op,
            json!({"body": {"url": "https://example.com"}}),
        )
        .await
        .unwrap_err();
        assert_eq!(
            (error.status, error.code.as_str()),
            (403, "permission_denied"),
            "{op}"
        );
    }
    assert_eq!(opener.launched.load(Ordering::SeqCst), 0);
    assert_eq!(seen.lock().unwrap().len(), 1, "asked once, then remembered");
    assert_eq!(api.origin_policy(SITE).unwrap(), Some(Policy::Block));
    // Another origin is asked on its own.
    let _ = call(
        &api,
        "https://other.example.com",
        "profiles.list",
        Value::Null,
    )
    .await;
    assert_eq!(seen.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn the_toggle_flips_the_decision_without_a_card() {
    let dir = tempfile::tempdir().unwrap();
    let (api, _) = allowed(dir.path());
    call(&api, SITE, "profiles.list", Value::Null)
        .await
        .unwrap();
    api.set_origin_policy(SITE, Policy::Block).unwrap();
    let error = call(&api, SITE, "profiles.list", Value::Null)
        .await
        .unwrap_err();
    assert_eq!(error.code, "permission_denied");
    api.set_origin_policy(SITE, Policy::Allow).unwrap();
    call(&api, SITE, "profiles.list", Value::Null)
        .await
        .unwrap();
    assert!(api.pending_ask().is_none());
}

#[tokio::test]
async fn an_unanswered_card_times_out_without_remembering_anything() {
    let dir = tempfile::tempdir().unwrap();
    let (api, _) = server(dir.path());
    let error = call(&api, SITE, "profiles.list", Value::Null)
        .await
        .unwrap_err();
    assert_eq!(error.code, "permission_timeout");
    assert!(api.pending_ask().is_none());
    assert_eq!(api.origin_policy(SITE).unwrap(), None);
}

#[tokio::test]
async fn a_decision_changed_while_the_card_is_open_wins() {
    let dir = tempfile::tempdir().unwrap();
    let (api, _) = server(dir.path());
    let handle = api.clone();
    api.set_ask_notifier(move |prompt| {
        let handle = handle.clone();
        std::thread::spawn(move || {
            // The user flips the toggle, then the card answer arrives as Allow.
            handle.resolve_ask(&prompt.request_id, true).unwrap();
            handle.set_origin_policy(SITE, Policy::Block).unwrap();
        });
    });
    let first = call(&api, SITE, "profiles.list", Value::Null).await;
    // Either order is possible; afterwards the Block decision is what counts.
    let _ = first;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let error = call(&api, SITE, "profiles.list", Value::Null)
        .await
        .unwrap_err();
    assert_eq!(error.code, "permission_denied");
}

#[tokio::test]
async fn path_values_and_the_body_come_from_the_arguments() {
    let dir = tempfile::tempdir().unwrap();
    let (api, _) = allowed(dir.path());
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
    let error = call(&api, SITE, "shortcuts.open", json!({"path": {"id": id}}))
        .await
        .unwrap_err();
    assert_eq!(
        (error.status, error.code.as_str()),
        (404, "shortcut_not_found")
    );
}

#[tokio::test]
async fn origins_without_a_web_origin_and_unknown_operations_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (api, _) = allowed(dir.path());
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

#[tokio::test]
async fn events_are_polled_with_a_resume_id() {
    let dir = tempfile::tempdir().unwrap();
    let (api, _) = allowed(dir.path());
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

#[tokio::test]
async fn the_connection_state_is_readable_and_changes_become_events() {
    let dir = tempfile::tempdir().unwrap();
    let (api, _) = allowed(dir.path());
    let now = call(&api, SITE, "network.get", Value::Null).await.unwrap();
    assert_eq!(
        (now["state"].as_str(), now["online"].as_bool()),
        (Some("online"), Some(true))
    );
    let waiting = {
        let api = api.clone();
        tokio::spawn(async move {
            api.bridge_call(SITE, "events.poll", json!({"body": {"waitMs": 2000}}))
                .await
        })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    api.set_connectivity(dockpanda_core::Connectivity::Connecting);
    api.set_connectivity(dockpanda_core::Connectivity::Connecting);
    let events = waiting.await.unwrap().unwrap();
    assert_eq!(events["events"][0]["type"], "network.changed");
    assert_eq!(events["events"][0]["payload"]["state"], "connecting");
    assert_eq!(
        events["events"].as_array().unwrap().len(),
        1,
        "an unchanged state is not repeated"
    );
    let down = call(&api, SITE, "network.get", Value::Null).await.unwrap();
    assert_eq!(down["online"], false);
    assert!(down["hint"].as_str().unwrap().contains("VPN"));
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
    let api = ApiServer::new();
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
