//! Native app panels: desktop app windows embedded in the launcher window.
//! The OS work is in `dockpanda-native`; this module keeps the panel registry,
//! the layout and the active panel consistent with it. Every function here
//! runs on the UI thread (the opener dispatches), like the page panel code.

use super::{inset_area, main_insets, ActivePanel, PanelRegistry};
use dockpanda_api::{PanelAction, PanelDescriptor, PanelKind, PanelLayoutItem, PanelPlacement};
use dockpanda_core::{native::physical_rect, NativeRect, NativeTarget};
use std::{collections::HashMap, sync::Mutex, time::Duration};
use tauri::{Emitter, Manager};

/// How long a shortcut waits for an app it just started to show its window.
const LAUNCH_WAIT: Duration = Duration::from_secs(20);

struct NativePanel {
    window_id: String,
    shortcut: Option<uuid::Uuid>,
}

/// Managed state: the embedder plus the panel id → window mapping.
#[derive(Default)]
pub(super) struct NativeHost {
    embedder: dockpanda_native::Embedder,
    panels: Mutex<HashMap<String, NativePanel>>,
}

impl NativeHost {
    fn window_of(&self, panel_id: &str) -> Option<String> {
        self.panels
            .lock()
            .ok()?
            .get(panel_id)
            .map(|panel| panel.window_id.clone())
    }

    fn panel_for_shortcut(&self, shortcut: uuid::Uuid) -> Option<String> {
        self.panels
            .lock()
            .ok()?
            .iter()
            .find(|(_, panel)| panel.shortcut == Some(shortcut))
            .map(|(id, _)| id.clone())
    }
}

/// Puts every embedded window back on the desktop. Called when the launcher
/// is about to close, so an app is never trapped in a window that is gone.
pub(super) fn release_all(app: &tauri::AppHandle) {
    if let Some(host) = app.try_state::<NativeHost>() {
        host.embedder.release_all();
        if let Ok(mut panels) = host.panels.lock() {
            panels.clear();
        }
    }
}

pub(super) fn is_native(app: &tauri::AppHandle, panel_id: &str) -> bool {
    app.try_state::<NativeHost>()
        .is_some_and(|host| host.window_of(panel_id).is_some())
}

/// `None` when this OS can embed app windows, otherwise the reason.
pub(super) fn unavailable_reason() -> Option<&'static str> {
    dockpanda_native::availability().err()
}

#[cfg(windows)]
fn main_hwnd(app: &tauri::AppHandle) -> Result<isize, String> {
    app.get_window("main")
        .ok_or_else(|| "Main DockPanda window is unavailable".to_owned())?
        .hwnd()
        .map(|hwnd| hwnd.0 as isize)
        .map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn main_hwnd(_app: &tauri::AppHandle) -> Result<isize, String> {
    Err(unavailable_reason()
        .unwrap_or("Native app panels are unavailable")
        .to_owned())
}

/// A panel rectangle (logical pixels inside the page area) as client pixels in
/// the launcher window.
fn native_rect(app: &tauri::AppHandle, x: f64, y: f64, width: f64, height: f64) -> NativeRect {
    let (inset_left, inset_top, _) = main_insets(app);
    let scale = app
        .get_window("main")
        .and_then(|window| window.scale_factor().ok())
        .unwrap_or(1.0);
    physical_rect(x + inset_left, y + inset_top, width, height, scale)
}

fn item_rect(app: &tauri::AppHandle, item: &PanelLayoutItem) -> NativeRect {
    native_rect(app, item.x, item.y, item.width, item.height)
}

/// The page area of the main window, in logical pixels.
pub(super) fn page_area(app: &tauri::AppHandle) -> Result<(f64, f64), String> {
    let main = app
        .get_window("main")
        .ok_or_else(|| "Main DockPanda window is unavailable".to_owned())?;
    let scale = main.scale_factor().map_err(|e| e.to_string())?;
    let inner = main.inner_size().map_err(|e| e.to_string())?;
    let full_width = f64::from(inner.width) / scale;
    let (inset_left, inset_top, inset_bottom) = super::chrome_insets(full_width);
    Ok((
        (full_width - inset_left).max(1.0),
        (f64::from(inner.height) / scale - inset_top - inset_bottom).max(1.0),
    ))
}

/// Embeds `window_id` as a new panel, at `placement` or filling the page area.
pub(super) fn open(
    app: &tauri::AppHandle,
    window_id: &str,
    placement: Option<PanelPlacement>,
    shortcut: Option<uuid::Uuid>,
) -> Result<PanelDescriptor, String> {
    let host = app.state::<NativeHost>();
    let (area_width, area_height) = page_area(app)?;
    let geometry = placement.and_then(|p| p.geometry());
    let placed = geometry.is_some();
    let visible = placement.and_then(|p| p.visible).unwrap_or(true);
    let (x, y, width, height) = geometry.unwrap_or((0.0, 0.0, area_width, area_height));
    let window = host.embedder.embed(
        window_id,
        main_hwnd(app)?,
        native_rect(app, x, y, width, height),
    )?;
    let panel_id = format!("native-{}", uuid::Uuid::new_v4());
    let descriptor = PanelDescriptor {
        panel_id: panel_id.clone(),
        kind: PanelKind::Native,
        native_window: Some(window.id.clone()),
        url: String::new(),
        profile_id: uuid::Uuid::nil(),
        profile: String::new(),
        visible,
        title: window.title.clone(),
    };
    host.panels
        .lock()
        .map_err(|_| "Native panel list lock poisoned".to_owned())?
        .insert(
            panel_id.clone(),
            NativePanel {
                window_id: window.id.clone(),
                shortcut,
            },
        );
    if let Some(registry) = app.try_state::<PanelRegistry>() {
        if let Ok(mut state) = registry.state.lock() {
            let z = if placed {
                state
                    .layout
                    .values()
                    .map(|item| item.z)
                    .max()
                    .map_or(0, |top| top.saturating_add(1))
            } else {
                0
            };
            state.panels.insert(panel_id.clone(), descriptor.clone());
            state.layout.insert(
                panel_id.clone(),
                PanelLayoutItem {
                    id: panel_id.clone(),
                    x,
                    y,
                    width,
                    height,
                    z,
                    visible,
                },
            );
            if placed {
                state.placed.insert(panel_id.clone());
            }
        }
    }
    follow_window_resizes(app, &panel_id);
    if visible {
        activate(app, &panel_id)?;
    } else {
        host.embedder.hide(&window.id)?;
    }
    let _ = app.emit_to(
        "main",
        "panel-opened",
        serde_json::json!({
            "windowId": panel_id,
            "kind": "native",
            "url": "",
            "title": window.title,
        }),
    );
    Ok(descriptor)
}

/// Keeps the embedded window inside its panel when the launcher is resized.
fn follow_window_resizes(app: &tauri::AppHandle, panel_id: &str) {
    use tauri::WindowEvent;
    let Some(main) = app.get_window("main") else {
        return;
    };
    let app = app.clone();
    let panel_id = panel_id.to_owned();
    main.on_window_event(move |event| {
        if !matches!(event, WindowEvent::Resized(_)) {
            return;
        }
        let Some(host) = app.try_state::<NativeHost>() else {
            return;
        };
        let Some(window_id) = host.window_of(&panel_id) else {
            return;
        };
        let item = app.try_state::<PanelRegistry>().and_then(|registry| {
            registry.state.lock().ok().and_then(|state| {
                state
                    .placed
                    .contains(&panel_id)
                    .then(|| state.layout.get(&panel_id).cloned())
                    .flatten()
            })
        });
        let rect = match (item, page_area(&app)) {
            (Some(item), _) => item_rect(&app, &item),
            (None, Ok((width, height))) => {
                let (x, width) = inset_area(&app, &panel_id, width);
                native_rect(&app, x, 0.0, width, height)
            }
            (None, Err(_)) => return,
        };
        let _ = host.embedder.set_bounds(&window_id, rect);
    });
}

/// Shows a native panel and hides the other visible panels, unless the panel
/// belongs to a dashboard layout (then its siblings stay). Mirrors
/// `activate_webview` for page panels.
pub(super) fn activate(app: &tauri::AppHandle, panel_id: &str) -> Result<(), String> {
    let host = app.state::<NativeHost>();
    let window_id = host
        .window_of(panel_id)
        .ok_or_else(|| "panel_not_found".to_owned())?;
    let active = app.state::<ActivePanel>();
    let mut active = active
        .0
        .lock()
        .map_err(|_| "Active panel lock poisoned".to_owned())?;
    let mut rect = None;
    if let Some(registry) = app.try_state::<PanelRegistry>() {
        if let Ok(mut state) = registry.state.lock() {
            let hide_others = !state.placed.contains(panel_id);
            let visible = state
                .panels
                .iter()
                .filter(|(id, panel)| hide_others && id.as_str() != panel_id && panel.visible)
                .map(|(id, _)| id.clone())
                .collect::<Vec<_>>();
            for id in visible {
                let _ = hide_view(app, &id);
                if let Some(panel) = state.panels.get_mut(&id) {
                    panel.visible = false;
                }
                if let Some(item) = state.layout.get_mut(&id) {
                    item.visible = false;
                }
            }
            if let Some(panel) = state.panels.get_mut(panel_id) {
                panel.visible = true;
            }
            if let Some(item) = state.layout.get_mut(panel_id) {
                item.visible = true;
                rect = Some(item_rect(app, item));
            }
        }
    }
    let rect = match rect {
        Some(rect) => rect,
        None => {
            let (width, height) = page_area(app)?;
            let (x, width) = inset_area(app, panel_id, width);
            native_rect(app, x, 0.0, width, height)
        }
    };
    host.embedder.show(&window_id, rect)?;
    let _ = host.embedder.focus(&window_id);
    *active = Some(panel_id.to_owned());
    Ok(())
}

/// Moves a visible, unplaced native panel to the page area less the popover inset.
pub(super) fn refit(app: &tauri::AppHandle, panel_id: &str) -> Result<(), String> {
    let host = app.state::<NativeHost>();
    let window_id = host
        .window_of(panel_id)
        .ok_or_else(|| "panel_not_found".to_owned())?;
    let (width, height) = page_area(app)?;
    let (x, width) = inset_area(app, panel_id, width);
    host.embedder
        .set_bounds(&window_id, native_rect(app, x, 0.0, width, height))
}

/// Hides a panel's view, page or native, without forgetting it.
pub(super) fn hide_view(app: &tauri::AppHandle, panel_id: &str) -> Result<(), String> {
    if let Some(host) = app.try_state::<NativeHost>() {
        if let Some(window_id) = host.window_of(panel_id) {
            return host.embedder.hide(&window_id);
        }
    }
    match app.get_webview(panel_id) {
        Some(webview) => webview.hide().map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

/// Places a native panel for a layout item: bounds, then shown or hidden.
pub(super) fn place(app: &tauri::AppHandle, item: &PanelLayoutItem) -> Result<(), String> {
    let host = app.state::<NativeHost>();
    let window_id = host
        .window_of(&item.id)
        .ok_or_else(|| "Native panel is unavailable".to_owned())?;
    if item.visible {
        host.embedder.show(&window_id, item_rect(app, item))
    } else {
        host.embedder.set_bounds(&window_id, item_rect(app, item))?;
        host.embedder.hide(&window_id)
    }
}

pub(super) fn focus(app: &tauri::AppHandle, panel_id: &str) {
    if let Some(host) = app.try_state::<NativeHost>() {
        if let Some(window_id) = host.window_of(panel_id) {
            let _ = host.embedder.focus(&window_id);
        }
    }
}

/// Releases the window (it goes back to the desktop, alive) and forgets the
/// panel everywhere. Closing a native panel never closes the app.
fn close(app: &tauri::AppHandle, panel_id: &str) -> Result<(), String> {
    let host = app.state::<NativeHost>();
    let panel = host
        .panels
        .lock()
        .map_err(|_| "Native panel list lock poisoned".to_owned())?
        .remove(panel_id);
    if let Some(panel) = panel {
        host.embedder.release(&panel.window_id)?;
    }
    if let Ok(mut active) = app.state::<ActivePanel>().0.lock() {
        if active.as_deref() == Some(panel_id) {
            *active = None;
        }
    }
    Ok(())
}

/// Forgets panels whose app closed the window, and returns the live ones.
pub(super) fn reap(app: &tauri::AppHandle) {
    let Some(host) = app.try_state::<NativeHost>() else {
        return;
    };
    let dead: Vec<String> = match host.panels.lock() {
        Ok(panels) => panels
            .iter()
            .filter(|(_, panel)| !host.embedder.is_alive(&panel.window_id))
            .map(|(id, _)| id.clone())
            .collect(),
        Err(_) => return,
    };
    for id in dead {
        let _ = close(app, &id);
        if let Some(registry) = app.try_state::<PanelRegistry>() {
            if let Ok(mut state) = registry.state.lock() {
                state.panels.remove(&id);
                state.layout.remove(&id);
                state.placed.remove(&id);
            }
        }
    }
}

/// Applies a panel action to a native panel. Page-only actions are refused.
pub(super) fn apply_action(
    app: &tauri::AppHandle,
    panel_id: &str,
    action: PanelAction,
) -> Result<PanelDescriptor, String> {
    reap(app);
    let registry = app.state::<PanelRegistry>();
    let mut descriptor = registry
        .state
        .lock()
        .map_err(|_| "Panel registry lock poisoned".to_owned())?
        .panels
        .get(panel_id)
        .cloned()
        .ok_or_else(|| "panel_not_found".to_owned())?;
    let host = app.state::<NativeHost>();
    let window_id = host
        .window_of(panel_id)
        .ok_or_else(|| "panel_not_found".to_owned())?;
    let mut maximized = None;
    match action {
        PanelAction::Focus | PanelAction::Show => {
            activate(app, panel_id)?;
            descriptor.visible = true;
        }
        PanelAction::Hide => {
            host.embedder.hide(&window_id)?;
            descriptor.visible = false;
            if let Ok(mut active) = app.state::<ActivePanel>().0.lock() {
                if active.as_deref() == Some(panel_id) {
                    *active = None;
                }
            }
        }
        PanelAction::Maximize => {
            let (width, height) = page_area(app)?;
            if let Ok(mut state) = registry.state.lock() {
                if let Some(item) = state.layout.get_mut(panel_id) {
                    item.x = 0.0;
                    item.y = 0.0;
                    item.width = width;
                    item.height = height;
                }
            }
            activate(app, panel_id)?;
            maximized = Some((width, height));
            descriptor.visible = true;
        }
        PanelAction::Close => {
            close(app, panel_id)?;
            descriptor.visible = false;
        }
        PanelAction::Back
        | PanelAction::Forward
        | PanelAction::Reload
        | PanelAction::Stop
        | PanelAction::Navigate => return Err("panel_action_unsupported".into()),
    }
    if let Some(title) = host.embedder.title(&window_id) {
        descriptor.title = title;
    }
    let mut state = registry
        .state
        .lock()
        .map_err(|_| "Panel registry lock poisoned".to_owned())?;
    if action == PanelAction::Close {
        state.panels.remove(panel_id);
        state.layout.remove(panel_id);
        state.placed.remove(panel_id);
    } else {
        state.panels.insert(panel_id.to_owned(), descriptor.clone());
        if let Some(item) = state.layout.get_mut(panel_id) {
            item.visible = descriptor.visible;
            if let Some((width, height)) = maximized {
                item.width = width;
                item.height = height;
            }
        }
    }
    Ok(descriptor)
}

/// Opens a saved native shortcut: re-shows its panel, or finds the app's
/// window (starting the app and waiting when it is not running) and embeds it.
/// Waits, so it must not run on the UI thread: `dispatch` runs the UI parts.
pub(super) fn open_shortcut(
    opener: &super::AppWindowOpener,
    shortcut_id: uuid::Uuid,
    target: &NativeTarget,
) -> Result<PanelDescriptor, String> {
    let existing = opener.dispatch(move |app| {
        reap(&app);
        let host = app.state::<NativeHost>();
        let Some(panel_id) = host.panel_for_shortcut(shortcut_id) else {
            return Ok(None);
        };
        activate(&app, &panel_id)?;
        let registry = app.state::<PanelRegistry>();
        let state = registry
            .state
            .lock()
            .map_err(|_| "Panel registry lock poisoned".to_owned())?;
        Ok(state.panels.get(&panel_id).cloned())
    })?;
    if let Some(panel) = existing {
        return Ok(panel);
    }
    let window = match dockpanda_native::find_window(target) {
        Some(window) => window,
        None => {
            dockpanda_native::launch(&target.exe_path)?;
            dockpanda_native::wait_for_window(target, LAUNCH_WAIT)
                .ok_or_else(|| dockpanda_native::WINDOW_NOT_FOUND.to_owned())?
        }
    };
    opener.dispatch(move |app| open(&app, &window.id, None, Some(shortcut_id)))
}
