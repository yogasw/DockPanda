//! Desktop window control for the local API: reading and changing the main
//! window, the system tray icon, and "close to tray" / "start minimized".
//! Everything here runs against tauri window APIs only; the API crate maps the
//! results to HTTP.

use dockpanda_api::{ApiServer, WindowAction, WindowPosition, WindowSize, WindowState};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Window, WindowEvent};

const MAIN: &str = "main";
const TRAY_ID: &str = "main";
const TRAY_TOGGLE: &str = "tray-toggle";
const TRAY_QUIT: &str = "tray-quit";
/// Window events arrive in bursts while a window is dragged or resized; one
/// `window.state` event is sent once they settle.
const SETTLE: Duration = Duration::from_millis(120);

fn main_window(app: &AppHandle) -> Result<Window, String> {
    app.get_window(MAIN)
        .ok_or_else(|| "Main DockPanda window is unavailable".to_owned())
}

fn text(error: tauri::Error) -> String {
    error.to_string()
}

/// The main window as the API describes it. Sizes are logical pixels.
pub fn read_state(app: &AppHandle) -> Result<WindowState, String> {
    let window = main_window(app)?;
    let scale = window.scale_factor().map_err(text)?;
    let size = window.inner_size().map_err(text)?.to_logical::<f64>(scale);
    let position = window
        .outer_position()
        .map_err(text)?
        .to_logical::<f64>(scale);
    Ok(WindowState {
        fullscreen: window.is_fullscreen().map_err(text)?,
        maximized: window.is_maximized().map_err(text)?,
        minimized: window.is_minimized().map_err(text)?,
        visible: window.is_visible().map_err(text)?,
        focused: window.is_focused().map_err(text)?,
        always_on_top: window.is_always_on_top().map_err(text)?,
        size: WindowSize {
            width: size.width,
            height: size.height,
        },
        position: WindowPosition {
            x: position.x,
            y: position.y,
        },
    })
}

/// Shows the window again, whatever hid it (tray, minimize).
fn bring_back(window: &Window) -> Result<(), String> {
    window.show().map_err(text)?;
    if window.is_minimized().map_err(text)? {
        window.unminimize().map_err(text)?;
    }
    window.set_focus().map_err(text)
}

/// Runs on the UI thread. `restore` leaves hiding, minimizing and fullscreen
/// alone only in the sense that it shows the window; it does not undo a
/// maximize (use `unmaximize`).
pub fn perform(app: &AppHandle, action: WindowAction) -> Result<WindowState, String> {
    let window = main_window(app)?;
    match action {
        WindowAction::Minimize => window.minimize().map_err(text)?,
        WindowAction::Maximize => window.maximize().map_err(text)?,
        WindowAction::Unmaximize => window.unmaximize().map_err(text)?,
        WindowAction::Restore | WindowAction::Show => bring_back(&window)?,
        WindowAction::Hide => window.hide().map_err(text)?,
        WindowAction::Focus => window.set_focus().map_err(text)?,
        // Goes through CloseRequested, so "close to tray" applies.
        WindowAction::Close => window.close().map_err(text)?,
        WindowAction::Quit => {
            // Leave time to answer the request before the process ends.
            let handle = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(150));
                handle.exit(0);
            });
        }
    }
    read_state(app)
}

pub fn set_always_on_top(app: &AppHandle, enabled: bool) -> Result<WindowState, String> {
    main_window(app)?.set_always_on_top(enabled).map_err(text)?;
    read_state(app)
}

pub fn set_size(app: &AppHandle, size: WindowSize) -> Result<WindowState, String> {
    main_window(app)?
        .set_size(LogicalSize::new(size.width, size.height))
        .map_err(text)?;
    read_state(app)
}

pub fn set_position(app: &AppHandle, position: WindowPosition) -> Result<WindowState, String> {
    main_window(app)?
        .set_position(LogicalPosition::new(position.x, position.y))
        .map_err(text)?;
    read_state(app)
}

static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Sends `window.state` once the window stops changing.
pub fn notify_changed(app: &AppHandle) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SETTLE);
        if GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Ok(state) = read_state(&handle) {
                handle.state::<ApiServer>().emit_window_state(&state);
            }
        });
    });
}

fn settings(app: &AppHandle) -> dockpanda_core::Settings {
    let load = || -> Option<dockpanda_core::Settings> {
        let root = app.path().app_data_dir().ok()?;
        let state = dockpanda_core::Store::new(root.join("state.json"))
            .load()
            .ok()?;
        Some(state.settings)
    };
    load().unwrap_or_default()
}

/// The window events the host cares about (the builder's global handler).
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() != MAIN {
        return;
    }
    let app = window.app_handle();
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            // Hiding is only safe when the tray icon exists to bring the
            // window back.
            if settings(app).close_to_tray && app.tray_by_id(TRAY_ID).is_some() {
                api.prevent_close();
                let _ = window.hide();
                notify_changed(app);
            }
        }
        WindowEvent::Resized(_)
        | WindowEvent::Moved(_)
        | WindowEvent::Focused(_)
        | WindowEvent::ScaleFactorChanged { .. } => notify_changed(app),
        _ => {}
    }
}

fn toggle_main_window(app: &AppHandle) {
    let Ok(window) = main_window(app) else {
        return;
    };
    let showing = window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false);
    let _ = if showing {
        window.hide().map_err(text)
    } else {
        bring_back(&window)
    };
    notify_changed(app);
}

/// Builds the tray icon with Show / Hide and Quit. A desktop without a tray
/// (some Linux setups) makes this fail; the caller then keeps the window
/// visible and "close to tray" stays inactive.
pub fn setup_tray(app: &AppHandle) -> Result<(), String> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let toggle = MenuItem::with_id(
        app,
        TRAY_TOGGLE,
        "Show / Hide DockPanda",
        true,
        None::<&str>,
    )
    .map_err(text)?;
    let quit = MenuItem::with_id(app, TRAY_QUIT, "Quit", true, None::<&str>).map_err(text)?;
    let menu = Menu::with_items(app, &[&toggle, &quit]).map_err(text)?;
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| "The app has no icon for the tray".to_owned())?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("DockPanda")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            TRAY_TOGGLE => toggle_main_window(app),
            TRAY_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main_window(tray.app_handle());
            }
        })
        .build(app)
        .map(|_| ())
        .map_err(text)
}

/// Called once at startup: creates the tray, and hides the window when the
/// user wants to start in the tray (only if the tray exists to bring it back).
pub fn start(app: &AppHandle) {
    let tray_ready = match setup_tray(app) {
        Ok(()) => true,
        Err(error) => {
            eprintln!("DockPanda could not create a tray icon: {error}");
            false
        }
    };
    if tray_ready && settings(app).start_minimized {
        if let Ok(window) = main_window(app) {
            let _ = window.hide();
        }
    }
}
