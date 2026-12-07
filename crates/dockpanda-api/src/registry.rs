//! What the launcher remembers about its panels, and the rules that keep a dashboard's windows
//! consistent with the launcher window. This is plain state: the host moves the webviews, and this
//! decides what the registry says about them, so the rules can be tested without a window.

use super::{PanelDescriptor, PanelLayout, PanelLayoutItem};
use std::collections::{HashMap, HashSet};

/// A rectangle in logical pixels of the page area: `(x, y, width, height)`.
pub type Rect = (f64, f64, f64, f64);

/// A move smaller than this, in logical pixels, is not recorded.
const RECORD_EPSILON: f64 = 0.01;
/// A panel a dashboard writes back this close to where the launcher recorded it was left alone.
const ECHO_TOLERANCE: f64 = 1.5;

fn rect(item: &PanelLayoutItem) -> Rect {
    (item.x, item.y, item.width, item.height)
}

fn within(a: Rect, b: Rect, tolerance: f64) -> bool {
    let near = |p: f64, q: f64| (p - q).abs() < tolerance;
    near(a.0, b.0) && near(a.1, b.1) && near(a.2, b.2) && near(a.3, b.3)
}

/// Smallest a panel can be made by dragging its corner, in logical pixels.
pub const MIN_DRAG_WIDTH: f64 = 160.0;
pub const MIN_DRAG_HEIGHT: f64 = 100.0;
const MAX_EXTENT: f64 = 16_384.0;

/// What a drag on a panel's own header does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragMode {
    /// The header moves the panel.
    Move,
    /// The corner grip resizes it.
    Resize,
}

impl DragMode {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "move" => Some(Self::Move),
            "resize" => Some(Self::Resize),
            _ => None,
        }
    }

    /// The rectangle after the pointer moved `(dx, dy)` logical pixels since the drag began at `start`.
    /// A panel never leaves the top-left of the page area, never gets smaller than a usable window and
    /// never passes the 16,384 px the layout accepts, so what the drag produces is always a valid layout.
    pub fn apply(self, start: Rect, (dx, dy): (f64, f64)) -> Rect {
        let (x, y, width, height) = start;
        match self {
            Self::Move => (
                (x + dx).clamp(0.0, (MAX_EXTENT - width).max(0.0)),
                (y + dy).clamp(0.0, (MAX_EXTENT - height).max(0.0)),
                width,
                height,
            ),
            Self::Resize => (
                x,
                y,
                (width + dx).clamp(MIN_DRAG_WIDTH, (MAX_EXTENT - x).max(MIN_DRAG_WIDTH)),
                (height + dy).clamp(MIN_DRAG_HEIGHT, (MAX_EXTENT - y).max(MIN_DRAG_HEIGHT)),
            ),
        }
    }
}

#[derive(Default)]
pub struct PanelRegistryState {
    /// Every panel, page or native, by id.
    pub panels: HashMap<String, PanelDescriptor>,
    /// The last committed arrangement, one item per panel.
    pub layout: HashMap<String, PanelLayoutItem>,
    /// Panels a dashboard positioned itself (opened with geometry, or named in a layout). Showing one
    /// never hides another panel.
    pub placed: HashSet<String>,
    /// The page that last arranged the placed panels (the dashboard). They are its windows: they show
    /// with it, step aside for Home or another page, and close with it.
    pub layout_owner: Option<String>,
    /// Placed panels hidden because their dashboard is not the page in front.
    pub suspended: Vec<String>,
    /// The revision a client writes against; read it through [`PanelRegistryState::settle`].
    pub revision: u64,
    /// What `layout` held when `revision` was last settled (nothing before the first look).
    settled: Option<u64>,
}

impl PanelRegistryState {
    /// Records where the launcher window puts every panel that follows it (a panel nobody placed),
    /// as `rect_of(panel id)` says, so the recorded layout always describes the panels as they are.
    /// Returns whether anything moved.
    pub fn record_following(&mut self, rect_of: impl Fn(&str) -> Rect) -> bool {
        let mut moved = false;
        for (id, item) in self.layout.iter_mut() {
            if self.placed.contains(id) {
                continue;
            }
            let next = rect_of(id);
            // A window too small to hold a panel (minimized, mid-resize) gives no rectangle to keep.
            if next.2 < 1.0 || next.3 < 1.0 || within(next, rect(item), RECORD_EPSILON) {
                continue;
            }
            item.x = next.0;
            item.y = next.1;
            item.width = next.2;
            item.height = next.3;
            moved = true;
        }
        moved
    }

    /// Records where the user dragged a panel by its own header. The host moved the view itself, so this
    /// only keeps the registry true: the panel is now one the user placed (it stops following the launcher
    /// window), and the layout a dashboard reads describes it where it is. Returns false for an unknown panel.
    pub fn record_drag(&mut self, id: &str, (x, y, width, height): Rect) -> bool {
        let Some(item) = self.layout.get_mut(id) else {
            return false;
        };
        item.x = x;
        item.y = y;
        item.width = width;
        item.height = height;
        self.placed.insert(id.to_owned());
        true
    }

    /// The rectangle the registry has for a panel.
    pub fn rect_of(&self, id: &str) -> Option<Rect> {
        self.layout.get(id).map(rect)
    }

    fn digest(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut items = self.layout.values().collect::<Vec<_>>();
        items.sort_by(|a, b| a.id.cmp(&b.id));
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for item in items {
            item.id.hash(&mut hasher);
            for part in [item.x, item.y, item.width, item.height] {
                part.to_bits().hash(&mut hasher);
            }
            item.z.hash(&mut hasher);
            item.visible.hash(&mut hasher);
            item.zoom.map(f64::to_bits).hash(&mut hasher);
        }
        hasher.finish()
    }

    /// The revision a client has to write against. A change the launcher made to the layout on its
    /// own (the window resized, a panel closed, Home hid the windows) advances it the next time it
    /// is looked at, so a dashboard that read the layout before the change gets a conflict and
    /// reads again, instead of writing its stale copy back over the change (which froze the page at
    /// a size the window no longer had).
    pub fn settle(&mut self) -> u64 {
        let now = self.digest();
        match self.settled {
            None => self.settled = Some(now),
            Some(before) if before != now => {
                self.settled = Some(now);
                self.revision = self.revision.saturating_add(1);
            }
            Some(_) => {}
        }
        self.revision
    }

    /// Whether `item`, as a dashboard wrote it back, leaves the panel where the launcher recorded it:
    /// a page that follows the window and was echoed as read, which keeps following the window. Any
    /// other rectangle is the dashboard moving the panel itself.
    pub fn keeps_following(&self, item: &PanelLayoutItem) -> bool {
        !self.placed.contains(&item.id)
            && self
                .layout
                .get(&item.id)
                .is_some_and(|recorded| within(rect(recorded), rect(item), ECHO_TOLERANCE))
    }

    /// Commits a layout the host has applied to the views. `front` is the page in front, which
    /// becomes the dashboard that owns the placed panels, unless they stepped aside for another page
    /// (then a write can only be the dashboard still running behind it).
    pub fn commit_layout(&mut self, layout: &PanelLayout, front: Option<&str>) {
        for item in &layout.items {
            if let Some(descriptor) = self.panels.get_mut(&item.id) {
                descriptor.visible = item.visible;
            }
            let follows = self.keeps_following(item);
            let mut next = item.clone();
            if follows {
                // Keep the exact rectangle the window gave it, not the dashboard's rounding of it.
                if let Some(recorded) = self.layout.get(&item.id) {
                    next.x = recorded.x;
                    next.y = recorded.y;
                    next.width = recorded.width;
                    next.height = recorded.height;
                }
            }
            self.layout.insert(item.id.clone(), next);
            if !follows {
                self.placed.insert(item.id.clone());
            }
        }
        if let Some(front) = front {
            let steady = self.layout_owner.is_none() || self.suspended.is_empty();
            if steady && !self.placed.contains(front) {
                self.layout_owner = Some(front.to_owned());
            }
        }
        self.revision = layout.revision;
        self.settled = Some(self.digest());
    }

    /// Forgets a panel that was closed. When it was the dashboard, the panels it placed are its
    /// windows and go with it: their ids come back for the caller to close, so nothing is left
    /// floating over another page.
    pub fn forget_panel(&mut self, id: &str) -> Vec<String> {
        self.panels.remove(id);
        self.layout.remove(id);
        self.placed.remove(id);
        self.suspended.retain(|other| other != id);
        if self.layout_owner.as_deref() != Some(id) {
            return Vec::new();
        }
        self.layout_owner = None;
        let mut windows = self.placed.iter().cloned().collect::<Vec<_>>();
        windows.sort();
        windows
    }

    /// Placed panels that are showing now: what Home takes with the dashboard.
    pub fn shown_placed(&self) -> Vec<String> {
        let mut shown = self
            .placed
            .iter()
            .filter(|id| self.panels.get(*id).is_some_and(|panel| panel.visible))
            .cloned()
            .collect::<Vec<_>>();
        shown.sort();
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PanelKind;

    fn panel(id: &str, visible: bool) -> PanelDescriptor {
        PanelDescriptor {
            panel_id: id.to_owned(),
            kind: PanelKind::Web,
            native_window: None,
            url: "https://example.com/".to_owned(),
            profile_id: uuid::Uuid::nil(),
            profile: "default".to_owned(),
            visible,
            title: String::new(),
        }
    }

    fn item(id: &str, rect: Rect, z: i32, visible: bool) -> PanelLayoutItem {
        PanelLayoutItem {
            id: id.to_owned(),
            x: rect.0,
            y: rect.1,
            width: rect.2,
            height: rect.3,
            z,
            visible,
            zoom: None,
        }
    }

    /// A dashboard page that follows the window and two windows it placed, looked at once (revision 7).
    fn registry() -> PanelRegistryState {
        let mut state = PanelRegistryState::default();
        for (id, rect, z, visible) in [
            ("page", (0.0, 0.0, 800.0, 600.0), 0, true),
            ("a", (100.0, 100.0, 300.0, 200.0), 1, true),
            ("b", (200.0, 150.0, 300.0, 200.0), 2, true),
        ] {
            state.panels.insert(id.to_owned(), panel(id, visible));
            state
                .layout
                .insert(id.to_owned(), item(id, rect, z, visible));
        }
        state.placed.insert("a".to_owned());
        state.placed.insert("b".to_owned());
        state.layout_owner = Some("page".to_owned());
        state.revision = 7;
        assert_eq!(state.settle(), 7);
        state
    }

    fn layout_of(state: &PanelRegistryState, revision: u64) -> PanelLayout {
        let mut items = state.layout.values().cloned().collect::<Vec<_>>();
        items.sort_by(|a, b| a.id.cmp(&b.id));
        PanelLayout { revision, items }
    }

    const WIDE: Rect = (0.0, 0.0, 1200.0, 700.0);

    #[test]
    fn the_first_look_keeps_the_revision_the_registry_started_with() {
        let mut state = PanelRegistryState::default();
        assert_eq!(state.settle(), 0);
        state
            .layout
            .insert("page".to_owned(), item("page", WIDE, 0, true));
        // Panels opened before the first look are the starting point, not a change.
        assert_eq!(state.settle(), 1);
    }

    #[test]
    fn the_window_moves_only_the_panels_that_follow_it() {
        let mut state = registry();
        assert!(state.record_following(|_| WIDE));
        assert_eq!(rect(&state.layout["page"]), WIDE);
        assert_eq!(rect(&state.layout["a"]), (100.0, 100.0, 300.0, 200.0));
        assert_eq!(rect(&state.layout["b"]), (200.0, 150.0, 300.0, 200.0));
    }

    #[test]
    fn a_move_is_a_new_revision_and_the_same_place_is_not() {
        let mut state = registry();
        assert!(state.record_following(|_| WIDE));
        assert_eq!(state.settle(), 8);
        assert!(!state.record_following(|_| WIDE));
        assert_eq!(state.settle(), 8);
    }

    #[test]
    fn a_window_too_small_for_a_panel_records_nothing() {
        let mut state = registry();
        assert!(!state.record_following(|_| (0.0, 0.0, 0.0, 0.0)));
        assert!(!state.record_following(|_| (0.0, 0.0, 800.0, 0.5)));
        assert_eq!(rect(&state.layout["page"]), (0.0, 0.0, 800.0, 600.0));
        assert_eq!(state.settle(), 7);
    }

    #[test]
    fn the_window_fits_each_panel_with_its_own_rectangle() {
        let mut state = registry();
        // Only the panel the shell left room beside is inset.
        let inset = (40.0, 0.0, 760.0, 600.0);
        assert!(state.record_following(|id| if id == "page" { inset } else { WIDE }));
        assert_eq!(rect(&state.layout["page"]), inset);
    }

    #[test]
    fn a_page_written_back_as_read_keeps_following_the_window() {
        let state = registry();
        let echo = state.layout["page"].clone();
        assert!(state.keeps_following(&echo));
        let mut rounded = echo;
        rounded.width += 1.0;
        assert!(state.keeps_following(&rounded));
    }

    #[test]
    fn a_page_the_dashboard_moved_is_placed() {
        let state = registry();
        let moved = item("page", (50.0, 50.0, 400.0, 300.0), 0, true);
        assert!(!state.keeps_following(&moved));
    }

    #[test]
    fn a_placed_panel_never_follows_the_window() {
        let state = registry();
        let echo = state.layout["a"].clone();
        assert!(!state.keeps_following(&echo));
        assert!(!state.keeps_following(&item("nobody", (0.0, 0.0, 10.0, 10.0), 0, true)));
    }

    #[test]
    fn a_dashboard_that_read_before_a_resize_is_refused_and_reads_again() {
        let mut state = registry();
        // The dashboard reads the layout at 800 x 600, then the window grows.
        let read = state.settle();
        let stale_page = state.layout["page"].clone();
        state.record_following(|_| WIDE);
        // It writes the revision it read plus one; the host wants one more than that now.
        let wanted = state.settle() + 1;
        assert_ne!(read + 1, wanted);
        // Had the stale copy got through, the old rectangle would have read as the dashboard moving
        // the page, and frozen it.
        assert!(!state.keeps_following(&stale_page));
        // After reading again, writing back what it read leaves the page following the window.
        let fresh = state.layout["page"].clone();
        assert!(state.keeps_following(&fresh));
    }

    #[test]
    fn whatever_the_launcher_changes_on_its_own_is_a_new_revision() {
        let mut state = registry();
        // Home hides a window.
        if let Some(item) = state.layout.get_mut("a") {
            item.visible = false;
        }
        assert_eq!(state.settle(), 8);
        // A window closes.
        state.forget_panel("b");
        assert_eq!(state.settle(), 9);
        // Nothing changed since the last look.
        assert_eq!(state.settle(), 9);
    }

    #[test]
    fn a_committed_layout_is_the_new_starting_point() {
        let mut state = registry();
        let mut layout = layout_of(&state, 8);
        for item in layout.items.iter_mut() {
            if item.id == "a" {
                item.x += 10.0;
            }
        }
        state.commit_layout(&layout, Some("page"));
        assert_eq!(state.revision, 8);
        assert_eq!(state.settle(), 8);
        assert_eq!(rect(&state.layout["a"]), (110.0, 100.0, 300.0, 200.0));
    }

    #[test]
    fn a_committed_layout_places_the_panels_it_moved_and_not_the_page_it_echoed() {
        let mut state = registry();
        state.placed.clear();
        state.layout_owner = None;
        let layout = PanelLayout {
            revision: 8,
            items: vec![
                item("page", (0.0, 0.0, 800.0, 600.0), 0, true),
                item("a", (10.0, 10.0, 300.0, 200.0), 1, true),
                item("b", (200.0, 150.0, 300.0, 200.0), 2, false),
            ],
        };
        state.commit_layout(&layout, Some("page"));
        assert!(!state.placed.contains("page"));
        assert!(state.placed.contains("a"));
        // `b` came back exactly as recorded, so nobody moved it.
        assert!(!state.placed.contains("b"));
        assert_eq!(rect(&state.layout["a"]), (10.0, 10.0, 300.0, 200.0));
        assert!(!state.panels["b"].visible);
        assert!(!state.layout["b"].visible);
        assert_eq!(state.revision, 8);
        assert_eq!(state.layout_owner.as_deref(), Some("page"));
    }

    #[test]
    fn a_page_echoed_within_a_pixel_keeps_the_rectangle_the_window_gave_it() {
        let mut state = registry();
        let mut layout = layout_of(&state, 8);
        for item in layout.items.iter_mut() {
            if item.id == "page" {
                item.x = 0.4;
                item.width = 800.9;
            }
        }
        state.commit_layout(&layout, Some("page"));
        assert_eq!(rect(&state.layout["page"]), (0.0, 0.0, 800.0, 600.0));
        assert!(!state.placed.contains("page"));
    }

    #[test]
    fn the_dashboard_stays_the_owner_while_its_windows_step_aside() {
        let mut state = registry();
        state.suspended = vec!["a".to_owned(), "b".to_owned()];
        let layout = layout_of(&state, 8);
        // Another page is in front; the write is the dashboard still running behind it.
        state.commit_layout(&layout, Some("other"));
        assert_eq!(state.layout_owner.as_deref(), Some("page"));
    }

    #[test]
    fn the_front_page_becomes_the_owner_when_nobody_owned_the_windows() {
        let mut state = registry();
        state.layout_owner = None;
        state.suspended = vec!["a".to_owned()];
        let layout = layout_of(&state, 8);
        state.commit_layout(&layout, Some("other"));
        assert_eq!(state.layout_owner.as_deref(), Some("other"));
    }

    #[test]
    fn a_placed_panel_in_front_is_never_the_owner() {
        let mut state = registry();
        state.layout_owner = None;
        let layout = layout_of(&state, 8);
        state.commit_layout(&layout, Some("a"));
        assert_eq!(state.layout_owner, None);
    }

    #[test]
    fn closing_the_dashboard_closes_its_windows() {
        let mut state = registry();
        state.suspended = vec!["b".to_owned()];
        let windows = state.forget_panel("page");
        assert_eq!(windows, vec!["a".to_owned(), "b".to_owned()]);
        assert_eq!(state.layout_owner, None);
        assert!(!state.panels.contains_key("page"));
        assert!(!state.layout.contains_key("page"));
        assert_eq!(state.settle(), 8);
        // The windows are closed one by one, and closing them closes nothing else.
        assert!(state.forget_panel("a").is_empty());
        assert!(state.forget_panel("b").is_empty());
        assert!(state.panels.is_empty() && state.layout.is_empty());
        assert!(state.placed.is_empty() && state.suspended.is_empty());
    }

    #[test]
    fn closing_a_window_leaves_the_dashboard_and_the_others_alone() {
        let mut state = registry();
        state.suspended = vec!["a".to_owned()];
        assert!(state.forget_panel("a").is_empty());
        assert!(state.panels.contains_key("page") && state.panels.contains_key("b"));
        assert!(state.suspended.is_empty());
        assert_eq!(state.layout_owner.as_deref(), Some("page"));
        assert!(state.placed.contains("b"));
        assert_eq!(state.settle(), 8);
    }

    #[test]
    fn closing_a_page_that_owns_nothing_closes_nothing() {
        let mut state = registry();
        state
            .panels
            .insert("other".to_owned(), panel("other", false));
        state
            .layout
            .insert("other".to_owned(), item("other", WIDE, 0, false));
        assert!(state.forget_panel("other").is_empty());
        assert!(state.placed.contains("a") && state.placed.contains("b"));
    }

    #[test]
    fn home_takes_the_windows_that_are_showing() {
        let mut state = registry();
        if let Some(panel) = state.panels.get_mut("b") {
            panel.visible = false;
        }
        assert_eq!(state.shown_placed(), vec!["a".to_owned()]);
    }

    #[test]
    fn dragging_a_panel_by_its_header_keeps_it_where_it_was_left() {
        let mut state = registry();
        // The dashboard's own page follows the window; the user drags a window it does not own.
        assert!(state.record_drag("page", (50.0, 40.0, 400.0, 300.0)));
        assert_eq!(state.rect_of("page"), Some((50.0, 40.0, 400.0, 300.0)));
        assert!(
            state.placed.contains("page"),
            "a dragged panel stops following the window"
        );
        assert!(
            !state.record_following(|_| WIDE),
            "and the window no longer moves it"
        );
        assert_eq!(state.rect_of("page"), Some((50.0, 40.0, 400.0, 300.0)));
        assert!(!state.record_drag("gone", (0.0, 0.0, 10.0, 10.0)));
    }

    #[test]
    fn a_drag_is_a_new_revision_and_the_layout_still_lists_every_panel_once() {
        let mut state = registry();
        assert_eq!(state.settle(), 7);
        state.record_drag("a", (140.0, 120.0, 300.0, 200.0));
        assert_eq!(state.settle(), 8);
        assert_eq!(state.settle(), 8, "looking again changes nothing");
        // A dashboard that read revision 7 is refused; one that writes back what it reads at 8 is not.
        let layout = layout_of(&state, 9);
        assert_eq!(layout.items.len(), 3);
        assert_eq!(layout.validate(), Ok(()));
        let ids: Vec<_> = layout.items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "page"]);
    }

    #[test]
    fn a_drag_stays_inside_the_page_and_the_layout_limits() {
        let start = (100.0, 100.0, 300.0, 200.0);
        assert_eq!(
            DragMode::Move.apply(start, (25.0, -10.0)),
            (125.0, 90.0, 300.0, 200.0)
        );
        assert_eq!(
            DragMode::Move.apply(start, (-500.0, -500.0)),
            (0.0, 0.0, 300.0, 200.0)
        );
        let far = DragMode::Move.apply(start, (99_999.0, 99_999.0));
        assert_eq!(far, (16_084.0, 16_184.0, 300.0, 200.0));
        assert_eq!(
            DragMode::Resize.apply(start, (50.0, 30.0)),
            (100.0, 100.0, 350.0, 230.0)
        );
        let small = DragMode::Resize.apply(start, (-900.0, -900.0));
        assert_eq!((small.2, small.3), (MIN_DRAG_WIDTH, MIN_DRAG_HEIGHT));
        let big = DragMode::Resize.apply(start, (99_999.0, 99_999.0));
        assert_eq!((big.2, big.3), (16_284.0, 16_284.0));
        for rect in [far, small, big] {
            let item = item("p", rect, 0, true);
            let layout = PanelLayout {
                revision: 1,
                items: vec![item],
            };
            assert_eq!(layout.validate(), Ok(()), "{rect:?}");
        }
    }

    #[test]
    fn drag_modes_are_named_move_and_resize() {
        assert_eq!(DragMode::parse("move"), Some(DragMode::Move));
        assert_eq!(DragMode::parse("resize"), Some(DragMode::Resize));
        assert_eq!(DragMode::parse("rotate"), None);
    }
}
