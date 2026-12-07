//! Panel chrome: the header Panda draws inside a page panel's own webview. Header and content are one
//! component, so they move together. The header reports clicks and drags through `dockpanda-chrome:`
//! calls (see `dockpanda_api::parse_chrome_call`); a drag is carried out here, on the host: a worker reads
//! the pointer and places the webview itself, so there is no round trip to a page per frame. The registry
//! is updated as the panel moves, and `panel.moved` / `panel.resized` tell API clients.

use super::{apply_panel_action, area_bounds, main_page_area, BridgeNonces, PanelRegistry};
use dockpanda_api::{ChromeCall, DragMode, PanelAction, PanelChrome, Rect};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::Manager;

/// How often the host places the panel while its header is dragged (about 120 per second).
const FRAME: Duration = Duration::from_millis(8);
/// How often a drag is reported to API clients while it runs (the end is always reported).
const REPORT_EVERY: Duration = Duration::from_millis(100);
/// A drag whose end never arrived (the header was suspended or the page crashed) stops by itself.
const DRAG_LIMIT: Duration = Duration::from_secs(60);

struct Drag {
    id: u64,
    label: String,
}

/// Managed state: the chrome of every panel that has one, and the drag in progress (at most one).
#[derive(Default)]
pub(super) struct ChromeHost {
    panels: Mutex<HashMap<String, PanelChrome>>,
    drag: Mutex<Option<Drag>>,
    drags: AtomicU64,
}

impl ChromeHost {
    fn is_current(&self, id: u64) -> bool {
        self.drag
            .lock()
            .is_ok_and(|drag| drag.as_ref().is_some_and(|drag| drag.id == id))
    }
}

/// Remembers the header of a new panel.
pub(super) fn register(app: &tauri::AppHandle, label: &str, chrome: PanelChrome) {
    if let Some(host) = app.try_state::<ChromeHost>() {
        if let Ok(mut panels) = host.panels.lock() {
            panels.insert(label.to_owned(), chrome);
        }
    }
}

/// Forgets a closed panel's header, and its drag if one is running.
pub(super) fn forget(app: &tauri::AppHandle, label: &str) {
    let Some(host) = app.try_state::<ChromeHost>() else {
        return;
    };
    if let Ok(mut panels) = host.panels.lock() {
        panels.remove(label);
    }
    if let Ok(mut drag) = host.drag.lock() {
        if drag.as_ref().is_some_and(|drag| drag.label == label) {
            *drag = None;
        }
    };
}

/// True while the user is dragging this panel by its header.
pub(super) fn is_dragging(app: &tauri::AppHandle, label: &str) -> bool {
    app.try_state::<ChromeHost>().is_some_and(|host| {
        let dragging = host
            .drag
            .lock()
            .is_ok_and(|drag| drag.as_ref().is_some_and(|drag| drag.label == label));
        dragging
    })
}

/// A layout a dashboard writes while the user drags one of its panels keeps that panel where the drag has
/// it: the host owns the rectangle until the drag ends, so a dashboard that read the layout a moment ago
/// cannot snap the panel back.
pub(super) fn keep_dragged(
    app: &tauri::AppHandle,
    mut layout: dockpanda_api::PanelLayout,
) -> dockpanda_api::PanelLayout {
    let Some(registry) = app.try_state::<PanelRegistry>() else {
        return layout;
    };
    let Ok(state) = registry.state.lock() else {
        return layout;
    };
    for item in &mut layout.items {
        if is_dragging(app, &item.id) {
            if let Some((x, y, width, height)) = state.rect_of(&item.id) {
                item.x = x;
                item.y = y;
                item.width = width;
                item.height = height;
            }
        }
    }
    layout
}

/// Tells a panel's header that the panel was frozen or thawed, so its menu offers the right item.
pub(super) fn sync_frozen(webview: &tauri::Webview, frozen: bool) {
    let _ = webview.eval(dockpanda_api::frozen_script(frozen));
}

/// Answers a header's call. Runs on the UI thread, from the webview's new-window hook. The nonce shows the
/// call came from the header script of this very webview, and only a panel opened with chrome has a header.
pub(super) fn handle_call(app: &tauri::AppHandle, label: &str, call: ChromeCall) {
    let known = app
        .try_state::<BridgeNonces>()
        .and_then(|nonces| nonces.0.lock().ok().and_then(|map| map.get(label).cloned()));
    if known.as_deref() != Some(call.nonce.as_str()) {
        return;
    }
    let Some(host) = app.try_state::<ChromeHost>() else {
        return;
    };
    let buttons = host.panels.lock().ok().and_then(|panels| {
        panels.get(label).map(|chrome| {
            chrome
                .buttons
                .iter()
                .map(|b| b.id.clone())
                .collect::<Vec<_>>()
        })
    });
    let Some(buttons) = buttons else {
        return;
    };
    let profile_id = app.try_state::<PanelRegistry>().and_then(|registry| {
        registry
            .state
            .lock()
            .ok()
            .and_then(|state| state.panels.get(label).map(|panel| panel.profile_id))
    });
    let Some(profile_id) = profile_id else {
        return;
    };
    match call.op.as_str() {
        "button" => {
            let id = call.args.get("id").and_then(|id| id.as_str());
            if let (Some(id), Some(api)) = (
                id.filter(|id| buttons.iter().any(|known| known == id)),
                app.try_state::<dockpanda_api::ApiServer>(),
            ) {
                api.emit_chrome_button(label, profile_id, id);
            }
        }
        "freeze" => header_action(app, label, profile_id, PanelAction::Freeze),
        "unfreeze" => header_action(app, label, profile_id, PanelAction::Unfreeze),
        "drag.start" => {
            let mode = call
                .args
                .get("mode")
                .and_then(|mode| mode.as_str())
                .and_then(DragMode::parse);
            if let Some(mode) = mode {
                begin_drag(app, label, profile_id, mode);
            }
        }
        "drag.end" => end_drag(app, label),
        _ => {}
    }
}

/// Freeze and Unfreeze from the header's menu are the panel actions of the API, and are reported the same way.
fn header_action(app: &tauri::AppHandle, label: &str, profile_id: uuid::Uuid, action: PanelAction) {
    match apply_panel_action(app, label, action) {
        Ok(_) => {
            if let Some(api) = app.try_state::<dockpanda_api::ApiServer>() {
                api.emit_panel_action(label, profile_id, action);
            }
        }
        Err(error) => eprintln!("DockPanda could not run a panel header action: {error}"),
    }
}

fn end_drag(app: &tauri::AppHandle, label: &str) {
    if let Some(host) = app.try_state::<ChromeHost>() {
        if let Ok(mut drag) = host.drag.lock() {
            if drag.as_ref().is_some_and(|drag| drag.label == label) {
                *drag = None;
            }
        }
    }
}

fn begin_drag(app: &tauri::AppHandle, label: &str, profile_id: uuid::Uuid, mode: DragMode) {
    let Some(host) = app.try_state::<ChromeHost>() else {
        return;
    };
    let Ok(cursor) = app.cursor_position() else {
        return;
    };
    let Ok(area) = main_page_area(app) else {
        return;
    };
    let start = app.try_state::<PanelRegistry>().and_then(|registry| {
        registry
            .state
            .lock()
            .ok()
            .and_then(|state| state.rect_of(label))
    });
    let Some(start) = start else {
        return;
    };
    let id = host.drags.fetch_add(1, Ordering::SeqCst) + 1;
    if let Ok(mut drag) = host.drag.lock() {
        // A newer drag replaces an older one; the older worker sees its id is no longer current.
        *drag = Some(Drag {
            id,
            label: label.to_owned(),
        });
    }
    let (app, label) = (app.clone(), label.to_owned());
    std::thread::spawn(move || run_drag(&app, &label, profile_id, id, mode, cursor, start, area));
}

/// Places the panel under the pointer until the header says the button is up (or the limit passes).
#[allow(clippy::too_many_arguments)]
fn run_drag(
    app: &tauri::AppHandle,
    label: &str,
    profile_id: uuid::Uuid,
    id: u64,
    mode: DragMode,
    cursor0: tauri::PhysicalPosition<f64>,
    start: Rect,
    area: dockpanda_core::chrome::PageArea,
) {
    let Some(host) = app.try_state::<ChromeHost>() else {
        return;
    };
    let scale = if area.scale > 0.0 { area.scale } else { 1.0 };
    let began = Instant::now();
    let mut last_report = began;
    let mut current = start;
    let mut reported = start;
    while host.is_current(id) && began.elapsed() < DRAG_LIMIT {
        std::thread::sleep(FRAME);
        let Ok(cursor) = app.cursor_position() else {
            continue;
        };
        let delta = (
            (cursor.x - cursor0.x) / scale,
            (cursor.y - cursor0.y) / scale,
        );
        let next = mode.apply(start, delta);
        if next == current {
            continue;
        }
        current = next;
        if place(app, label, &area, current) && last_report.elapsed() >= REPORT_EVERY {
            report(app, label, profile_id, mode, current);
            reported = current;
            last_report = Instant::now();
        }
    }
    if current != reported {
        report(app, label, profile_id, mode, current);
    }
    // A drag the limit stopped is over too.
    if let Ok(mut drag) = host.drag.lock() {
        if drag.as_ref().is_some_and(|drag| drag.id == id) {
            *drag = None;
        }
    };
}

/// Moves the webview and records the rectangle. False when the panel is gone.
fn place(
    app: &tauri::AppHandle,
    label: &str,
    area: &dockpanda_core::chrome::PageArea,
    rect: Rect,
) -> bool {
    let Some(webview) = app.get_webview(label) else {
        return false;
    };
    let _ = webview.set_bounds(area_bounds(area, rect.0, rect.1, rect.2, rect.3));
    app.try_state::<PanelRegistry>()
        .and_then(|registry| {
            registry
                .state
                .lock()
                .ok()
                .map(|mut state| state.record_drag(label, rect))
        })
        .unwrap_or(false)
}

fn report(app: &tauri::AppHandle, label: &str, profile_id: uuid::Uuid, mode: DragMode, rect: Rect) {
    if let Some(api) = app.try_state::<dockpanda_api::ApiServer>() {
        match mode {
            DragMode::Move => api.emit_panel_moved(label, profile_id, rect),
            DragMode::Resize => api.emit_panel_resized(label, profile_id, rect),
        }
    }
}
