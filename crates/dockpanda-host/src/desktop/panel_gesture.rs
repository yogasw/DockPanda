//! Gesture mode: while a dashboard pans or zooms its canvas, the panels it placed are hidden behind
//! lightweight placeholders. Moving and re-laying-out real pages every frame is what makes a canvas drag
//! stutter and lets panels trail behind the canvas, so for the length of the gesture each placed panel is
//! stood in for by a tiny static view (a themed box with the panel's title) that is placed by `setLayout`,
//! coalesced to one update per animation frame. `endGesture`, or two seconds without any update, puts the
//! real webviews back at the final rectangles. The page that arranges the panels (the one following the
//! launcher window) is never hidden, and a placeholder is its own small view, so the canvas keeps getting
//! the pointer everywhere outside the panels.
//!
//! The rules (what is active, which update is the newest, when it expires) are `dockpanda_api::GestureState`,
//! tested without a window. This file is the part that touches the views.

use super::{
    area_bounds, layout_bounds, main_page_area, native_panels, place_panel, ActivePanel,
    PanelRegistry,
};
use dockpanda_api::{GestureState, PanelGesture, PanelLayout, PanelLayoutItem};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::Manager;

/// One animation frame at 60 Hz.
const FRAME: Duration = Duration::from_millis(16);
/// A placeholder may have loaded after its title was sent: titles are sent again this often.
const REFRESH: Duration = Duration::from_millis(250);

const PLACEHOLDER_HTML: &str = r#"<!doctype html><meta charset="utf-8"><style>
html,body{margin:0;height:100%;overflow:hidden}
body{--bg:#eef0f4;--fg:#1f2937;--line:#c7ccd6;background:var(--bg);color:var(--fg);box-sizing:border-box;border:1px solid var(--line);font:13px/1.3 system-ui,-apple-system,'Segoe UI',sans-serif;user-select:none}
@media (prefers-color-scheme:dark){body{--bg:#1f2330;--fg:#e5e7eb;--line:#374151}}
#t{padding:8px 10px;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;border-bottom:1px solid var(--line)}
#s{position:absolute;inset:34px 0 0 0;background-size:cover;background-position:top left;background-repeat:no-repeat}
</style><div id="t"></div><div id="s"></div><script>
window.__dpPlaceholder=function(title,snapshot){
  document.getElementById("t").textContent=title;
  document.getElementById("s").style.backgroundImage=snapshot?"url("+JSON.stringify(snapshot)+")":"none";
};
</script>"#;

struct Standin {
    panel_id: String,
    view: String,
    title: String,
}

/// Managed state of gesture mode.
#[derive(Default)]
pub(super) struct GestureHost {
    state: Mutex<GestureState>,
    /// Which run of the frame loop is current; the loop of an older gesture exits.
    runs: AtomicU64,
    /// Placeholder views made so far (kept, hidden, for the next gesture).
    pool: Mutex<Vec<String>>,
    /// The placeholders standing in for panels right now.
    standins: Mutex<Vec<Standin>>,
}

pub(super) fn is_active(app: &tauri::AppHandle) -> bool {
    app.try_state::<GestureHost>()
        .is_some_and(|host| host.state.lock().is_ok_and(|state| state.is_active()))
}

fn data_url(html: &str) -> Result<tauri::Url, String> {
    let mut encoded = String::from("data:text/html;charset=utf-8,");
    for byte in html.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    tauri::Url::parse(&encoded).map_err(|e| e.to_string())
}

/// Placeholder number `index`, made the first time it is needed and kept (hidden) afterwards.
fn placeholder(
    app: &tauri::AppHandle,
    host: &GestureHost,
    index: usize,
) -> Result<tauri::Webview, String> {
    let label = {
        let mut pool = host
            .pool
            .lock()
            .map_err(|_| "Placeholder pool lock poisoned".to_owned())?;
        while pool.len() <= index {
            let next = format!("gesture-placeholder-{}", pool.len());
            pool.push(next);
        }
        pool[index].clone()
    };
    if let Some(webview) = app.get_webview(&label) {
        return Ok(webview);
    }
    let main = app
        .get_window("main")
        .ok_or_else(|| "Main DockPanda window is unavailable".to_owned())?;
    let builder = tauri::webview::WebviewBuilder::new(
        label.clone(),
        tauri::WebviewUrl::External(data_url(PLACEHOLDER_HTML)?),
    )
    // It only draws: it never navigates anywhere else.
    .on_navigation(|url| url.scheme() == "data");
    let start = tauri::Rect {
        position: tauri::PhysicalPosition::new(0i32, 0i32).into(),
        size: tauri::PhysicalSize::new(1u32, 1u32).into(),
    };
    main.add_child(builder, start.position, start.size)
        .map_err(|e| e.to_string())
}

fn title_script(title: &str) -> String {
    let json = serde_json::to_string(title)
        .unwrap_or_else(|_| "\"\"".into())
        .replace('<', "\\u003c")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    // A picture of the page goes here when the host can take one. The platform webviews cannot capture a
    // page cheaply, so the placeholder is the themed box with the title.
    format!("window.__dpPlaceholder&&window.__dpPlaceholder({json},null);")
}

/// The visible panels a dashboard placed, with the title each one shows: the panels a gesture stands in
/// for. The page that follows the window is not one of them.
fn placed_visible(app: &tauri::AppHandle, layout: &PanelLayout) -> Vec<(PanelLayoutItem, String)> {
    let Some(registry) = app.try_state::<PanelRegistry>() else {
        return Vec::new();
    };
    let Ok(state) = registry.state.lock() else {
        return Vec::new();
    };
    layout
        .items
        .iter()
        .filter(|item| item.visible && state.placed.contains(&item.id))
        .map(|item| {
            let title = state
                .panels
                .get(&item.id)
                .map_or_else(String::new, |panel| {
                    if panel.title.is_empty() {
                        panel.url.clone()
                    } else {
                        panel.title.clone()
                    }
                });
            (item.clone(), title)
        })
        .collect()
}

fn current_layout(app: &tauri::AppHandle) -> Option<PanelLayout> {
    let registry = app.try_state::<PanelRegistry>()?;
    let mut state = registry.state.lock().ok()?;
    let revision = state.settle();
    let mut items = state.layout.values().cloned().collect::<Vec<_>>();
    items.sort_by(|a, b| a.z.cmp(&b.z).then(a.id.cmp(&b.id)));
    Some(PanelLayout { revision, items })
}

/// Starts a gesture, or keeps the running one alive. Runs on the UI thread.
pub(super) fn begin(app: &tauri::AppHandle) -> Result<PanelGesture, String> {
    let host = app
        .try_state::<GestureHost>()
        .ok_or_else(|| "Gesture state is unavailable".to_owned())?;
    let started = host
        .state
        .lock()
        .map_err(|_| "Gesture state lock poisoned".to_owned())?
        .begin(Instant::now());
    if !started {
        return Ok(PanelGesture::new(true));
    }
    let layout = current_layout(app).unwrap_or(PanelLayout {
        revision: 0,
        items: Vec::new(),
    });
    let mut stand_ins = Vec::new();
    for (index, (item, title)) in placed_visible(app, &layout).into_iter().enumerate() {
        // A placeholder that cannot be made leaves its panel as it is; the rest still stand in.
        let Ok(view) = placeholder(app, &host, index) else {
            continue;
        };
        let _ = view.set_bounds(layout_bounds(app, &item));
        let _ = view.eval(title_script(&title));
        let _ = view.show();
        let _ = native_panels::hide_view(app, &item.id);
        stand_ins.push(Standin {
            panel_id: item.id,
            view: view.label().to_owned(),
            title,
        });
    }
    if let Ok(mut current) = host.standins.lock() {
        *current = stand_ins;
    }
    let run = host.runs.fetch_add(1, Ordering::SeqCst) + 1;
    spawn_loop(app.clone(), run);
    Ok(PanelGesture::new(true))
}

/// Ends the gesture and puts every panel at its final rectangle. `reason` is `end` or `timeout`.
pub(super) fn end(app: &tauri::AppHandle, reason: &str) -> Result<PanelGesture, String> {
    let host = app
        .try_state::<GestureHost>()
        .ok_or_else(|| "Gesture state is unavailable".to_owned())?;
    let was_active = {
        let mut state = host
            .state
            .lock()
            .map_err(|_| "Gesture state lock poisoned".to_owned())?;
        let active = state.is_active();
        state.end();
        active
    };
    // The frame loop of this gesture sees a newer run (or an inactive state) and exits.
    host.runs.fetch_add(1, Ordering::SeqCst);
    if !was_active {
        return Ok(PanelGesture::new(false));
    }
    let stand_ins = host
        .standins
        .lock()
        .map(|mut current| std::mem::take(&mut *current))
        .unwrap_or_default();
    if let Some(layout) = current_layout(app) {
        let mut ordered = layout.items.iter().collect::<Vec<_>>();
        ordered.sort_by_key(|item| item.z);
        for item in ordered {
            if let Err(error) = place_panel(app, item) {
                eprintln!("DockPanda could not restore a panel after a gesture: {error}");
            }
        }
    }
    // The placeholders go after the panels are back, so there is never a moment with neither on screen.
    for stand_in in &stand_ins {
        if let Some(view) = app.get_webview(&stand_in.view) {
            let _ = view.hide();
        }
    }
    // Focus returns to the page the user had in front.
    let front = app
        .state::<ActivePanel>()
        .0
        .lock()
        .ok()
        .and_then(|active| active.clone());
    if let Some(webview) = front.and_then(|front| app.get_webview(&front)) {
        let _ = webview.set_focus();
    }
    if reason == "timeout" {
        if let Some(api) = app.try_state::<dockpanda_api::ApiServer>() {
            api.emit_gesture(false, "timeout");
        }
    }
    Ok(PanelGesture::new(false))
}

/// A layout written while a gesture runs: committed to the registry at once (the revision moves like any
/// other layout write, so the contract is the same), drawn by the placeholders in the next frame.
pub(super) fn commit_layout(
    app: &tauri::AppHandle,
    layout: PanelLayout,
    previous_revision: u64,
) -> Result<PanelLayout, String> {
    let host = app
        .try_state::<GestureHost>()
        .ok_or_else(|| "Gesture state is unavailable".to_owned())?;
    let registry = app.state::<PanelRegistry>();
    let active_state = app.state::<ActivePanel>();
    let active = active_state
        .0
        .lock()
        .map_err(|_| "layout_apply_failed:active_panel_lock_poisoned".to_owned())?;
    let mut state = registry
        .state
        .lock()
        .map_err(|_| "layout_apply_failed:panel_registry_lock_poisoned".to_owned())?;
    if state.revision != previous_revision {
        return Err("layout_revision_conflict".into());
    }
    state.commit_layout(&layout, active.as_deref());
    drop(state);
    drop(active);
    if let Ok(mut gesture) = host.state.lock() {
        gesture.update(layout.clone(), Instant::now());
    }
    Ok(layout)
}

/// Places every placeholder at its panel's rectangle in `layout`.
fn draw(app: &tauri::AppHandle, host: &GestureHost, layout: &PanelLayout) {
    let by_id = layout
        .items
        .iter()
        .map(|item| (item.id.as_str(), item))
        .collect::<HashMap<_, _>>();
    let Ok(area) = main_page_area(app) else {
        return;
    };
    let Ok(stand_ins) = host.standins.lock() else {
        return;
    };
    for stand_in in stand_ins.iter() {
        let (Some(view), Some(item)) = (
            app.get_webview(&stand_in.view),
            by_id.get(stand_in.panel_id.as_str()),
        ) else {
            continue;
        };
        let _ = view.set_bounds(area_bounds(&area, item.x, item.y, item.width, item.height));
        if item.visible {
            let _ = view.show();
        } else {
            let _ = view.hide();
        }
    }
}

/// The frame loop: once per frame draw the newest layout, send the titles again now and then, and end a
/// gesture nobody has updated for [`dockpanda_api::GESTURE_TIMEOUT`].
fn spawn_loop(app: tauri::AppHandle, run: u64) {
    std::thread::spawn(move || {
        let mut last_titles = Instant::now();
        loop {
            std::thread::sleep(FRAME);
            let Some(host) = app.try_state::<GestureHost>() else {
                return;
            };
            if host.runs.load(Ordering::SeqCst) != run {
                return;
            }
            let (expired, pending) = match host.state.lock() {
                Ok(mut state) => {
                    if !state.is_active() {
                        return;
                    }
                    (state.expired(Instant::now()), state.take_pending())
                }
                Err(_) => return,
            };
            if expired {
                let ui = app.clone();
                let _ = app.run_on_main_thread(move || {
                    let _ = end(&ui, "timeout");
                });
                return;
            }
            if let Some(layout) = pending {
                draw(&app, &host, &layout);
            }
            if last_titles.elapsed() >= REFRESH {
                last_titles = Instant::now();
                if let Ok(stand_ins) = host.standins.lock() {
                    for stand_in in stand_ins.iter() {
                        if let Some(view) = app.get_webview(&stand_in.view) {
                            let _ = view.eval(title_script(&stand_in.title));
                        }
                    }
                }
            }
        }
    });
}
