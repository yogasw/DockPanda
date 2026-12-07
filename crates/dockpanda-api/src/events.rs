use super::PanelAction;
use serde::Serialize;
use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::broadcast;
use uuid::Uuid;

const RETAINED_EVENTS: usize = 128;
/// Longest notification title and body forwarded to clients, in characters.
const MAX_NOTIFICATION_TITLE: usize = 200;
const MAX_NOTIFICATION_BODY: usize = 600;
/// Scheme of the URL the notification shim hands to `window.open`.
const NOTIFICATION_REPORT_SCHEME: &str = "dockpanda-notification";
const MAX_NOTIFICATION_REPORT: usize = 8192;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PanelEvent {
    id: Uuid,
    #[serde(rename = "type")]
    kind: &'static str,
    timestamp: u64,
    /// Absent on window and capability events, which belong to no panel.
    #[serde(skip_serializing_if = "Option::is_none")]
    profile_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    panel_id: Option<String>,
    payload: serde_json::Value,
}

pub struct EventBus {
    recent: Mutex<VecDeque<PanelEvent>>,
    /// Last unread count reported per panel, so `panel.badge` fires on change only.
    badges: Mutex<HashMap<String, u32>>,
    live: broadcast::Sender<PanelEvent>,
    last_window: Mutex<Option<super::WindowState>>,
    /// The host's hook for theme changes (it tells the local shell).
    theme_listener: Mutex<Option<ThemeListener>>,
    /// The host's hook for manifest changes (it tells the local shell).
    manifest_listener: Mutex<Option<ManifestListener>>,
}

type ThemeListener = Box<dyn Fn(&dockpanda_core::Theme) + Send + Sync>;
type ManifestListener = Box<dyn Fn(Uuid) + Send + Sync>;

impl EventBus {
    pub fn new() -> Self {
        Self {
            recent: Mutex::new(VecDeque::with_capacity(RETAINED_EVENTS)),
            badges: Mutex::new(HashMap::new()),
            live: broadcast::channel(RETAINED_EVENTS).0,
            last_window: Mutex::new(None),
            theme_listener: Mutex::new(None),
            manifest_listener: Mutex::new(None),
        }
    }

    pub fn set_theme_listener(&self, listener: ThemeListener) {
        if let Ok(mut slot) = self.theme_listener.lock() {
            *slot = Some(listener);
        }
    }

    pub fn set_manifest_listener(&self, listener: ManifestListener) {
        if let Ok(mut slot) = self.manifest_listener.lock() {
            *slot = Some(listener);
        }
    }

    /// A shortcut's manifest changed (or the shortcut was created from one).
    pub fn manifest_changed(&self, id: Uuid, manifest: &dockpanda_core::Manifest) {
        let payload = serde_json::json!({ "shortcutId": id, "manifest": manifest.to_value() });
        self.emit_global("shortcut.manifest.changed", payload);
        if let Ok(slot) = self.manifest_listener.lock() {
            if let Some(listener) = slot.as_ref() {
                listener(id);
            }
        }
    }

    /// The shell theme changed; `theme` is the stored value (the default after a reset).
    pub fn theme_changed(&self, theme: &dockpanda_core::Theme) {
        let payload = serde_json::to_value(theme).unwrap_or_default();
        self.emit_global("theme.changed", payload);
        if let Ok(slot) = self.theme_listener.lock() {
            if let Some(listener) = slot.as_ref() {
                listener(theme);
            }
        }
    }

    pub fn opened(&self, panel_id: &str, profile_id: Uuid) {
        let payload = serde_json::json!({ "action": "opened" });
        self.emit(panel_id, profile_id, "panel.changed", payload);
    }

    pub fn action(&self, panel_id: &str, profile_id: Uuid, action: PanelAction) {
        let (kind, action) = match action {
            PanelAction::Focus => ("panel.changed", "focused"),
            PanelAction::Hide => ("panel.changed", "hidden"),
            PanelAction::Show => ("panel.changed", "shown"),
            PanelAction::Maximize => ("panel.changed", "maximized"),
            PanelAction::Freeze => ("panel.changed", "frozen"),
            PanelAction::Unfreeze => ("panel.changed", "unfrozen"),
            PanelAction::Close => ("panel.closed", "closed"),
            PanelAction::Back => ("panel.changed", "back"),
            PanelAction::Forward => ("panel.changed", "forward"),
            PanelAction::Reload => ("panel.changed", "reloaded"),
            PanelAction::Stop => ("panel.changed", "stopped"),
            PanelAction::Navigate => ("panel.changed", "navigating"),
        };
        if kind == "panel.closed" {
            if let Ok(mut badges) = self.badges.lock() {
                badges.remove(panel_id);
            }
        }
        self.emit(
            panel_id,
            profile_id,
            kind,
            serde_json::json!({ "action": action }),
        );
    }

    /// A button of a panel's chrome was clicked (`chrome.button`). `id` is the panel, `button` the button id.
    pub fn chrome_button(&self, panel_id: &str, profile_id: Uuid, button: &str) {
        let payload = serde_json::json!({ "id": panel_id, "button": truncate_chars(button, 64) });
        self.emit(panel_id, profile_id, "chrome.button", payload);
    }

    /// The user moved a panel by its header (`panel.moved`). Logical pixels in the launcher window.
    pub fn panel_moved(&self, panel_id: &str, profile_id: Uuid, rect: (f64, f64, f64, f64)) {
        self.emit(panel_id, profile_id, "panel.moved", rect_payload(rect));
    }

    /// The user resized a panel by its header (`panel.resized`).
    pub fn panel_resized(&self, panel_id: &str, profile_id: Uuid, rect: (f64, f64, f64, f64)) {
        self.emit(panel_id, profile_id, "panel.resized", rect_payload(rect));
    }

    /// A canvas gesture began or ended (`panels.gesture`). `reason` is `begin`, `end` or `timeout`.
    pub fn gesture(&self, active: bool, reason: &str) {
        let payload = serde_json::json!({ "active": active, "reason": reason });
        self.emit_global("panels.gesture", payload);
    }

    pub fn navigated(&self, panel_id: &str, profile_id: Uuid, url: &str) {
        let payload = serde_json::json!({ "url": url });
        self.emit(panel_id, profile_id, "panel.navigated", payload);
    }

    pub fn title(&self, panel_id: &str, profile_id: Uuid, title: &str) {
        let payload = serde_json::json!({ "title": title });
        self.emit(panel_id, profile_id, "panel.title", payload);
        let count = badge_count(title);
        let changed = self
            .badges
            .lock()
            .map(|mut badges| {
                let previous = if count == 0 {
                    badges.remove(panel_id)
                } else {
                    badges.insert(panel_id.to_owned(), count)
                };
                previous.unwrap_or(0) != count
            })
            .unwrap_or(false);
        if changed {
            let payload = serde_json::json!({ "count": count });
            self.emit(panel_id, profile_id, "panel.badge", payload);
        }
    }

    /// A page showed a `Notification`; the host reports title and body only.
    pub fn notification(&self, panel_id: &str, profile_id: Uuid, title: &str, body: &str) {
        let payload = serde_json::json!({
            "title": truncate_chars(title, MAX_NOTIFICATION_TITLE),
            "body": truncate_chars(body, MAX_NOTIFICATION_BODY),
        });
        self.emit(panel_id, profile_id, "panel.notification", payload);
    }

    /// The launcher window entered or left fullscreen (`enabled` is the actual state).
    pub fn fullscreen(&self, enabled: bool) {
        let payload = serde_json::json!({ "enabled": enabled });
        self.emit_global("window.fullscreen", payload);
    }

    /// The set of available features changed; clients should read `GET /v1/capabilities` again.
    pub fn capabilities_changed(&self, reason: &str) {
        let payload = serde_json::json!({ "reason": truncate_chars(reason, 120) });
        self.emit_global("capabilities.changed", payload);
    }

    pub fn new_window(&self, panel_id: &str, profile_id: Uuid, url: &str) {
        let payload = serde_json::json!({ "url": url, "disposition": "tab" });
        self.emit(panel_id, profile_id, "panel.newWindow", payload);
    }

    pub fn has_subscribers(&self) -> bool {
        self.live.receiver_count() > 0
    }

    fn emit(
        &self,
        panel_id: &str,
        profile_id: Uuid,
        kind: &'static str,
        payload: serde_json::Value,
    ) {
        self.push(Some(panel_id), Some(profile_id), kind, payload);
    }

    fn emit_global(&self, kind: &'static str, payload: serde_json::Value) {
        self.push(None, None, kind, payload);
    }

    fn push(
        &self,
        panel_id: Option<&str>,
        profile_id: Option<Uuid>,
        kind: &'static str,
        payload: serde_json::Value,
    ) {
        let Ok(mut recent) = self.recent.lock() else {
            return;
        };
        let event = PanelEvent {
            id: Uuid::new_v4(),
            kind,
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|elapsed| elapsed.as_millis() as u64)
                .unwrap_or_default(),
            profile_id,
            panel_id: panel_id.map(str::to_owned),
            payload,
        };
        if recent.len() == RETAINED_EVENTS {
            recent.pop_front();
        }
        recent.push_back(event.clone());
        let _ = self.live.send(event);
    }

    /// The connection to the app's server changed (`network.changed`).
    pub fn network_changed(&self, payload: &serde_json::Value) {
        self.emit_global("network.changed", payload.clone());
    }

    /// The launcher window changed (`window.state`). It belongs to no panel.
    pub fn window_state(&self, window: &super::WindowState) {
        if let Ok(mut last) = self.last_window.lock() {
            *last = Some(*window);
        }
        let payload = serde_json::to_value(window).unwrap_or_default();
        self.emit("", Uuid::nil(), "window.state", payload);
    }

    /// Like [`EventBus::window_state`], but silent when nothing changed since
    /// the last event.
    pub fn window_state_if_changed(&self, window: &super::WindowState) {
        let unchanged = self
            .last_window
            .lock()
            .is_ok_and(|last| last.as_ref() == Some(window));
        if !unchanged {
            self.window_state(window);
        }
    }

    /// Events after `last_id` (all retained ones newer than it), or, when
    /// there are none, the next live event within `wait`. Returns at most `max`.
    /// Backs the bridge's `events.poll`, which replaces the event stream.
    pub async fn poll(
        &self,
        last_id: Option<Uuid>,
        wait: std::time::Duration,
        max: usize,
    ) -> Vec<serde_json::Value> {
        let mut receiver = self.live.subscribe();
        let mut found: Vec<PanelEvent> = Vec::new();
        if let (Some(last_id), Ok(recent)) = (last_id, self.recent.lock()) {
            if let Some(index) = recent.iter().position(|event| event.id == last_id) {
                found.extend(recent.iter().skip(index + 1).cloned());
            }
        }
        if found.is_empty() {
            if let Ok(Ok(event)) = tokio::time::timeout(wait, receiver.recv()).await {
                found.push(event);
            }
        }
        while let Ok(event) = receiver.try_recv() {
            if !found.iter().any(|seen| seen.id == event.id) {
                found.push(event);
            }
        }
        found.truncate(max);
        found
            .iter()
            .filter_map(|event| serde_json::to_value(event).ok())
            .collect()
    }
}

/// Unread count from a page title shaped `(N) …` or `[N] …`, else 0.
pub fn badge_count(title: &str) -> u32 {
    let title = title.trim_start();
    let mut chars = title.chars();
    let close = match chars.next() {
        Some('(') => ')',
        Some('[') => ']',
        _ => return 0,
    };
    let rest = chars.as_str();
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 || digits > 6 {
        return 0;
    }
    let after = &rest[digits..];
    match after.strip_prefix(close) {
        Some(tail) if tail.is_empty() || tail.starts_with(char::is_whitespace) => {
            rest[..digits].parse().unwrap_or(0)
        }
        _ => 0,
    }
}

/// Title and body from the URL the notification shim passes to `window.open`.
/// Returns `None` for any other URL.
pub fn parse_notification_report(url: &str) -> Option<(String, String)> {
    if url.len() > MAX_NOTIFICATION_REPORT {
        return None;
    }
    let url = url::Url::parse(url).ok()?;
    if url.scheme() != NOTIFICATION_REPORT_SCHEME {
        return None;
    }
    let (mut title, mut body) = (String::new(), String::new());
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "title" => title = value.into_owned(),
            "body" => body = value.into_owned(),
            _ => {}
        }
    }
    let clean = |text: String| text.chars().filter(|c| !c.is_control()).collect::<String>();
    Some((clean(title), clean(body)))
}

/// Script injected into every panel. It wraps `window.Notification` so a
/// construction is also reported through `window.open`, which the host
/// already intercepts; the page still gets its own `Notification`.
pub const NOTIFICATION_SHIM: &str = include_str!("notification-shim.js");

fn rect_payload((x, y, width, height): (f64, f64, f64, f64)) -> serde_json::Value {
    serde_json::json!({ "x": x, "y": y, "width": width, "height": height })
}

fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_counts_come_from_leading_brackets_only() {
        assert_eq!(badge_count("(3) Inbox"), 3);
        assert_eq!(badge_count("  [12] Chat"), 12);
        assert_eq!(badge_count("(7)"), 7);
        assert_eq!(badge_count("Inbox (3)"), 0);
        assert_eq!(badge_count("(3)Inbox"), 0);
        assert_eq!(badge_count("(a) Inbox"), 0);
        assert_eq!(badge_count("() Inbox"), 0);
        assert_eq!(badge_count("(1234567) Inbox"), 0);
        assert_eq!(badge_count("(3] Inbox"), 0);
        assert_eq!(badge_count(""), 0);
    }

    #[test]
    fn notification_reports_are_parsed_and_sanitised() {
        let report = "dockpanda-notification:?title=New%20DM&body=Hi%0A%20there";
        assert_eq!(
            parse_notification_report(report),
            Some(("New DM".into(), "Hi there".into()))
        );
        assert_eq!(
            parse_notification_report("https://example.com/?title=x"),
            None
        );
        assert_eq!(parse_notification_report("not a url"), None);
        let long = format!("dockpanda-notification:?title={}", "a".repeat(9000));
        assert_eq!(parse_notification_report(&long), None);
    }

    #[test]
    fn chrome_and_gesture_events_carry_their_payloads() {
        let bus = EventBus::new();
        let profile = Uuid::nil();
        bus.chrome_button("panel-1", profile, "add");
        bus.panel_moved("panel-1", profile, (10.0, 20.0, 300.0, 200.0));
        bus.panel_resized("panel-1", profile, (10.0, 20.0, 400.0, 250.0));
        bus.gesture(true, "begin");
        bus.gesture(false, "timeout");
        let recent = bus.recent.lock().unwrap();
        let kinds: Vec<_> = recent.iter().map(|e| e.kind).collect();
        assert_eq!(
            kinds,
            [
                "chrome.button",
                "panel.moved",
                "panel.resized",
                "panels.gesture",
                "panels.gesture"
            ]
        );
        assert_eq!(
            recent[0].payload,
            serde_json::json!({ "id": "panel-1", "button": "add" })
        );
        assert_eq!(recent[0].panel_id.as_deref(), Some("panel-1"));
        assert_eq!(
            recent[1].payload,
            serde_json::json!({ "x": 10.0, "y": 20.0, "width": 300.0, "height": 200.0 })
        );
        assert_eq!(recent[2].payload["width"], 400.0);
        assert_eq!(recent[3].panel_id, None, "a gesture belongs to no panel");
        assert_eq!(
            recent[4].payload,
            serde_json::json!({ "active": false, "reason": "timeout" })
        );
    }
}
