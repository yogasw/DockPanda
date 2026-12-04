use super::PanelAction;
use axum::response::sse::Event;
use serde::Serialize;
use std::{
    collections::VecDeque,
    convert::Infallible,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::broadcast;
use uuid::Uuid;

const RETAINED_EVENTS: usize = 128;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PanelEvent {
    id: Uuid,
    #[serde(rename = "type")]
    kind: &'static str,
    timestamp: u64,
    profile_id: Uuid,
    panel_id: String,
    payload: serde_json::Value,
}

pub struct EventBus {
    recent: Mutex<VecDeque<PanelEvent>>,
    live: broadcast::Sender<PanelEvent>,
    last_window: Mutex<Option<super::WindowState>>,
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            recent: Mutex::new(VecDeque::with_capacity(RETAINED_EVENTS)),
            live: broadcast::channel(RETAINED_EVENTS).0,
            last_window: Mutex::new(None),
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
            PanelAction::Close => ("panel.closed", "closed"),
            PanelAction::Back => ("panel.changed", "back"),
            PanelAction::Forward => ("panel.changed", "forward"),
            PanelAction::Reload => ("panel.changed", "reloaded"),
            PanelAction::Stop => ("panel.changed", "stopped"),
            PanelAction::Navigate => ("panel.changed", "navigating"),
        };
        self.emit(
            panel_id,
            profile_id,
            kind,
            serde_json::json!({ "action": action }),
        );
    }

    pub fn navigated(&self, panel_id: &str, profile_id: Uuid, url: &str) {
        let payload = serde_json::json!({ "url": url });
        self.emit(panel_id, profile_id, "panel.navigated", payload);
    }

    pub fn title(&self, panel_id: &str, profile_id: Uuid, title: &str) {
        let payload = serde_json::json!({ "title": title });
        self.emit(panel_id, profile_id, "panel.title", payload);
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
            panel_id: panel_id.to_owned(),
            payload,
        };
        if recent.len() == RETAINED_EVENTS {
            recent.pop_front();
        }
        recent.push_back(event.clone());
        let _ = self.live.send(event);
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

    /// A pairing request is waiting for the user (`connect.requested`).
    pub fn connect_requested(&self, request_id: &str, origin: &str, name: &str) {
        let payload =
            serde_json::json!({ "requestId": request_id, "origin": origin, "name": name });
        self.emit("", Uuid::nil(), "connect.requested", payload);
    }

    /// `still_valid` is asked before every event; the stream ends when it
    /// returns false (its token was replaced or its grant revoked).
    pub fn subscribe<F: Fn() -> bool + Send + 'static>(
        &self,
        last_id: Option<Uuid>,
        still_valid: F,
    ) -> impl futures_util::Stream<Item = Result<Event, Infallible>> + use<F> {
        let recent = self.recent.lock().ok();
        let mut backlog = VecDeque::new();
        if let (Some(last_id), Some(recent)) = (last_id, recent.as_ref()) {
            if let Some(index) = recent.iter().position(|event| event.id == last_id) {
                backlog.extend(recent.iter().skip(index + 1).cloned());
            }
        }
        let receiver = self.live.subscribe();
        drop(recent);

        futures_util::stream::unfold(
            (backlog, receiver, still_valid),
            |(mut backlog, mut receiver, still_valid)| async move {
                let event = match backlog.pop_front() {
                    Some(event) => event,
                    None => receiver.recv().await.ok()?,
                };
                if !still_valid() {
                    return None;
                }
                let event = Event::default()
                    .id(event.id.to_string())
                    .event(event.kind)
                    .json_data(event)
                    .ok()?;
                Some((Ok(event), (backlog, receiver, still_valid)))
            },
        )
    }
}
