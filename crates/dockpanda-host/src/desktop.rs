use dockpanda_api::{PanelRegistryState, WindowOpener};
use tauri::Manager;

#[path = "extensions.rs"]
mod extensions;
#[path = "native_panels.rs"]
mod native_panels;
#[path = "offline_host.rs"]
mod offline_host;
#[path = "window_control.rs"]
mod window_control;

mod panel_chrome;
mod panel_gesture;

pub fn run() {
    if std::env::args().any(|arg| arg == "--version" || arg == "-V") {
        println!("DockPanda {}", env!("DOCKPANDA_VERSION"));
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .on_window_event(window_control::on_window_event)
        // The offline copy of an app: served from the profile's cache while its server is unreachable.
        .register_uri_scheme_protocol(offline_host::SNAPSHOT_SCHEME, |ctx, request| {
            offline_host::serve(ctx.app_handle(), ctx.webview_label(), &request)
        })
        .setup(|app| {
            let root = app.path().app_data_dir()?;
            std::fs::create_dir_all(&root)?;
            let store = dockpanda_core::Store::new(root.join("state.json"));
            let startup = store.load()?;
            // The Windows build starts without its frame (tauri.windows.conf.json) and the shell draws the
            // title bar. "Use system title bar" puts the native one back; the window exists by now, so a
            // change of the setting takes effect the next time DockPanda starts.
            #[cfg(windows)]
            {
                if startup.settings.system_title_bar {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.set_decorations(true);
                    }
                }
            }
            #[cfg(not(windows))]
            let _ = &startup;
            app.manage(ActivePanel::default());
            app.manage(PanelInset::default());
            app.manage(PanelRegistry::default());
            app.manage(BridgeNonces::default());
            app.manage(offline_host::OfflineHost::default());
            app.manage(native_panels::NativeHost::default());
            app.manage(panel_chrome::ChromeHost::default());
            app.manage(panel_gesture::GestureHost::default());
            let api = dockpanda_api::ApiServer::new();
            app.manage(api.clone());
            use tauri::Emitter;
            // A theme set through the API reaches the shell as an event.
            let theme_handle = app.handle().clone();
            api.set_theme_notifier(move |theme| {
                let _ = theme_handle.emit_to("main", "theme-changed", theme);
            });
            // A manifest changed through the API reaches the shell as an event.
            let manifest_handle = app.handle().clone();
            api.set_manifest_notifier(move |id| {
                let _ = manifest_handle.emit_to("main", "manifest-changed", id.to_string());
            });
            // A sensitive permission asks the shell for its Allow / Deny card.
            let ask_handle = app.handle().clone();
            api.set_ask_notifier(move |prompt| {
                let _ = ask_handle.emit_to("main", "permission-requested", &prompt);
            });
            let opener = std::sync::Arc::new(AppWindowOpener::new(app.handle().clone()));
            // The shell's open_shortcut command shares this opener so a saved
            // shortcut re-activates its panel instead of opening a duplicate.
            app.manage(opener.clone());
            // No server: pages reach the API through the in-process bridge only.
            api.attach(store, opener);
            app.manage(crate::updater::UpdateState::default());
            crate::updater::spawn_startup_check(app.handle());
            crate::listen_for_links(app.handle());
            // Creates the tray icon and honors "start minimized".
            window_control::start(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_web_window,
            navigate_back,
            navigate_forward,
            reload_active,
            active_panel_zoom,
            reset_active_zoom,
            shell_fullscreen,
            shell_window,
            shell_exit,
            open_devtools,
            hide_active_panel,
            show_active_panel,
            inset_active_panel,
            list_profiles,
            create_profile,
            list_shortcuts,
            create_shortcut,
            update_shortcut,
            add_app_profile,
            remove_app_profile,
            create_desktop_shortcut,
            app_info,
            inspect_app,
            check_update,
            pending_update,
            install_update,
            delete_shortcut,
            open_shortcut,
            get_settings,
            get_theme,
            set_theme_mode,
            reset_theme,
            get_manifest,
            set_manifest,
            create_from_manifest,
            validate_manifest,
            list_templates,
            get_manifest_schema,
            set_chrome_layout,
            set_settings,
            pending_ask,
            resolve_ask,
            probe_server,
            offline_ready,
            reconnect_snapshot,
            clear_offline_cache,
            site_policy,
            set_site_policy,
            list_native_apps,
            list_native_windows,
            create_native_shortcut
        ])
        .build(tauri::generate_context!())
        .expect("DockPanda failed to start")
        .run(|app, event| match event {
            // Embedded app windows go back to the desktop before the launcher
            // window is destroyed, which would destroy them with it.
            tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::CloseRequested { .. },
                ..
            } if label == "main" => native_panels::release_all(app),
            tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit => {
                native_panels::release_all(app)
            }
            _ => {}
        });
}

#[tauri::command]
async fn open_web_window(
    app: tauri::AppHandle,
    window: tauri::Webview,
    url: String,
    profile: Option<String>,
) -> Result<String, String> {
    ensure_trusted_shell(&window)?;
    let opener = AppWindowOpener::new(app.clone());
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let state = dockpanda_core::Store::new(root.join("state.json"))
        .load()
        .map_err(|e| e.to_string())?;
    let profile = state
        .resolve_profile(profile.as_deref())
        .map_err(|e| e.to_string())?
        .clone();
    opener.open(&url, profile.id, &profile.name)
}

fn open_profile_window(
    app: &tauri::AppHandle,
    url: &str,
    profile_name: Option<&str>,
    existing_label: Option<String>,
    placement: Option<dockpanda_api::PanelPlacement>,
    dashboard: bool,
) -> Result<String, String> {
    open_profile_window_with(
        app,
        url,
        profile_name,
        existing_label,
        placement,
        dashboard,
        None,
    )
}

/// Like [`open_profile_window`]; `chrome` gives the panel a header Panda draws inside its own webview.
fn open_profile_window_with(
    app: &tauri::AppHandle,
    url: &str,
    profile_name: Option<&str>,
    existing_label: Option<String>,
    placement: Option<dockpanda_api::PanelPlacement>,
    _dashboard: bool,
    chrome: Option<dockpanda_api::PanelChrome>,
) -> Result<String, String> {
    use dockpanda_core::{validate_web_url, Store, DEFAULT_PROFILE_NAME};
    use tauri::{Emitter, WebviewBuilder, WindowEvent};
    let parsed = validate_web_url(url).map_err(|e| e.to_string())?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let store = Store::new(root.join("state.json"));
    let state = store.load().map_err(|e| e.to_string())?;
    let profile = state
        .resolve_profile(profile_name.or(Some(DEFAULT_PROFILE_NAME)))
        .map_err(|e| e.to_string())?;
    let base_data_dir = root.join("webview-data");
    std::fs::create_dir_all(&base_data_dir).map_err(|e| e.to_string())?;
    #[cfg(target_os = "linux")]
    let data_dir = base_data_dir.join(profile.id.to_string());
    #[cfg(not(target_os = "linux"))]
    let data_dir = base_data_dir;
    std::fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
    let label = existing_label.unwrap_or_else(|| format!("panel-{}", uuid::Uuid::new_v4()));
    // Page zoom follows the app's manifest (`window.pinchZoom`, on by default).
    let pinch_zoom = state.pinch_zoom_for(parsed.as_str(), profile.id);
    // An app that keeps an offline copy opens it when its server did not answer.
    let offline_enabled = state.offline_cache_for(parsed.as_str(), profile.id);
    let copy = offline_host::plan_open(app, &parsed, profile.id, offline_enabled);
    let initial_url = copy
        .as_ref()
        .map_or_else(|| parsed.clone(), |c| c.url.clone());
    let main = app
        .get_window("main")
        .ok_or_else(|| "Main DockPanda window is unavailable".to_owned())?;
    let area = page_area_for(&main)?;
    let (window_width, window_height) = (area.width, area.height);
    // A placed panel belongs to a dashboard that arranges panels itself: it
    // opens where it was asked to and never hides its siblings.
    let geometry = placement.and_then(|placement| placement.geometry());
    let placed = geometry.is_some();
    let visible = placement
        .and_then(|placement| placement.visible)
        .unwrap_or(true);
    let (x, y, width, height) = geometry.unwrap_or((0.0, 0.0, window_width, window_height));
    let app_handle = app.clone();
    let navigation_handle = app.clone();
    let navigation_label = label.clone();
    let page_load_handle = app.clone();
    let page_load_label = label.clone();
    let title_handle = app.clone();
    let title_label = label.clone();
    let new_window_handle = app.clone();
    let new_window_label = label.clone();
    let builder = WebviewBuilder::new(label.clone(), tauri::WebviewUrl::External(initial_url))
        .data_directory(data_dir)
        // On: the page zooms like in a browser (touchpad pinch, ctrl+wheel,
        // ctrl+plus/minus, ctrl+0). Off: the page gets those gestures itself.
        .zoom_hotkeys_enabled(pinch_zoom)
        .profile_identifier(*profile.id.as_bytes())
        .on_navigation(move |url| {
            // An offline copy lives at a private address; the shell sees the real one.
            let allowed = offline_host::is_snapshot_url(url)
                || (matches!(url.scheme(), "http" | "https") && url.host_str().is_some());
            if allowed {
                let shown = offline_host::shown_url(&navigation_handle, &navigation_label, url);
                let _ = navigation_handle.emit_to("main", "panel-navigated", shown.as_str());
            }
            allowed
        })
        .on_page_load(move |_webview, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Started {
                let shown =
                    offline_host::shown_url(&page_load_handle, &page_load_label, payload.url());
                record_navigation(&page_load_handle, &page_load_label, &shown);
            }
        })
        .on_document_title_changed(move |_webview, title| {
            record_title(&title_handle, &title_label, &title);
        })
        .on_new_window(move |url, _features| {
            route_new_window(&new_window_handle, &new_window_label, url)
        });
    // Every panel reports `new Notification(...)` to `/v1/events`; the page
    // still gets its own Notification (see `route_new_window`).
    let builder = builder.initialization_script(dockpanda_api::NOTIFICATION_SHIM);
    // Every page gets `window.dockpanda` (top frame only). Calls arrive through
    // `route_new_window` with this webview's secret; see `handle_bridge_call`.
    let nonce = uuid::Uuid::new_v4().simple().to_string();
    if let Some(nonces) = app.try_state::<BridgeNonces>() {
        if let Ok(mut map) = nonces.0.lock() {
            map.insert(label.clone(), nonce.clone());
        }
    }
    let builder = builder.initialization_script(dockpanda_api::bridge_script(
        &nonce,
        env!("DOCKPANDA_VERSION"),
    ));
    // The header, when the opener asked for one: drawn inside this webview, so it moves with the page.
    let builder = match &chrome {
        Some(chrome) => {
            let builder =
                builder.initialization_script(dockpanda_api::chrome_script(&nonce, chrome));
            match dockpanda_api::chrome_custom_script(chrome) {
                Some(custom) => builder.initialization_script(custom),
                None => builder,
            }
        }
        None => builder,
    };
    // A live page of an app that keeps a copy reports the files it loaded, so the host can cache them.
    let builder = if offline_enabled && copy.is_none() {
        offline_host::note_live(app, &label, parsed.as_str(), profile.id);
        builder.initialization_script(dockpanda_api::offline::OFFLINE_REPORT_SCRIPT)
    } else {
        builder
    };
    let builder = extensions::configure(builder, &root, profile.id)?;
    let first = area_bounds(&area, x, y, width, height);
    // A copy is registered first so the webview's very first request finds it.
    if let Some(copy) = &copy {
        offline_host::begin_snapshot(app, &label, profile.id, &copy.origin, &parsed);
    }
    let webview = match main.add_child(builder, first.position, first.size) {
        Ok(webview) => webview,
        Err(error) => {
            offline_host::cancel_snapshot(app, &label);
            return Err(error.to_string());
        }
    };
    if copy.is_some() {
        offline_host::watch_snapshot(app, &label);
    }
    #[cfg(windows)]
    apply_page_settings(&webview, pinch_zoom);
    let webview = std::sync::Arc::new(std::sync::Mutex::new(webview));
    let resize_handle = webview.clone();
    let resize_app = app.clone();
    let resize_label = label.clone();
    let parent = main.clone();
    main.on_window_event(move |event| {
        if let WindowEvent::Resized(size) = event {
            // A minimized window reports no size: there is nothing to fit, and a zero rectangle must
            // never be recorded as where a panel belongs.
            if size.width == 0 || size.height == 0 {
                return;
            }
            let area = chrome_layout().page_area(
                size.width,
                size.height,
                parent.scale_factor().unwrap_or(1.0),
            );
            let item = resize_app
                .try_state::<PanelRegistry>()
                .and_then(|registry| {
                    registry.state.lock().ok().and_then(|s| {
                        s.placed
                            .contains(&resize_label)
                            .then(|| s.layout.get(&resize_label).cloned())
                            .flatten()
                    })
                });
            let (x, y, width, height) = match item {
                Some(item) => (item.x, item.y, item.width, item.height),
                None => {
                    // Keep the recorded rectangles current, so a layout read back by a dashboard
                    // still describes the panels as they are, and one it read before is refused.
                    record_following_panels(&resize_app, &area);
                    let (x, width) = inset_area(&resize_app, &resize_label, area.width);
                    (x, 0.0, width, area.height)
                }
            };
            if let Ok(webview) = resize_handle.lock() {
                let _ = webview.set_bounds(area_bounds(&area, x, y, width, height));
            }
        }
    });
    if let Some(registry) = app.try_state::<PanelRegistry>() {
        if let Ok(mut state) = registry.state.lock() {
            // A new placed panel opens above the ones already placed.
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
            state.panels.insert(
                label.clone(),
                dockpanda_api::PanelDescriptor {
                    panel_id: label.clone(),
                    kind: dockpanda_api::PanelKind::Web,
                    native_window: None,
                    url: parsed.to_string(),
                    profile_id: profile.id,
                    profile: profile.name.clone(),
                    visible,
                    title: String::new(),
                },
            );
            state.layout.insert(
                label.clone(),
                dockpanda_api::PanelLayoutItem {
                    id: label.clone(),
                    x,
                    y,
                    width,
                    height,
                    z,
                    visible,
                    zoom: None,
                },
            );
            if placed {
                state.placed.insert(label.clone());
            }
        }
    }
    if let Some(chrome) = chrome {
        panel_chrome::register(app, &label, chrome);
    }
    if visible {
        activate_webview(app, &label)?;
    } else {
        let hidden = app
            .get_webview(&label)
            .ok_or_else(|| "Page panel is unavailable".to_owned())?;
        hidden.hide().map_err(|e| e.to_string())?;
    }
    let _ = app_handle.emit_to(
        "main",
        "panel-opened",
        serde_json::json!({ "windowId": label.clone(), "url": parsed.as_str(), "profile": profile.name }),
    );
    Ok(label)
}

/// WebView2 settings of a page panel. With `pinch_zoom` on, WebView2 zooms the
/// page itself (touchpad pinch, ctrl+wheel and the zoom hotkeys, as in Edge);
/// with it off, the page receives pinch and ctrl+wheel as events (maps, canvas
/// editors) and the browser never zooms. DevTools stay enabled either way.
#[cfg(windows)]
fn apply_page_settings(webview: &tauri::Webview, pinch_zoom: bool) {
    let result = webview.with_webview(move |platform| {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings5;
        use windows_core::Interface;
        // SAFETY: runs on the webview's UI thread with the live controller tauri gives us.
        unsafe {
            let Ok(core) = platform.controller().CoreWebView2() else {
                return;
            };
            let Ok(settings) = core.Settings() else {
                return;
            };
            let _ = settings.SetIsZoomControlEnabled(pinch_zoom);
            // F12 / Ctrl+Shift+I / right-click Inspect work in a panel, so a page
            // that misbehaves here (realtime, console errors) can be debugged.
            let _ = settings.SetAreDevToolsEnabled(true);
            if let Ok(settings5) = settings.cast::<ICoreWebView2Settings5>() {
                let _ = settings5.SetIsPinchZoomEnabled(pinch_zoom);
            }
        }
    });
    if let Err(error) = result {
        eprintln!("DockPanda could not apply the page zoom setting to a panel: {error}");
    }
}

/// Freezes or thaws a hidden page. WebView2 can suspend a hidden page (timers, media and most CPU
/// stop; the page keeps its state). The other webviews cannot, so the page is only told to pause
/// its media and, on thaw, left as it is.
#[cfg(windows)]
fn freeze_page(webview: &tauri::Webview, freeze: bool) {
    let result = webview.with_webview(move |platform| {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
        use windows_core::Interface;
        // SAFETY: runs on the webview's UI thread with the live controller tauri gives us.
        unsafe {
            let Ok(core) = platform.controller().CoreWebView2() else {
                return;
            };
            let Ok(core3) = core.cast::<ICoreWebView2_3>() else {
                return;
            };
            if freeze {
                let handler =
                    webview2_com::TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
                let _ = core3.TrySuspend(&handler);
            } else {
                let _ = core3.Resume();
            }
        }
    });
    if let Err(error) = result {
        eprintln!("DockPanda could not freeze or thaw a panel: {error}");
    }
}

#[cfg(not(windows))]
fn freeze_page(webview: &tauri::Webview, freeze: bool) {
    if freeze {
        // Stops the sound of a page that is hidden: media elements pause. A site may start them
        // again on its own; the panel stays hidden either way.
        let _ = webview.eval(
            "document.querySelectorAll('video,audio').forEach(function(m){try{m.pause()}catch(e){}})",
        );
    }
}

/// Page zoom is handled by the webview on the other platforms (tauri's zoom
/// hotkeys); there is nothing to apply after the panel is created.
#[cfg(not(windows))]
fn apply_page_settings(_webview: &tauri::Webview, _pinch_zoom: bool) {}

/// The page zoom factor of a panel (1.0 is 100 %), or `None` when the host
/// cannot read it (only WebView2 exposes it).
#[cfg(windows)]
fn page_zoom_factor(webview: &tauri::Webview) -> Result<Option<f64>, String> {
    let (sender, receiver) = std::sync::mpsc::channel();
    webview
        .with_webview(move |platform| {
            let mut zoom = 1.0_f64;
            // SAFETY: runs on the webview's UI thread with the live controller tauri gives us.
            let read = unsafe { platform.controller().ZoomFactor(&mut zoom) };
            let _ = sender.send(read.ok().map(|()| zoom));
        })
        .map_err(|e| e.to_string())?;
    Ok(receiver
        .recv_timeout(std::time::Duration::from_millis(500))
        .ok()
        .flatten())
}

#[cfg(not(windows))]
fn page_zoom_factor(_webview: &tauri::Webview) -> Result<Option<f64>, String> {
    Ok(None)
}

/// The active page panel's zoom factor, for the menu's "Reset zoom" row: it
/// shows when this is a number other than 1. `None` when the host cannot tell.
/// Async so the webview thread can answer while the command waits.
#[tauri::command]
async fn active_panel_zoom(
    app: tauri::AppHandle,
    window: tauri::Webview,
) -> Result<Option<f64>, String> {
    page_zoom_factor(&active_webview(&app, &window)?)
}

/// Puts the active page panel back to 100 % (the menu's "Reset zoom", Ctrl+0).
#[tauri::command]
async fn reset_active_zoom(app: tauri::AppHandle, window: tauri::Webview) -> Result<(), String> {
    active_webview(&app, &window)?
        .set_zoom(1.0)
        .map_err(|e| e.to_string())
}

// The shell reports the sizes of its own chrome (the rail, the header, the narrow bottom bar) and the
// pixel ratio it renders at; panels are placed from those, never from constants, so a panel always
// starts exactly where the chrome ends (see `dockpanda_core::chrome`). Until the first report the
// defaults equal --rail-w, --toolbar-h and --bar-h in shells/default/style.css.
static CHROME: std::sync::Mutex<dockpanda_core::chrome::ChromeLayout> =
    std::sync::Mutex::new(dockpanda_core::chrome::ChromeLayout::DEFAULT);

fn chrome_layout() -> dockpanda_core::chrome::ChromeLayout {
    CHROME.lock().map(|layout| *layout).unwrap_or_default()
}

/// The page area of `window` under the chrome as it is now.
fn page_area_for(window: &tauri::Window) -> Result<dockpanda_core::chrome::PageArea, String> {
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let inner = window.inner_size().map_err(|e| e.to_string())?;
    Ok(chrome_layout().page_area(inner.width, inner.height, scale))
}

/// The page area of the main window.
fn main_page_area(app: &tauri::AppHandle) -> Result<dockpanda_core::chrome::PageArea, String> {
    page_area_for(
        &app.get_window("main")
            .ok_or_else(|| "Main DockPanda window is unavailable".to_owned())?,
    )
}

/// Like `main_page_area`, for callers that only need the offsets: a wide window when it is gone.
fn main_area(app: &tauri::AppHandle) -> dockpanda_core::chrome::PageArea {
    main_page_area(app).unwrap_or_else(|_| chrome_layout().page_area(4096, 4096, 1.0))
}

/// A rectangle inside the page area (logical pixels) as window bounds in physical pixels.
fn area_bounds(
    area: &dockpanda_core::chrome::PageArea,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> tauri::Rect {
    let rect = area.client_rect(x, y, width, height);
    tauri::Rect {
        position: tauri::PhysicalPosition::new(rect.x, rect.y).into(),
        size: tauri::PhysicalSize::new(rect.width.max(1) as u32, rect.height.max(1) as u32).into(),
    }
}

/// The shell tells the host how big its chrome really is and at what pixel ratio it draws it
/// (after an auto-hide, a reveal, a resize or a zoom). Panels move to fit it.
#[tauri::command]
fn set_chrome_layout(
    app: tauri::AppHandle,
    window: tauri::Webview,
    rail: f64,
    toolbar: f64,
    bar: f64,
    scale: Option<f64>,
) -> Result<(), String> {
    ensure_trusted_shell(&window)?;
    let layout = dockpanda_core::chrome::ChromeLayout::from_report(rail, toolbar, bar, scale);
    if let Ok(mut current) = CHROME.lock() {
        *current = layout;
    }
    reposition_panels(&app);
    Ok(())
}

/// Where the window fits a panel that follows it, in logical pixels of the page area: the whole
/// area, less the room the shell keeps beside the active page for one of its popovers.
fn following_rect(
    app: &tauri::AppHandle,
    area: &dockpanda_core::chrome::PageArea,
    label: &str,
) -> dockpanda_api::Rect {
    let (x, width) = inset_area(app, label, area.width);
    (x, 0.0, width, area.height)
}

/// Records, for every panel that follows the window, the rectangle the window gives it now. The
/// recorded layout then always describes the panels as they are: a dashboard reading it gets the
/// real size of its own page, and one that read it before the window changed is refused (stale
/// revision) instead of writing the old size back and freezing the page there.
fn record_following_panels(app: &tauri::AppHandle, area: &dockpanda_core::chrome::PageArea) {
    let Some(registry) = app.try_state::<PanelRegistry>() else {
        return;
    };
    let Ok(mut state) = registry.state.lock() else {
        return;
    };
    state.record_following(|label| following_rect(app, area, label));
}

/// Puts every page panel where the current chrome insets say it belongs.
fn reposition_panels(app: &tauri::AppHandle) {
    let Ok(area) = main_page_area(app) else {
        return;
    };
    // The chrome changed what the window gives a following panel (the rail or the header hid in
    // fullscreen, say): the recorded layout follows.
    record_following_panels(app, &area);
    if let Some(registry) = app.try_state::<PanelRegistry>() {
        if let Ok(state) = registry.state.lock() {
            for (label, webview) in app.webviews() {
                if !state.panels.contains_key(&label) {
                    continue;
                }
                let item = state
                    .placed
                    .contains(&label)
                    .then(|| state.layout.get(&label).cloned())
                    .flatten();
                let (x, y, width, height) = match item {
                    Some(item) => (item.x, item.y, item.width, item.height),
                    None => {
                        let (x, width) = inset_area(app, &label, area.width);
                        (x, 0.0, width, area.height)
                    }
                };
                let _ = webview.set_bounds(area_bounds(&area, x, y, width, height));
            }
        }
    }
    // The active native panel is not a webview: it follows the chrome too.
    let active = app
        .state::<ActivePanel>()
        .0
        .lock()
        .ok()
        .and_then(|active| active.clone());
    if let Some(label) = active.filter(|label| native_panels::is_native(app, label)) {
        let movable = app.try_state::<PanelRegistry>().is_some_and(|registry| {
            registry.state.lock().is_ok_and(|state| {
                !state.placed.contains(&label)
                    && state.panels.get(&label).is_some_and(|panel| panel.visible)
            })
        });
        if movable {
            let _ = native_panels::refit(app, &label);
        }
    }
}

#[derive(Default)]
struct ActivePanel(std::sync::Mutex<Option<String>>);

/// Room the shell leaves free beside the active panel while one of its popovers is open: the
/// popover is drawn by the shell page, which native panels sit above. Logical pixels.
#[derive(Default)]
struct PanelInset(std::sync::Mutex<Option<PanelInsetState>>);

struct PanelInsetState {
    label: String,
    left: f64,
    right: f64,
}

/// `(x, width)` of the unplaced panel `label` in the page area: the full width, less the popover
/// inset when `label` is the active panel the inset was set for.
fn inset_area(app: &tauri::AppHandle, label: &str, width: f64) -> (f64, f64) {
    let (left, right) = app
        .try_state::<PanelInset>()
        .and_then(|inset| {
            let inset = inset.0.lock().ok()?;
            let inset = inset.as_ref().filter(|inset| inset.label == label)?;
            Some((inset.left, inset.right))
        })
        .unwrap_or((0.0, 0.0));
    dockpanda_core::native::inset_span(0.0, width, left, right)
}

#[derive(Default)]
struct PanelRegistry {
    state: std::sync::Mutex<PanelRegistryState>,
}

/// Records a committed navigation and tells `/v1/events` subscribers.
fn record_navigation(app: &tauri::AppHandle, label: &str, url: &tauri::Url) {
    if !matches!(url.scheme(), "http" | "https") {
        return;
    }
    let Some(registry) = app.try_state::<PanelRegistry>() else {
        return;
    };
    let profile_id = {
        let Ok(mut state) = registry.state.lock() else {
            return;
        };
        let Some(panel) = state.panels.get_mut(label) else {
            return;
        };
        panel.url = url.to_string();
        panel.profile_id
    };
    if let Some(api) = app.try_state::<dockpanda_api::ApiServer>() {
        api.emit_panel_navigated(label, profile_id, url.as_str());
    }
}

/// Records a changed document title and tells `/v1/events` subscribers.
fn record_title(app: &tauri::AppHandle, label: &str, title: &str) {
    let Some(registry) = app.try_state::<PanelRegistry>() else {
        return;
    };
    let profile_id = {
        let Ok(mut state) = registry.state.lock() else {
            return;
        };
        let Some(panel) = state.panels.get_mut(label) else {
            return;
        };
        if panel.title == title {
            return;
        }
        panel.title = title.to_owned();
        panel.profile_id
    };
    if let Some(api) = app.try_state::<dockpanda_api::ApiServer>() {
        api.emit_panel_title(label, profile_id, title);
    }
}

/// Forwards a page notification to `/v1/events` subscribers.
fn record_notification(app: &tauri::AppHandle, label: &str, title: &str, body: &str) {
    let Some(registry) = app.try_state::<PanelRegistry>() else {
        return;
    };
    let profile_id = {
        let Ok(state) = registry.state.lock() else {
            return;
        };
        let Some(panel) = state.panels.get(label) else {
            return;
        };
        panel.profile_id
    };
    if let Some(api) = app.try_state::<dockpanda_api::ApiServer>() {
        api.emit_panel_notification(label, profile_id, title, body);
    }
}

/// The secret each panel's `window.dockpanda` script sends with its calls, so a
/// frame embedded in the page cannot speak for it.
#[derive(Default)]
struct BridgeNonces(std::sync::Mutex<std::collections::HashMap<String, String>>);

/// Answers a page's `dockpanda-bridge:` call. The nonce shows the call came from
/// the top frame's own script. The origin is read from the webview itself, never
/// from the page, and the answer is evaluated back into that webview.
fn handle_bridge_call(app: &tauri::AppHandle, label: &str, call: dockpanda_api::BridgeCall) {
    let known = app
        .try_state::<BridgeNonces>()
        .and_then(|nonces| nonces.0.lock().ok().and_then(|map| map.get(label).cloned()));
    if known.as_deref() != Some(call.nonce.as_str()) {
        return;
    }
    // An offline copy is not the app: it gets no operations until the live page is back.
    if offline_host::is_snapshot_panel(app, label) {
        if let Some(webview) = app.get_webview(label) {
            let refused = Err(dockpanda_api::BridgeError {
                status: 503,
                code: "offline_copy".into(),
                message: "This is an offline copy of the app. DockPanda operations are available once the live page is back.".into(),
                details: None,
            });
            let _ = webview.eval(dockpanda_api::reply_script(call.id, &refused));
        }
        return;
    }
    let (Some(webview), Some(api)) = (
        app.get_webview(label),
        app.try_state::<dockpanda_api::ApiServer>(),
    ) else {
        return;
    };
    let api = api.inner().clone();
    let dockpanda_api::BridgeCall { id, op, args, .. } = call;
    // The handler runs on the main thread; reading the URL and waiting for the
    // user's answer happen on a worker.
    tauri::async_runtime::spawn(async move {
        let result = match webview.url() {
            Ok(url) => {
                api.bridge_call(&url.origin().ascii_serialization(), &op, args)
                    .await
            }
            Err(error) => Err(dockpanda_api::BridgeError {
                status: 503,
                code: "unavailable".into(),
                message: error.to_string(),
                details: None,
            }),
        };
        let _ = webview.eval(dockpanda_api::reply_script(id, &result));
    });
}

/// `window.open` and `target=_blank` never leave DockPanda. With a client on
/// `/v1/events` the request becomes a `panel.newWindow` event and the client
/// decides; otherwise the page opens as a new panel in the same profile.
fn route_new_window(
    app: &tauri::AppHandle,
    label: &str,
    url: tauri::Url,
) -> tauri::webview::NewWindowResponse<tauri::Wry> {
    use tauri::webview::NewWindowResponse;
    // The notification shim reports through `window.open` with a private
    // scheme. It is consumed here and never opens a window.
    if let Some((title, body)) = dockpanda_api::parse_notification_report(url.as_str()) {
        record_notification(app, label, &title, &body);
        return NewWindowResponse::Deny;
    }
    // The list of files a page loaded, for the offline copy.
    if let Some(urls) = dockpanda_api::offline::parse_offline_report(url.as_str()) {
        offline_host::handle_report(app, label, urls);
        return NewWindowResponse::Deny;
    }
    // A page's SDK call, consumed here like the notification report.
    if let Some(call) = dockpanda_api::parse_bridge_call(url.as_str()) {
        handle_bridge_call(app, label, call);
        return NewWindowResponse::Deny;
    }
    // A panel header's click or drag (see `panel_chrome`).
    if let Some(call) = dockpanda_api::parse_chrome_call(url.as_str()) {
        panel_chrome::handle_call(app, label, call);
        return NewWindowResponse::Deny;
    }
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return NewWindowResponse::Deny;
    }
    let panel = {
        let Some(registry) = app.try_state::<PanelRegistry>() else {
            return NewWindowResponse::Deny;
        };
        let Ok(state) = registry.state.lock() else {
            return NewWindowResponse::Deny;
        };
        let panel = state.panels.get(label).cloned();
        drop(state);
        panel
    };
    let Some(panel) = panel else {
        return NewWindowResponse::Deny;
    };
    match app.try_state::<dockpanda_api::ApiServer>() {
        Some(api) if api.has_event_subscribers() => {
            api.emit_panel_new_window(label, panel.profile_id, url.as_str());
        }
        _ => {
            // Opening a panel waits for the main thread, which is running
            // this handler, so it happens on a worker thread.
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let opener = AppWindowOpener::new(app);
                if let Err(error) = opener.run_on_ui(url.to_string(), panel.profile, None, false) {
                    eprintln!("DockPanda could not open a new window: {error}");
                }
            });
        }
    }
    NewWindowResponse::Deny
}

fn active_webview(
    app: &tauri::AppHandle,
    window: &tauri::Webview,
) -> Result<tauri::Webview, String> {
    ensure_trusted_shell(window)?;
    let label = app
        .state::<ActivePanel>()
        .0
        .lock()
        .map_err(|_| "Active panel lock poisoned".to_owned())?
        .clone()
        .ok_or_else(|| "Open a page first".to_owned())?;
    app.get_webview(&label)
        .ok_or_else(|| "Active page was closed".to_owned())
}

fn activate_webview(app: &tauri::AppHandle, label: &str) -> Result<(), String> {
    if native_panels::is_native(app, label) {
        return native_panels::activate(app, label);
    }
    let active = app.state::<ActivePanel>();
    let mut active = active
        .0
        .lock()
        .map_err(|_| "Active panel lock poisoned".to_owned())?;
    if let Some(registry) = app.try_state::<PanelRegistry>() {
        if let Ok(mut state) = registry.state.lock() {
            let hide_others = !state.placed.contains(label);
            let visible = state
                .panels
                .iter()
                .filter(|(id, panel)| hide_others && id.as_str() != label && panel.visible)
                .map(|(id, _)| id.clone())
                .collect::<Vec<_>>();
            for id in visible {
                let _ = native_panels::hide_view(app, &id);
                if let Some(panel) = state.panels.get_mut(&id) {
                    panel.visible = false;
                }
                if let Some(item) = state.layout.get_mut(&id) {
                    item.visible = false;
                }
                if state.placed.contains(&id) && !state.suspended.contains(&id) {
                    state.suspended.push(id);
                }
            }
        }
    } else if let Some(previous) = active.as_deref().filter(|previous| *previous != label) {
        if let Some(webview) = app.get_webview(previous) {
            let _ = webview.hide();
        }
    }
    let webview = app
        .get_webview(label)
        .ok_or_else(|| "Page panel is unavailable".to_owned())?;
    webview.show().map_err(|e| e.to_string())?;
    webview.set_focus().map_err(|e| e.to_string())?;
    if let Some(registry) = app.try_state::<PanelRegistry>() {
        if let Ok(mut state) = registry.state.lock() {
            if let Some(panel) = state.panels.get_mut(label) {
                panel.visible = true;
            }
            if let Some(item) = state.layout.get_mut(label) {
                item.visible = true;
            }
        }
    }
    *active = Some(label.to_owned());
    drop(active);
    resume_placed(app, label);
    Ok(())
}

/// Shows the placed panels that stepped aside, when their dashboard (or an unknown one) is back in front.
fn resume_placed(app: &tauri::AppHandle, front: &str) {
    let Some(registry) = app.try_state::<PanelRegistry>() else {
        return;
    };
    let items = {
        let Ok(mut state) = registry.state.lock() else {
            return;
        };
        if state.placed.contains(front)
            || state
                .layout_owner
                .as_deref()
                .is_some_and(|owner| owner != front)
        {
            return;
        }
        let ids = std::mem::take(&mut state.suspended);
        let mut items = Vec::new();
        for id in ids {
            if let Some(item) = state.layout.get_mut(&id) {
                item.visible = true;
                items.push(item.clone());
            }
            if let Some(panel) = state.panels.get_mut(&id) {
                panel.visible = true;
            }
        }
        items
    };
    for item in items {
        let _ = place_panel(app, &item);
    }
}

#[tauri::command]
fn navigate_back(app: tauri::AppHandle, window: tauri::Webview) -> Result<(), String> {
    active_webview(&app, &window)?
        .eval("history.back()")
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn navigate_forward(app: tauri::AppHandle, window: tauri::Webview) -> Result<(), String> {
    active_webview(&app, &window)?
        .eval("history.forward()")
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn reload_active(app: tauri::AppHandle, window: tauri::Webview) -> Result<(), String> {
    active_webview(&app, &window)?
        .eval("location.reload()")
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn hide_active_panel(app: tauri::AppHandle, window: tauri::Webview) -> Result<(), String> {
    ensure_trusted_shell(&window)?;
    let label = app
        .state::<ActivePanel>()
        .0
        .lock()
        .map_err(|_| "Active panel lock poisoned".to_owned())?
        .clone();
    if let Some(label) = &label {
        native_panels::hide_view(&app, label)?;
    }
    if let Some(registry) = app.try_state::<PanelRegistry>() {
        if let Ok(mut state) = registry.state.lock() {
            if let Some(label) = &label {
                if let Some(panel) = state.panels.get_mut(label) {
                    panel.visible = false;
                }
                if let Some(item) = state.layout.get_mut(label) {
                    item.visible = false;
                }
            }
            // Home takes the dashboard's windows with it, also when no page is in front any more (the
            // dashboard was closed): they come back with the dashboard.
            for id in state.shown_placed() {
                let _ = native_panels::hide_view(&app, &id);
                if let Some(panel) = state.panels.get_mut(&id) {
                    panel.visible = false;
                }
                if let Some(item) = state.layout.get_mut(&id) {
                    item.visible = false;
                }
                if !state.suspended.contains(&id) {
                    state.suspended.push(id);
                }
            }
        }
    }
    Ok(())
}

#[tauri::command]
fn show_active_panel(app: tauri::AppHandle, window: tauri::Webview) -> Result<(), String> {
    ensure_trusted_shell(&window)?;
    let label = app
        .state::<ActivePanel>()
        .0
        .lock()
        .map_err(|_| "Active panel lock poisoned".to_owned())?
        .clone();
    if let Some(label) = label {
        activate_webview(&app, &label)?;
    }
    Ok(())
}

/// Leaves `left` / `right` logical pixels of the page area free beside the active panel, so a
/// shell popover can be drawn next to the page instead of over it. Zeros restore the full area.
/// A panel a dashboard placed keeps its own rectangle.
#[tauri::command]
fn inset_active_panel(
    app: tauri::AppHandle,
    window: tauri::Webview,
    left: Option<f64>,
    right: Option<f64>,
) -> Result<(), String> {
    ensure_trusted_shell(&window)?;
    let label = app
        .state::<ActivePanel>()
        .0
        .lock()
        .map_err(|_| "Active panel lock poisoned".to_owned())?
        .clone();
    let clean = |value: Option<f64>| value.filter(|v| v.is_finite() && *v > 0.0).unwrap_or(0.0);
    let (left, right) = (clean(left), clean(right));
    let mut refit = None;
    if let Ok(mut inset) = app.state::<PanelInset>().0.lock() {
        *inset = match label {
            Some(label) if left > 0.0 || right > 0.0 => {
                refit = Some(label.clone());
                Some(PanelInsetState { label, left, right })
            }
            Some(label) => {
                refit = Some(label);
                None
            }
            None => None,
        };
    }
    // The inset changes what the window gives the active page: the recorded layout follows.
    if let Ok(area) = main_page_area(&app) {
        record_following_panels(&app, &area);
    }
    let Some(label) = refit else {
        return Ok(());
    };
    let Some(registry) = app.try_state::<PanelRegistry>() else {
        return Ok(());
    };
    let (placed, visible) = registry
        .state
        .lock()
        .map(|state| {
            (
                state.placed.contains(&label),
                state.panels.get(&label).is_some_and(|panel| panel.visible),
            )
        })
        .unwrap_or((true, false));
    // A hidden panel takes the inset when it is shown again.
    if placed || !visible {
        return Ok(());
    }
    if native_panels::is_native(&app, &label) {
        return native_panels::refit(&app, &label);
    }
    let webview = app
        .get_webview(&label)
        .ok_or_else(|| "Active page was closed".to_owned())?;
    let area = native_panels::page_area(&app)?;
    let (x, width) = inset_area(&app, &label, area.width);
    webview
        .set_bounds(area_bounds(&area, x, 0.0, width, area.height))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_profiles(
    app: tauri::AppHandle,
    window: tauri::Webview,
) -> Result<Vec<dockpanda_core::Profile>, String> {
    ensure_trusted_shell(&window)?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let state = dockpanda_core::Store::new(root.join("state.json"))
        .load()
        .map_err(|e| e.to_string())?;
    Ok(state.profiles.into_values().collect())
}

#[tauri::command]
fn create_profile(
    app: tauri::AppHandle,
    window: tauri::Webview,
    name: String,
) -> Result<dockpanda_core::Profile, String> {
    ensure_trusted_shell(&window)?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let store = dockpanda_core::Store::new(root.join("state.json"));
    let mut state = store.load().map_err(|e| e.to_string())?;
    let profile = state
        .create_profile(&name)
        .map_err(|e| e.to_string())?
        .clone();
    store.save(&state).map_err(|e| e.to_string())?;
    Ok(profile)
}

#[tauri::command]
fn list_shortcuts(
    app: tauri::AppHandle,
    window: tauri::Webview,
) -> Result<Vec<dockpanda_core::Shortcut>, String> {
    ensure_trusted_shell(&window)?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let state = dockpanda_core::Store::new(root.join("state.json"))
        .load()
        .map_err(|e| e.to_string())?;
    Ok(state.shortcuts.into_values().collect())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn create_shortcut(
    app: tauri::AppHandle,
    window: tauri::Webview,
    name: String,
    url: String,
    profile: Option<String>,
    fullscreen: Option<bool>,
    icon: Option<String>,
    theme_color: Option<String>,
    standalone: Option<bool>,
    show_address_bar: Option<bool>,
    isolated: Option<bool>,
) -> Result<dockpanda_core::Shortcut, String> {
    ensure_trusted_shell(&window)?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let store = dockpanda_core::Store::new(root.join("state.json"));
    let mut state = store.load().map_err(|e| e.to_string())?;
    let shortcut = state
        .create_app_shortcut(dockpanda_core::NewShortcut {
            name,
            url,
            profile,
            fullscreen: fullscreen.unwrap_or(false),
            icon,
            theme_color,
            standalone: standalone.unwrap_or(false),
            show_address_bar: show_address_bar.unwrap_or(false),
            isolated: isolated.unwrap_or(false),
        })
        .map_err(|e| e.to_string())?
        .clone();
    store.save(&state).map_err(|e| e.to_string())?;
    Ok(shortcut)
}

/// Moves an app to another profile and/or shows or hides its address bar (the
/// shell's profile popover and menu). Open the shortcut again to apply a new
/// profile to its panel.
#[tauri::command]
fn update_shortcut(
    app: tauri::AppHandle,
    window: tauri::Webview,
    id: String,
    profile: Option<String>,
    show_address_bar: Option<bool>,
) -> Result<dockpanda_core::Shortcut, String> {
    ensure_trusted_shell(&window)?;
    crate::update_shortcut_view(&app, &id, profile.as_deref(), show_address_bar)
}

/// Gives an app another profile: a new one by `name`, or an existing one by `existing`.
#[tauri::command]
fn add_app_profile(
    app: tauri::AppHandle,
    window: tauri::Webview,
    id: String,
    name: Option<String>,
    existing: Option<String>,
) -> Result<dockpanda_core::Shortcut, String> {
    ensure_trusted_shell(&window)?;
    crate::change_app_profiles(&app, &id, |state, id| {
        state
            .add_shortcut_profile(id, name.as_deref(), existing.as_deref())
            .cloned()
    })
}

/// Takes a profile off an app (its data stays). An app keeps at least one.
#[tauri::command]
fn remove_app_profile(
    app: tauri::AppHandle,
    window: tauri::Webview,
    id: String,
    profile_id: String,
) -> Result<dockpanda_core::Shortcut, String> {
    ensure_trusted_shell(&window)?;
    let profile_id = uuid::Uuid::parse_str(&profile_id).map_err(|e| e.to_string())?;
    crate::change_app_profiles(&app, &id, |state, id| {
        state.remove_shortcut_profile(id, profile_id).cloned()
    })
}

/// Version, platform and links (the shell's About panel).
#[tauri::command]
fn app_info(window: tauri::Webview) -> Result<crate::AppInfo, String> {
    ensure_trusted_shell(&window)?;
    Ok(crate::app_info())
}

/// Writes an OS shortcut that launches DockPanda straight into a saved app
/// through `dockpanda://open?shortcut=<id>`. Returns a sentence for the shell
/// to show.
#[tauri::command]
fn create_desktop_shortcut(
    app: tauri::AppHandle,
    window: tauri::Webview,
    id: String,
) -> Result<String, String> {
    ensure_trusted_shell(&window)?;
    let id = uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    make_desktop_shortcut(&app, id).map(|written| written.message)
}

/// What [`make_desktop_shortcut`] wrote: a sentence for the user and the file
/// that launches the app (on Linux the desktop copy when there is one).
struct WrittenShortcut {
    message: String,
    path: std::path::PathBuf,
}

/// Shared by the shell command and `POST /v1/shortcuts/{id}/desktop-shortcut`.
fn make_desktop_shortcut(
    app: &tauri::AppHandle,
    id: uuid::Uuid,
) -> Result<WrittenShortcut, String> {
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let state = dockpanda_core::Store::new(root.join("state.json"))
        .load()
        .map_err(|e| e.to_string())?;
    let shortcut = state
        .shortcuts
        .get(&id)
        .ok_or_else(|| dockpanda_core::DomainError::ShortcutNotFound.to_string())?;
    let stem = dockpanda_core::os_shortcut::file_stem(&shortcut.name);
    let link = dockpanda_core::os_shortcut::shortcut_link(id);
    write_os_shortcut(app, shortcut, &stem, &link)
}

/// The program an OS shortcut should start: the AppImage itself when running
/// from one (its mount point disappears on exit), else this executable.
fn launcher_path() -> Result<std::path::PathBuf, String> {
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        return Ok(appimage.into());
    }
    std::env::current_exe().map_err(|e| e.to_string())
}

#[cfg(target_os = "windows")]
fn write_os_shortcut(
    app: &tauri::AppHandle,
    _shortcut: &dockpanda_core::Shortcut,
    stem: &str,
    link: &str,
) -> Result<WrittenShortcut, String> {
    let desktop = app.path().desktop_dir().map_err(|e| e.to_string())?;
    let exe = launcher_path()?;
    let text = dockpanda_core::os_shortcut::windows_url_file(link, &exe.to_string_lossy());
    let path = desktop.join(format!("{stem}.url"));
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(WrittenShortcut {
        message: format!("Shortcut “{stem}” added to your desktop."),
        path,
    })
}

#[cfg(target_os = "macos")]
fn write_os_shortcut(
    app: &tauri::AppHandle,
    _shortcut: &dockpanda_core::Shortcut,
    stem: &str,
    link: &str,
) -> Result<WrittenShortcut, String> {
    let desktop = app.path().desktop_dir().map_err(|e| e.to_string())?;
    let text = dockpanda_core::os_shortcut::macos_webloc(link);
    let path = desktop.join(format!("{stem}.webloc"));
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(WrittenShortcut {
        message: format!("Shortcut “{stem}” added to your desktop."),
        path,
    })
}

#[cfg(target_os = "linux")]
fn write_os_shortcut(
    app: &tauri::AppHandle,
    shortcut: &dockpanda_core::Shortcut,
    stem: &str,
    link: &str,
) -> Result<WrittenShortcut, String> {
    use std::os::unix::fs::PermissionsExt;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    // The app's own icon when it is a png or svg data URL, else DockPanda's.
    let icon = shortcut
        .icon
        .as_deref()
        .and_then(dockpanda_core::os_shortcut::icon_file_bytes)
        .and_then(|(extension, bytes)| {
            let dir = root.join("icons");
            std::fs::create_dir_all(&dir).ok()?;
            let path = dir.join(format!("{}.{extension}", shortcut.id));
            std::fs::write(&path, bytes).ok()?;
            Some(path.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "dockpanda".to_owned());
    let exe = launcher_path()?;
    let entry = dockpanda_core::os_shortcut::linux_desktop_entry(
        &shortcut.name,
        &exe.to_string_lossy(),
        link,
        &icon,
    );
    let write = |path: std::path::PathBuf| -> Result<(), String> {
        std::fs::write(&path, &entry).map_err(|e| e.to_string())?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())
    };
    let applications = app
        .path()
        .data_dir()
        .map_err(|e| e.to_string())?
        .join("applications");
    std::fs::create_dir_all(&applications).map_err(|e| e.to_string())?;
    let menu_entry = applications.join(format!("dockpanda-{}.desktop", shortcut.id));
    write(menu_entry.clone())?;
    let desktop_entry = match app.path().desktop_dir() {
        Ok(desktop) if desktop.is_dir() => {
            let path = desktop.join(format!("{stem}.desktop"));
            write(path.clone())?;
            Some(path)
        }
        _ => None,
    };
    Ok(WrittenShortcut {
        message: format!(
            "Shortcut “{stem}” added to your applications menu{}.",
            if desktop_entry.is_some() {
                " and desktop"
            } else {
                ""
            }
        ),
        path: desktop_entry.unwrap_or(menu_entry),
    })
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn write_os_shortcut(
    _app: &tauri::AppHandle,
    _shortcut: &dockpanda_core::Shortcut,
    _stem: &str,
    _link: &str,
) -> Result<WrittenShortcut, String> {
    Err("Desktop shortcuts are not supported on this system".into())
}

/// Reads a site's manifest, title and icon (the shell's Add server dialog).
#[tauri::command]
async fn inspect_app(
    window: tauri::Webview,
    url: String,
) -> Result<dockpanda_api::AppInspection, String> {
    ensure_trusted_shell(&window)?;
    crate::inspect_site(url).await
}

/// The newest release compared with the running version (the shell's Update dialog).
#[tauri::command]
async fn check_update(
    app: tauri::AppHandle,
    window: tauri::Webview,
) -> Result<dockpanda_core::update::UpdateInfo, String> {
    ensure_trusted_shell(&window)?;
    crate::updater::check(app).await
}

/// The update the startup check found, if any.
#[tauri::command]
fn pending_update(
    app: tauri::AppHandle,
    window: tauri::Webview,
) -> Result<Option<dockpanda_core::update::UpdateInfo>, String> {
    ensure_trusted_shell(&window)?;
    Ok(crate::updater::pending(&app))
}

/// Downloads the update, verifies its SHA-256 and hands it to the OS. With
/// `reinstall` it fetches the running version again instead (repair). Only
/// the user's click in the shell reaches this.
#[tauri::command]
async fn install_update(
    app: tauri::AppHandle,
    window: tauri::Webview,
    reinstall: Option<bool>,
) -> Result<crate::updater::InstallOutcome, String> {
    ensure_trusted_shell(&window)?;
    crate::updater::install(app, reinstall.unwrap_or(false)).await
}

#[tauri::command]
fn delete_shortcut(
    app: tauri::AppHandle,
    window: tauri::Webview,
    id: String,
) -> Result<(), String> {
    ensure_trusted_shell(&window)?;
    let id = uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let store = dockpanda_core::Store::new(root.join("state.json"));
    let mut state = store.load().map_err(|e| e.to_string())?;
    state.remove_shortcut(id).map_err(|e| e.to_string())?;
    store.save(&state).map_err(|e| e.to_string())
}

/// Opens a saved shortcut (or re-activates its panel) and returns the panel
/// label. The shell applies the shortcut's fullscreen preference itself.
#[tauri::command]
async fn open_shortcut(
    app: tauri::AppHandle,
    window: tauri::Webview,
    opener: tauri::State<'_, std::sync::Arc<AppWindowOpener>>,
    id: String,
    profile: Option<String>,
) -> Result<String, String> {
    ensure_trusted_shell(&window)?;
    let id = uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let state = dockpanda_core::Store::new(root.join("state.json"))
        .load()
        .map_err(|e| e.to_string())?;
    let shortcut = state
        .shortcuts
        .get(&id)
        .ok_or_else(|| dockpanda_core::DomainError::ShortcutNotFound.to_string())?;
    // The app's default profile, or one the user picked from the app's own list.
    let profile = state
        .profile_for_open(id, profile.as_deref())
        .map_err(|e| e.to_string())?;
    if shortcut.kind == dockpanda_core::ShortcutKind::Native {
        let target = shortcut
            .native
            .clone()
            .ok_or_else(|| "Native shortcut has no target".to_owned())?;
        // Waits for the app's window, so it runs off the async runtime.
        let opener = opener.inner().clone();
        return tauri::async_runtime::spawn_blocking(move || {
            opener
                .open_native_shortcut(id, &target)
                .map(|panel| panel.panel_id)
        })
        .await
        .map_err(|e| e.to_string())?;
    }
    opener.open_shortcut(
        id,
        &shortcut.url,
        profile.id,
        &profile.name,
        shortcut.dashboard,
    )
}

/// The permission card waiting for the user, if any (the shell asks on load).
#[tauri::command]
fn pending_ask(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
) -> Result<Option<dockpanda_api::OriginPrompt>, String> {
    ensure_trusted_shell(&window)?;
    Ok(api.pending_ask())
}

/// Allow or Deny from the permission card.
#[tauri::command]
fn resolve_ask(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
    request_id: String,
    allow: bool,
) -> Result<dockpanda_api::OriginPrompt, String> {
    ensure_trusted_shell(&window)?;
    api.resolve_ask(&request_id, allow)
}

/// Does the app's server answer? Updates the connection state pages can read, and
/// returns it with the plain hint the shell shows ("Check your VPN connection or the
/// server."). The probe blocks, so it runs on the blocking pool.
#[tauri::command]
async fn probe_server(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
    url: String,
) -> Result<serde_json::Value, String> {
    ensure_trusted_shell(&window)?;
    let state = tauri::async_runtime::spawn_blocking(move || dockpanda_api::probe::probe(&url))
        .await
        .map_err(|e| e.to_string())?;
    api.set_connectivity(state);
    Ok(serde_json::json!({ "state": state, "hint": state.hint() }))
}

/// Would this app open from its offline copy? True when the app keeps a copy
/// (`window.offlineCache`) and the profile has its start page cached. The shell asks
/// before it shows "Connecting…", so an app with a copy opens instead.
#[tauri::command]
fn offline_ready(
    app: tauri::AppHandle,
    window: tauri::Webview,
    url: String,
    id: Option<String>,
    profile: Option<String>,
) -> Result<bool, String> {
    ensure_trusted_shell(&window)?;
    let Ok(parsed) = dockpanda_core::validate_web_url(&url) else {
        return Ok(false);
    };
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let state = dockpanda_core::Store::new(root.join("state.json"))
        .load()
        .map_err(|e| e.to_string())?;
    let profile = match id.as_deref().map(uuid::Uuid::parse_str) {
        Some(Ok(id)) => state.profile_for_open(id, profile.as_deref()),
        _ => state.resolve_profile(profile.as_deref()),
    }
    .map_err(|e| e.to_string())?;
    Ok(state.offline_cache_for(parsed.as_str(), profile.id)
        && offline_host::has_copy(&app, &parsed, profile.id))
}

/// Tries the server of the app behind an offline copy now. True when it answered
/// and the live page is loading. The probe blocks, so it runs on the blocking pool.
#[tauri::command]
async fn reconnect_snapshot(
    app: tauri::AppHandle,
    window: tauri::Webview,
    panel: String,
) -> Result<bool, String> {
    ensure_trusted_shell(&window)?;
    tauri::async_runtime::spawn_blocking(move || offline_host::reconnect_now(&app, &panel))
        .await
        .map_err(|e| e.to_string())
}

/// "Clear offline cache": forgets what a profile cached for its apps. Returns the
/// bytes freed.
#[tauri::command]
fn clear_offline_cache(
    app: tauri::AppHandle,
    window: tauri::Webview,
    profile: Option<String>,
) -> Result<u64, String> {
    ensure_trusted_shell(&window)?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let state = dockpanda_core::Store::new(root.join("state.json"))
        .load()
        .map_err(|e| e.to_string())?;
    let profile = state
        .resolve_profile(profile.as_deref())
        .map_err(|e| e.to_string())?;
    offline_host::clear(&app, profile.id)
}

/// The remembered decision for the current page's origin (`allow`, `block`, or none
/// when the page was never asked), for the "This site" toggle in the menu.
#[tauri::command]
fn site_policy(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
    origin: String,
) -> Result<Option<&'static str>, String> {
    ensure_trusted_shell(&window)?;
    Ok(api.origin_policy(&origin)?.map(|policy| match policy {
        dockpanda_core::Policy::Allow => "allow",
        dockpanda_core::Policy::Block => "block",
    }))
}

/// Flips the decision for an origin between Allowed and Blocked.
#[tauri::command]
fn set_site_policy(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
    origin: String,
    block: bool,
) -> Result<(), String> {
    ensure_trusted_shell(&window)?;
    let policy = if block {
        dockpanda_core::Policy::Block
    } else {
        dockpanda_core::Policy::Allow
    };
    api.set_origin_policy(&origin, policy)
}

/// The shell theme: system mode with nothing set until a connected app (or the
/// Theme menu) changes it.
#[tauri::command]
fn get_theme(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
) -> Result<dockpanda_api::Theme, String> {
    ensure_trusted_shell(&window)?;
    api.theme()
}

/// The Theme menu changes the color mode only; tokens and css stay.
#[tauri::command]
fn set_theme_mode(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
    mode: dockpanda_api::ThemeMode,
) -> Result<dockpanda_api::Theme, String> {
    ensure_trusted_shell(&window)?;
    api.set_theme_mode(mode)
}

/// "Reset web app theme": back to the built-in look.
#[tauri::command]
fn reset_theme(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
) -> Result<dockpanda_api::Theme, String> {
    ensure_trusted_shell(&window)?;
    api.reset_theme()
}

/// The app manifest of a shortcut (`dockpanda.manifest/v1`).
#[tauri::command]
fn get_manifest(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
    id: String,
) -> Result<serde_json::Value, String> {
    ensure_trusted_shell(&window)?;
    api.manifest(uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?)
}

/// Replaces a shortcut's manifest; the error lists every problem with its JSON pointer.
#[tauri::command]
fn set_manifest(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
    id: String,
    manifest: serde_json::Value,
) -> Result<serde_json::Value, String> {
    ensure_trusted_shell(&window)?;
    api.set_manifest(
        uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?,
        &manifest,
    )
}

/// Creates a shortcut from a manifest and returns its id.
#[tauri::command]
fn create_from_manifest(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
    manifest: serde_json::Value,
) -> Result<String, String> {
    ensure_trusted_shell(&window)?;
    api.create_from_manifest(&manifest).map(|id| id.to_string())
}

/// Dry run for the manifest editor's live validation.
#[tauri::command]
fn validate_manifest(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
    manifest: serde_json::Value,
) -> Result<serde_json::Value, String> {
    ensure_trusted_shell(&window)?;
    Ok(api.validate_manifest(&manifest))
}

/// The manifest JSON Schema the shell renders its form and autocomplete from.
#[tauri::command]
fn get_manifest_schema(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
) -> Result<serde_json::Value, String> {
    ensure_trusted_shell(&window)?;
    Ok(api.manifest_schema())
}

/// The built-in templates of the manifest editor.
#[tauri::command]
fn list_templates(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
) -> Result<serde_json::Value, String> {
    ensure_trusted_shell(&window)?;
    Ok(api.manifest_templates())
}

struct AppWindowOpener {
    app: tauri::AppHandle,
    /// The live window of an app in one profile, by (app, profile): the same app in
    /// another profile is a separate window, and opening one never replaces the other.
    shortcuts: std::sync::Arc<
        std::sync::Mutex<std::collections::HashMap<(uuid::Uuid, uuid::Uuid), (String, String)>>,
    >,
}

impl AppWindowOpener {
    fn new(app: tauri::AppHandle) -> Self {
        Self {
            app,
            shortcuts: Default::default(),
        }
    }

    fn dispatch<R: Send + 'static>(
        &self,
        task: impl FnOnce(tauri::AppHandle) -> Result<R, String> + Send + 'static,
    ) -> Result<R, String> {
        let app = self.app.clone();
        let app_for_ui = app.clone();
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        app.run_on_main_thread(move || {
            let _ = sender.send(task(app_for_ui));
        })
        .map_err(|e| e.to_string())?;
        receiver.recv().map_err(|e| e.to_string())?
    }

    fn run_on_ui(
        &self,
        url: String,
        profile_name: String,
        shortcut: Option<(uuid::Uuid, uuid::Uuid)>,
        dashboard: bool,
    ) -> Result<String, String> {
        let shortcuts = self.shortcuts.clone();
        self.dispatch(move |app| {
            (|| {
                if let Some((shortcut_id, shortcut_profile)) = shortcut {
                    let key = (shortcut_id, shortcut_profile);
                    let mut windows = shortcuts
                        .lock()
                        .map_err(|_| "Shortcut window map poisoned".to_owned())?;
                    if let Some((label, old_url)) = windows.get(&key).cloned() {
                        if old_url == url && app.get_webview(&label).is_some() {
                            activate_webview(&app, &label)?;
                            return Ok(label);
                        }
                        // Closed like any panel, so the windows its page placed go with it.
                        let _ = apply_panel_action(&app, &label, dockpanda_api::PanelAction::Close);
                        windows.remove(&key);
                    }
                    let label = open_profile_window(
                        &app,
                        &url,
                        Some(&profile_name),
                        None,
                        None,
                        dashboard,
                    )?;
                    windows.insert(key, (label.clone(), url));
                    return Ok(label);
                }
                open_profile_window(&app, &url, Some(&profile_name), None, None, dashboard)
            })()
        })
    }
}

impl dockpanda_api::WindowOpener for AppWindowOpener {
    fn open(
        &self,
        url: &str,
        _profile_id: uuid::Uuid,
        profile_name: &str,
    ) -> Result<String, String> {
        self.run_on_ui(url.to_owned(), profile_name.to_owned(), None, false)
    }

    fn open_placed(
        &self,
        url: &str,
        _profile_id: uuid::Uuid,
        profile_name: &str,
        placement: &dockpanda_api::PanelPlacement,
    ) -> Result<String, String> {
        let (url, profile_name, placement) = (url.to_owned(), profile_name.to_owned(), *placement);
        self.dispatch(move |app| {
            open_profile_window(
                &app,
                &url,
                Some(&profile_name),
                None,
                Some(placement),
                false,
            )
        })
    }

    fn open_panel(
        &self,
        url: &str,
        _profile_id: uuid::Uuid,
        profile_name: &str,
        placement: &dockpanda_api::PanelPlacement,
        chrome: Option<&dockpanda_api::PanelChrome>,
    ) -> Result<String, String> {
        let (url, profile_name, placement, chrome) = (
            url.to_owned(),
            profile_name.to_owned(),
            *placement,
            chrome.cloned(),
        );
        self.dispatch(move |app| {
            open_profile_window_with(
                &app,
                &url,
                Some(&profile_name),
                None,
                Some(placement),
                false,
                chrome,
            )
        })
    }

    fn supports_panel_gesture(&self) -> bool {
        true
    }

    fn begin_gesture(&self) -> Result<dockpanda_api::PanelGesture, String> {
        self.dispatch(|app| panel_gesture::begin(&app))
    }

    fn end_gesture(&self) -> Result<dockpanda_api::PanelGesture, String> {
        self.dispatch(|app| panel_gesture::end(&app, "end"))
    }

    fn open_shortcut(
        &self,
        shortcut_id: uuid::Uuid,
        url: &str,
        profile_id: uuid::Uuid,
        profile_name: &str,
        dashboard: bool,
    ) -> Result<String, String> {
        self.run_on_ui(
            url.to_owned(),
            profile_name.to_owned(),
            Some((shortcut_id, profile_id)),
            dashboard,
        )
    }

    fn supports_panel_management(&self) -> bool {
        true
    }

    fn list_panels(&self) -> Result<Vec<dockpanda_api::PanelDescriptor>, String> {
        native_panels::reap(&self.app);
        let registry = self.app.state::<PanelRegistry>();
        let state = registry
            .state
            .lock()
            .map_err(|_| "Panel registry lock poisoned".to_owned())?;
        Ok(state
            .panels
            .values()
            .filter(|panel| {
                panel.kind == dockpanda_api::PanelKind::Native
                    || self.app.get_webview(&panel.panel_id).is_some()
            })
            .cloned()
            .collect())
    }

    fn panel_action(
        &self,
        id: &str,
        action: dockpanda_api::PanelAction,
    ) -> Result<dockpanda_api::PanelDescriptor, String> {
        let id = id.to_owned();
        self.dispatch(move |app| apply_panel_action(&app, &id, action))
    }

    fn panel_navigate(
        &self,
        id: &str,
        url: &str,
    ) -> Result<dockpanda_api::PanelDescriptor, String> {
        let (id, url) = (id.to_owned(), url.to_owned());
        self.dispatch(move |app| navigate_panel(&app, &id, &url))
    }

    fn set_fullscreen(&self, enabled: bool) -> Result<bool, String> {
        self.dispatch(move |app| set_workspace_fullscreen(&app, Some(enabled)))
    }

    fn supports_window_control(&self) -> bool {
        true
    }

    fn window_state(&self) -> Result<dockpanda_api::WindowState, String> {
        self.dispatch(|app| window_control::read_state(&app))
    }

    fn window_action(
        &self,
        action: dockpanda_api::WindowAction,
    ) -> Result<dockpanda_api::WindowState, String> {
        self.dispatch(move |app| window_control::perform(&app, action))
    }

    fn set_always_on_top(&self, enabled: bool) -> Result<dockpanda_api::WindowState, String> {
        self.dispatch(move |app| window_control::set_always_on_top(&app, enabled))
    }

    fn set_window_size(
        &self,
        size: dockpanda_api::WindowSize,
    ) -> Result<dockpanda_api::WindowState, String> {
        self.dispatch(move |app| window_control::set_size(&app, size))
    }

    fn set_window_position(
        &self,
        position: dockpanda_api::WindowPosition,
    ) -> Result<dockpanda_api::WindowState, String> {
        self.dispatch(move |app| window_control::set_position(&app, position))
    }

    fn create_desktop_shortcut(&self, shortcut_id: uuid::Uuid) -> Result<String, String> {
        make_desktop_shortcut(&self.app, shortcut_id)
            .map(|written| written.path.to_string_lossy().into_owned())
    }

    fn supports_panel_layout(&self) -> bool {
        true
    }

    fn get_layout(&self) -> Result<dockpanda_api::PanelLayout, String> {
        let registry = self.app.state::<PanelRegistry>();
        let mut state = registry
            .state
            .lock()
            .map_err(|_| "Panel registry lock poisoned".to_owned())?;
        let revision = state.settle();
        let mut items = state.layout.values().cloned().collect::<Vec<_>>();
        items.sort_by(|a, b| a.z.cmp(&b.z).then(a.id.cmp(&b.id)));
        Ok(dockpanda_api::PanelLayout { revision, items })
    }

    fn set_layout(
        &self,
        layout: dockpanda_api::PanelLayout,
    ) -> Result<dockpanda_api::PanelLayout, String> {
        self.dispatch(move |app| apply_panel_layout(&app, layout))
    }

    fn native_unavailable_reason(&self) -> Option<&'static str> {
        native_panels::unavailable_reason()
    }

    fn list_native_apps(&self) -> Result<Vec<dockpanda_core::NativeApp>, String> {
        dockpanda_native::list_apps()
    }

    fn list_native_windows(
        &self,
        app_id: &str,
    ) -> Result<Vec<dockpanda_core::NativeWindow>, String> {
        dockpanda_native::list_windows(app_id)
    }

    fn open_native_panel(
        &self,
        window_id: &str,
        placement: &dockpanda_api::PanelPlacement,
    ) -> Result<dockpanda_api::PanelDescriptor, String> {
        let (window_id, placement) = (window_id.to_owned(), *placement);
        self.dispatch(move |app| {
            native_panels::open(
                &app,
                &window_id,
                (!placement.is_empty()).then_some(placement),
                None,
            )
        })
    }

    fn open_native_shortcut(
        &self,
        shortcut_id: uuid::Uuid,
        target: &dockpanda_core::NativeTarget,
    ) -> Result<dockpanda_api::PanelDescriptor, String> {
        native_panels::open_shortcut(self, shortcut_id, target)
    }
}

/// Running apps with windows the shell can embed (Add server → Desktop app).
#[tauri::command]
async fn list_native_apps(
    window: tauri::Webview,
) -> Result<Vec<dockpanda_core::NativeApp>, String> {
    ensure_trusted_shell(&window)?;
    if let Some(reason) = native_panels::unavailable_reason() {
        return Err(reason.to_owned());
    }
    tauri::async_runtime::spawn_blocking(dockpanda_native::list_apps)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_native_windows(
    window: tauri::Webview,
    app_id: String,
) -> Result<Vec<dockpanda_core::NativeWindow>, String> {
    ensure_trusted_shell(&window)?;
    if let Some(reason) = native_panels::unavailable_reason() {
        return Err(reason.to_owned());
    }
    tauri::async_runtime::spawn_blocking(move || dockpanda_native::list_windows(&app_id))
        .await
        .map_err(|e| e.to_string())?
}

/// Saves a desktop app window as a shortcut that reopens after a restart.
#[tauri::command]
fn create_native_shortcut(
    app: tauri::AppHandle,
    window: tauri::Webview,
    name: String,
    exe_path: String,
    window_title: Option<String>,
) -> Result<dockpanda_core::Shortcut, String> {
    ensure_trusted_shell(&window)?;
    if let Some(reason) = native_panels::unavailable_reason() {
        return Err(reason.to_owned());
    }
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let store = dockpanda_core::Store::new(root.join("state.json"));
    let mut state = store.load().map_err(|e| e.to_string())?;
    let shortcut = state
        .create_native_shortcut(
            &name,
            dockpanda_core::NativeTarget {
                exe_path,
                window_title: window_title.filter(|title| !title.trim().is_empty()),
            },
        )
        .map_err(|e| e.to_string())?
        .clone();
    store.save(&state).map_err(|e| e.to_string())?;
    Ok(shortcut)
}

/// The window preferences the shell's Settings section shows.
#[tauri::command]
fn get_settings(
    app: tauri::AppHandle,
    window: tauri::Webview,
) -> Result<dockpanda_core::Settings, String> {
    ensure_trusted_shell(&window)?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let state = dockpanda_core::Store::new(root.join("state.json"))
        .load()
        .map_err(|e| e.to_string())?;
    Ok(state.settings)
}

/// Saves the shell's Settings toggles; absent keys keep their value.
#[tauri::command]
fn set_settings(
    app: tauri::AppHandle,
    window: tauri::Webview,
    close_to_tray: Option<bool>,
    start_minimized: Option<bool>,
    system_title_bar: Option<bool>,
) -> Result<dockpanda_core::Settings, String> {
    ensure_trusted_shell(&window)?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let store = dockpanda_core::Store::new(root.join("state.json"));
    let mut state = store.load().map_err(|e| e.to_string())?;
    if let Some(value) = close_to_tray {
        state.settings.close_to_tray = value;
    }
    if let Some(value) = start_minimized {
        state.settings.start_minimized = value;
    }
    if let Some(value) = system_title_bar {
        state.settings.system_title_bar = value;
    }
    store.save(&state).map_err(|e| e.to_string())?;
    Ok(state.settings)
}

/// The frame of the main window, as the shell needs it to draw its title bar.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct WindowFrame {
    /// The window has no native frame: the shell header is the title bar.
    frameless: bool,
    maximized: bool,
    /// The platform starts frameless by default, so "Use system title bar" is meaningful.
    can_customize: bool,
}

/// Window controls for the shell's custom title bar: `state`, `minimize`, `toggleMaximize`, `close`
/// and `drag` (start moving the window; the shell sends it on a mouse down in the header). Plain commands
/// rather than window-plugin calls, so the shell needs no extra capability. Always answers with the frame.
#[tauri::command]
fn shell_window(
    app: tauri::AppHandle,
    window: tauri::Webview,
    action: String,
) -> Result<WindowFrame, String> {
    ensure_trusted_shell(&window)?;
    let main = app
        .get_window("main")
        .ok_or_else(|| "Main DockPanda window is unavailable".to_owned())?;
    let failed = |error: tauri::Error| error.to_string();
    match action.as_str() {
        "state" => {}
        "minimize" => main.minimize().map_err(failed)?,
        "toggleMaximize" => {
            if main.is_maximized().map_err(failed)? {
                main.unmaximize().map_err(failed)?;
            } else {
                main.maximize().map_err(failed)?;
            }
        }
        // Goes through CloseRequested, so "close to tray" applies as it does to the system close button.
        "close" => main.close().map_err(failed)?,
        "drag" => main.start_dragging().map_err(failed)?,
        other => return Err(format!("Unknown window action: {other}")),
    }
    Ok(WindowFrame {
        frameless: !main.is_decorated().map_err(failed)?,
        maximized: main.is_maximized().map_err(failed)?,
        can_customize: cfg!(windows),
    })
}

/// Opens the web inspector of the shell's own window (the menu's Developer
/// tools item). Only the trusted shell may call it. Needs the `devtools`
/// feature, so it also works in release builds.
#[tauri::command]
fn open_devtools(window: tauri::Webview) -> Result<(), String> {
    ensure_trusted_shell(&window)?;
    window.open_devtools();
    Ok(())
}

/// Quits DockPanda (the tray's Quit does the same).
#[tauri::command]
fn shell_exit(window: tauri::Webview) -> Result<(), String> {
    ensure_trusted_shell(&window)?;
    window.app_handle().exit(0);
    Ok(())
}

#[tauri::command]
fn shell_fullscreen(window: tauri::Webview, enabled: Option<bool>) -> Result<bool, String> {
    ensure_trusted_shell(&window)?;
    let actual = set_workspace_fullscreen(window.app_handle(), enabled)?;
    if let Some(api) = window.app_handle().try_state::<dockpanda_api::ApiServer>() {
        api.emit_window_fullscreen(actual);
    }
    Ok(actual)
}

fn set_workspace_fullscreen(app: &tauri::AppHandle, enabled: Option<bool>) -> Result<bool, String> {
    let window = app
        .get_window("main")
        .ok_or_else(|| "Main DockPanda window is unavailable".to_owned())?;
    let enabled = match enabled {
        Some(value) => value,
        None => !window.is_fullscreen().map_err(|error| error.to_string())?,
    };
    window
        .set_fullscreen(enabled)
        .map_err(|error| error.to_string())?;
    window.is_fullscreen().map_err(|error| error.to_string())
}

fn apply_panel_layout(
    app: &tauri::AppHandle,
    layout: dockpanda_api::PanelLayout,
) -> Result<dockpanda_api::PanelLayout, String> {
    // A panel the user is dragging by its header stays where the drag has it: the host owns its rectangle.
    let layout = panel_chrome::keep_dragged(app, layout);
    layout.validate().map_err(str::to_owned)?;
    let registry = app.state::<PanelRegistry>();
    let (previous_revision, previous_items, descriptors) = {
        let mut state = registry
            .state
            .lock()
            .map_err(|_| "Panel registry lock poisoned".to_owned())?;
        // A change the launcher made since the dashboard read the layout (the window resized, a panel
        // closed) is a new revision: the write is refused and the dashboard reads again.
        let expected = state.settle().saturating_add(1);
        if layout.revision != expected {
            return Err("layout_revision_conflict".into());
        }
        if layout.items.len() != state.panels.len()
            || layout
                .items
                .iter()
                .any(|item| !state.panels.contains_key(&item.id))
        {
            return Err("layout_invalid:must_include_every_panel_once".into());
        }
        let previous = state
            .layout
            .values()
            .cloned()
            .collect::<Vec<dockpanda_api::PanelLayoutItem>>();
        if previous.len() != state.panels.len() {
            return Err("layout_invalid:workspace_state_incomplete".into());
        }
        (state.revision, previous, state.panels.clone())
    };
    for item in &layout.items {
        if !panel_exists(app, &item.id) || !descriptors.contains_key(&item.id) {
            return Err("panel_not_found".into());
        }
    }

    // During a canvas gesture the panels are stood in for by placeholders: the layout is recorded now and
    // the placeholders follow it frame by frame; the real webviews are placed once, when the gesture ends.
    if panel_gesture::is_active(app) {
        return panel_gesture::commit_layout(app, layout, previous_revision);
    }

    let restore = |items: &[dockpanda_api::PanelLayoutItem]| -> Result<(), String> {
        let mut failures = Vec::new();
        for item in items {
            if panel_exists(app, &item.id) {
                if let Err(error) = place_panel(app, item) {
                    failures.push(error);
                }
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("; "))
        }
    };

    // Overlapping panels are applied from the lowest z to the highest, so the
    // topmost panel is the one shown last (and focused below).
    let mut ordered = layout.items.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|item| item.z);
    let mut apply_error = None;
    for item in ordered {
        if let Err(error) = place_panel(app, item) {
            apply_error = Some(error);
            break;
        }
    }
    if let Some(error) = apply_error {
        return match restore(&previous_items) {
            Ok(()) => Err(format!("layout_apply_failed:{error}")),
            Err(rollback) => Err(format!(
                "layout_apply_failed:{error}; rollback_failed:{rollback}"
            )),
        };
    }

    let active_state = app.state::<ActivePanel>();
    let mut active = match active_state.0.lock() {
        Ok(active) => active,
        Err(_) => {
            return match restore(&previous_items) {
                Ok(()) => Err("layout_apply_failed:active_panel_lock_poisoned".into()),
                Err(error) => Err(format!(
                    "layout_apply_failed:active_panel_lock_poisoned; rollback_failed:{error}"
                )),
            }
        }
    };
    let mut state = match registry.state.lock() {
        Ok(state) => state,
        Err(_) => {
            drop(active);
            return match restore(&previous_items) {
                Ok(()) => Err("layout_apply_failed:panel_registry_lock_poisoned".into()),
                Err(error) => Err(format!(
                    "layout_apply_failed:panel_registry_lock_poisoned; rollback_failed:{error}"
                )),
            };
        }
    };
    if state.revision != previous_revision {
        drop(state);
        drop(active);
        let rollback = restore(&previous_items);
        return match rollback {
            Ok(()) => Err("layout_revision_conflict".into()),
            Err(error) => Err(format!("layout_revision_conflict; rollback_failed:{error}")),
        };
    }
    // A layout hands the arrangement to the dashboard, except for a panel it left exactly where the
    // registry has it (the dashboard's own page, echoed back as read): that one keeps following the
    // window when it is resized.
    state.commit_layout(&layout, active.as_deref());
    let top = layout
        .items
        .iter()
        .filter(|item| item.visible)
        .max_by_key(|item| item.z)
        .map(|item| item.id.clone());
    if !active.as_ref().is_some_and(|id| {
        layout
            .items
            .iter()
            .any(|item| item.id == *id && item.visible)
    }) {
        *active = top.clone();
    }
    drop(state);
    drop(active);
    if let Some(id) = top {
        if let Some(webview) = app.get_webview(&id) {
            let _ = webview.set_focus();
        } else {
            native_panels::focus(app, &id);
        }
    }
    Ok(layout)
}

/// A panel is a page webview or an embedded app window.
fn panel_exists(app: &tauri::AppHandle, id: &str) -> bool {
    app.get_webview(id).is_some() || native_panels::is_native(app, id)
}

/// Moves a panel to its layout rectangle and shows or hides it.
fn place_panel(
    app: &tauri::AppHandle,
    item: &dockpanda_api::PanelLayoutItem,
) -> Result<(), String> {
    if native_panels::is_native(app, &item.id) {
        return native_panels::place(app, item);
    }
    let webview = app
        .get_webview(&item.id)
        .ok_or_else(|| "Page panel is unavailable".to_owned())?;
    webview
        .set_bounds(layout_bounds(app, item))
        .map_err(|e| e.to_string())?;
    // A dashboard that scales a panel with its own window asks for the page zoom that goes with it.
    // Not every platform can zoom a page; the placement itself must not fail for that.
    if let Some(zoom) = item.zoom {
        let _ = webview.set_zoom(zoom);
    }
    if item.visible {
        webview.show()
    } else {
        webview.hide()
    }
    .map_err(|e| e.to_string())
}

fn layout_bounds(app: &tauri::AppHandle, item: &dockpanda_api::PanelLayoutItem) -> tauri::Rect {
    area_bounds(&main_area(app), item.x, item.y, item.width, item.height)
}

fn apply_panel_action(
    app: &tauri::AppHandle,
    id: &str,
    action: dockpanda_api::PanelAction,
) -> Result<dockpanda_api::PanelDescriptor, String> {
    if native_panels::is_native(app, id) {
        return native_panels::apply_action(app, id, action);
    }
    let Some(mut descriptor) = app
        .state::<PanelRegistry>()
        .state
        .lock()
        .map_err(|_| "Panel registry lock poisoned".to_owned())?
        .panels
        .get(id)
        .cloned()
    else {
        return Err("panel_not_found".into());
    };
    let webview = app
        .get_webview(id)
        .ok_or_else(|| "panel_not_found".to_owned())?;
    let mut maximized_geometry = None;
    match action {
        dockpanda_api::PanelAction::Focus | dockpanda_api::PanelAction::Show => {
            activate_webview(app, id)?;
            descriptor.visible = true;
        }
        dockpanda_api::PanelAction::Hide => {
            webview.hide().map_err(|e| e.to_string())?;
            descriptor.visible = false;
            if let Ok(mut active) = app.state::<ActivePanel>().0.lock() {
                if active.as_deref() == Some(id) {
                    *active = None;
                }
            }
        }
        dockpanda_api::PanelAction::Freeze => {
            webview.hide().map_err(|e| e.to_string())?;
            // The header's menu learns it before the page is suspended (a suspended page cannot run it).
            panel_chrome::sync_frozen(&webview, true);
            freeze_page(&webview, true);
            descriptor.visible = false;
            if let Ok(mut active) = app.state::<ActivePanel>().0.lock() {
                if active.as_deref() == Some(id) {
                    *active = None;
                }
            }
        }
        dockpanda_api::PanelAction::Unfreeze => {
            freeze_page(&webview, false);
            panel_chrome::sync_frozen(&webview, false);
            activate_webview(app, id)?;
            descriptor.visible = true;
        }
        dockpanda_api::PanelAction::Maximize => {
            activate_webview(app, id)?;
            let window = app
                .get_window("main")
                .ok_or_else(|| "Main DockPanda window is unavailable".to_owned())?;
            let area = page_area_for(&window)?;
            webview
                .set_bounds(area_bounds(&area, 0.0, 0.0, area.width, area.height))
                .map_err(|e| e.to_string())?;
            maximized_geometry = Some((area.width, area.height));
            descriptor.visible = true;
        }
        dockpanda_api::PanelAction::Back => {
            webview.eval("history.back()").map_err(|e| e.to_string())?;
        }
        dockpanda_api::PanelAction::Forward => {
            webview
                .eval("history.forward()")
                .map_err(|e| e.to_string())?;
        }
        dockpanda_api::PanelAction::Reload => {
            webview
                .eval("location.reload()")
                .map_err(|e| e.to_string())?;
        }
        dockpanda_api::PanelAction::Stop => {
            webview.eval("window.stop()").map_err(|e| e.to_string())?;
        }
        dockpanda_api::PanelAction::Navigate => {
            return Err("navigate is handled by panel_navigate".into());
        }
        dockpanda_api::PanelAction::Close => {
            webview.close().map_err(|e| e.to_string())?;
            if let Ok(mut active) = app.state::<ActivePanel>().0.lock() {
                if active.as_deref() == Some(id) {
                    *active = None;
                }
            }
            descriptor.visible = false;
        }
    }
    let registry = app.state::<PanelRegistry>();
    let mut state = registry
        .state
        .lock()
        .map_err(|_| "Panel registry lock poisoned".to_owned())?;
    let mut windows = Vec::new();
    if action == dockpanda_api::PanelAction::Close {
        panel_chrome::forget(app, id);
        windows = state.forget_panel(id);
    } else {
        state.panels.insert(id.to_owned(), descriptor.clone());
        if let Some(item) = state.layout.get_mut(id) {
            item.visible = descriptor.visible;
            if let Some((width, height)) = maximized_geometry {
                item.x = 0.0;
                item.y = 0.0;
                item.width = width;
                item.height = height;
            }
        }
    }
    drop(state);
    close_dashboard_windows(app, windows);
    Ok(descriptor)
}

/// Closes the windows a dashboard had placed, after the dashboard itself was closed: they are its
/// windows, so nothing is left running (or floating over another page) without it.
fn close_dashboard_windows(app: &tauri::AppHandle, windows: Vec<String>) {
    for window in windows {
        let Ok(panel) = apply_panel_action(app, &window, dockpanda_api::PanelAction::Close) else {
            continue;
        };
        if let Some(api) = app.try_state::<dockpanda_api::ApiServer>() {
            api.emit_panel_closed(&panel.panel_id, panel.profile_id);
        }
    }
}

/// Navigates a panel's webview to an http(s) URL the API already validated.
fn navigate_panel(
    app: &tauri::AppHandle,
    id: &str,
    url: &str,
) -> Result<dockpanda_api::PanelDescriptor, String> {
    if native_panels::is_native(app, id) {
        return Err("panel_action_unsupported".into());
    }
    let parsed = dockpanda_core::validate_web_url(url).map_err(|e| e.to_string())?;
    let webview = app
        .get_webview(id)
        .ok_or_else(|| "panel_not_found".to_owned())?;
    let registry = app.state::<PanelRegistry>();
    let mut descriptor = registry
        .state
        .lock()
        .map_err(|_| "Panel registry lock poisoned".to_owned())?
        .panels
        .get(id)
        .cloned()
        .ok_or_else(|| "panel_not_found".to_owned())?;
    webview
        .navigate(parsed.clone())
        .map_err(|e| e.to_string())?;
    descriptor.url = parsed.to_string();
    if let Ok(mut state) = registry.state.lock() {
        if let Some(panel) = state.panels.get_mut(id) {
            panel.url = descriptor.url.clone();
        }
    }
    Ok(descriptor)
}

fn ensure_trusted_shell(window: &tauri::Webview) -> Result<(), String> {
    let url = window.url().map_err(|e| e.to_string())?;
    let local_origin = (url.scheme() == "tauri" && url.host_str() == Some("localhost"))
        || (url.scheme() == "http" && url.host_str() == Some("tauri.localhost"));
    if window.label() != "main" || !local_origin {
        return Err("This command is available only to DockPanda's trusted local shell".into());
    }
    Ok(())
}

/// Opens a `dockpanda://open` link as a panel, like the API would, and brings
/// the launcher to the front. `shortcut=<id>` links focus that saved app (its
/// existing panel when it has one) and tell the shell which app it is.
pub(crate) fn open_link(
    app: &tauri::AppHandle,
    link: &dockpanda_core::OpenLink,
) -> Result<String, String> {
    use tauri::Emitter;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let state = dockpanda_core::Store::new(root.join("state.json"))
        .load()
        .map_err(|e| e.to_string())?;
    let opener = app.state::<std::sync::Arc<AppWindowOpener>>();
    let id = match link {
        dockpanda_core::OpenLink::Web { url, profile } => {
            let profile = state
                .resolve_profile(profile.as_deref())
                .map_err(|e| e.to_string())?
                .clone();
            opener.open(url.as_str(), profile.id, &profile.name)?
        }
        dockpanda_core::OpenLink::Shortcut { id } => {
            let shortcut = state
                .shortcuts
                .get(id)
                .ok_or_else(|| dockpanda_core::DomainError::ShortcutNotFound.to_string())?;
            let profile = state
                .profiles
                .get(&shortcut.profile_id)
                .ok_or_else(|| dockpanda_core::DomainError::ProfileNotFound.to_string())?;
            let label = opener.open_shortcut(
                *id,
                &shortcut.url,
                profile.id,
                &profile.name,
                shortcut.dashboard,
            )?;
            let _ = app.emit_to(
                "main",
                "shortcut-opened",
                serde_json::json!({ "id": id.to_string() }),
            );
            label
        }
    };
    if let Some(window) = app.get_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    Ok(id)
}
