//! The state of a canvas gesture (pan or zoom of the page that arranges the panels), as plain data so the
//! rules can be tested without a window. While a gesture is active the host shows lightweight placeholders
//! instead of the real webviews; layouts written meanwhile are coalesced (the newest one wins) and applied
//! once per animation frame. A gesture nobody updates for [`GESTURE_TIMEOUT`] ends by itself, so a page that
//! crashed or forgot `endGesture` never leaves its panels hidden.

use super::PanelLayout;
use serde::Serialize;
use std::time::{Duration, Instant};

/// A gesture that got no `setLayout` and no new `beginGesture` for this long is over.
pub const GESTURE_TIMEOUT: Duration = Duration::from_secs(2);

/// What `panels.beginGesture` and `panels.endGesture` answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelGesture {
    /// Whether a gesture is active after the call.
    pub active: bool,
    /// How long the host waits for the next update before it ends the gesture itself.
    pub timeout_ms: u64,
}

impl PanelGesture {
    pub fn new(active: bool) -> Self {
        Self {
            active,
            timeout_ms: GESTURE_TIMEOUT.as_millis() as u64,
        }
    }
}

#[derive(Debug, Default)]
pub struct GestureState {
    last_update: Option<Instant>,
    pending: Option<PanelLayout>,
}

impl GestureState {
    pub fn is_active(&self) -> bool {
        self.last_update.is_some()
    }

    /// Starts a gesture, or keeps the running one alive. Returns true when it just started.
    pub fn begin(&mut self, now: Instant) -> bool {
        let started = !self.is_active();
        self.last_update = Some(now);
        started
    }

    /// Records the newest layout of the gesture, replacing one that was not applied yet. Returns false
    /// (and records nothing) when no gesture is active.
    pub fn update(&mut self, layout: PanelLayout, now: Instant) -> bool {
        if !self.is_active() {
            return false;
        }
        self.last_update = Some(now);
        self.pending = Some(layout);
        true
    }

    /// The layout to draw in the next frame, if one arrived since the last frame.
    pub fn take_pending(&mut self) -> Option<PanelLayout> {
        self.pending.take()
    }

    /// True when the gesture is active and nobody updated it for [`GESTURE_TIMEOUT`].
    pub fn expired(&self, now: Instant) -> bool {
        self.last_update
            .is_some_and(|last| now.saturating_duration_since(last) >= GESTURE_TIMEOUT)
    }

    /// Ends the gesture. Returns the layout that was never drawn, for the final restore.
    pub fn end(&mut self) -> Option<PanelLayout> {
        self.last_update = None;
        self.pending.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(revision: u64) -> PanelLayout {
        PanelLayout {
            revision,
            items: Vec::new(),
        }
    }

    #[test]
    fn a_gesture_starts_once_and_updates_need_it() {
        let now = Instant::now();
        let mut gesture = GestureState::default();
        assert!(!gesture.update(layout(1), now), "no gesture, no update");
        assert!(gesture.take_pending().is_none());
        assert!(gesture.begin(now));
        assert!(!gesture.begin(now), "a second begin only keeps it alive");
        assert!(gesture.is_active());
    }

    #[test]
    fn updates_within_a_frame_coalesce_to_the_newest() {
        let now = Instant::now();
        let mut gesture = GestureState::default();
        gesture.begin(now);
        for revision in 1..=5 {
            assert!(gesture.update(layout(revision), now));
        }
        assert_eq!(gesture.take_pending().map(|l| l.revision), Some(5));
        assert!(gesture.take_pending().is_none(), "one frame, one layout");
    }

    #[test]
    fn two_seconds_without_an_update_expire_the_gesture() {
        let start = Instant::now();
        let mut gesture = GestureState::default();
        assert!(!gesture.expired(start), "nothing to expire");
        gesture.begin(start);
        assert!(!gesture.expired(start + Duration::from_millis(1999)));
        assert!(gesture.expired(start + Duration::from_secs(2)));
        // An update keeps it alive from the moment it arrives.
        gesture.update(layout(1), start + Duration::from_millis(1500));
        assert!(!gesture.expired(start + Duration::from_millis(3000)));
        assert!(gesture.expired(start + Duration::from_millis(3500)));
    }

    #[test]
    fn ending_returns_the_layout_that_was_never_drawn() {
        let now = Instant::now();
        let mut gesture = GestureState::default();
        gesture.begin(now);
        gesture.update(layout(9), now);
        assert_eq!(gesture.end().map(|l| l.revision), Some(9));
        assert!(!gesture.is_active());
        assert!(gesture.end().is_none(), "ending twice is harmless");
    }

    #[test]
    fn the_answer_tells_the_client_how_often_to_update() {
        let answer = serde_json::to_value(PanelGesture::new(true)).unwrap();
        assert_eq!(
            answer,
            serde_json::json!({ "active": true, "timeoutMs": 2000 })
        );
    }
}
