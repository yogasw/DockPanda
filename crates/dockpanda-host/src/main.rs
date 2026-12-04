#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use dockpanda_api::WindowOpener;
use tauri::Manager;

mod extensions;

fn main() {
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
        .setup(|app| {
            let root = app.path().app_data_dir()?;
            std::fs::create_dir_all(&root)?;
            let store = dockpanda_core::Store::new(root.join("state.json"));
            store.load()?;
            app.manage(ActivePanel::default());
            app.manage(PanelRegistry::default());
            let api = dockpanda_api::ApiServer::new(load_or_create_token(&root)?);
            app.manage(api.clone());
            let opener = std::sync::Arc::new(AppWindowOpener::new(app.handle().clone()));
            // The shell's open_shortcut command shares this opener so a saved
            // shortcut re-activates its panel instead of opening a duplicate.
            app.manage(opener.clone());
            tauri::async_runtime::spawn(async move {
                if let Err(error) = api.serve(19_340, store, opener).await {
                    eprintln!("DockPanda local API failed to start: {error}");
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_web_window,
            navigate_back,
            navigate_forward,
            reload_active,
            shell_fullscreen,
            hide_active_panel,
            show_active_panel,
            list_profiles,
            create_profile,
            list_shortcuts,
            create_shortcut,
            delete_shortcut,
            open_shortcut,
            get_api_info,
            rotate_api_token,
            list_allowed_origins,
            set_allowed_origins
        ])
        .run(tauri::generate_context!())
        .expect("DockPanda failed to start");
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
) -> Result<String, String> {
    use dockpanda_core::{validate_web_url, Store, DEFAULT_PROFILE_NAME};
    use tauri::{Emitter, LogicalPosition, LogicalSize, WebviewBuilder, WindowEvent};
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
    let main = app
        .get_window("main")
        .ok_or_else(|| "Main DockPanda window is unavailable".to_owned())?;
    let scale = main.scale_factor().map_err(|e| e.to_string())?;
    let inner = main.inner_size().map_err(|e| e.to_string())?;
    let width = f64::from(inner.width) / scale;
    let height = (f64::from(inner.height) / scale - 58.0).max(1.0);
    let app_handle = app.clone();
    let navigation_handle = app.clone();
    let builder = WebviewBuilder::new(label.clone(), tauri::WebviewUrl::External(parsed.clone()))
        .data_directory(data_dir)
        .profile_identifier(*profile.id.as_bytes())
        .on_navigation(move |url| {
            let allowed = matches!(url.scheme(), "http" | "https") && url.host_str().is_some();
            if allowed {
                let _ = navigation_handle.emit_to("main", "panel-navigated", url.as_str());
            }
            allowed
        });
    let builder = extensions::configure(builder, &root, profile.id)?;
    let webview = main
        .add_child(
            builder,
            LogicalPosition::new(0.0, 58.0),
            LogicalSize::new(width, height),
        )
        .map_err(|e| e.to_string())?;
    let webview = std::sync::Arc::new(std::sync::Mutex::new(webview));
    let resize_handle = webview.clone();
    let resize_app = app.clone();
    let resize_label = label.clone();
    let parent = main.clone();
    main.on_window_event(move |event| {
        if let WindowEvent::Resized(size) = event {
            let scale = parent.scale_factor().unwrap_or(1.0);
            let default_width = f64::from(size.width) / scale;
            let default_height = (f64::from(size.height) / scale - 58.0).max(1.0);
            let item = resize_app
                .try_state::<PanelRegistry>()
                .and_then(|registry| {
                    registry
                        .state
                        .lock()
                        .ok()
                        .and_then(|s| s.layout.get(&resize_label).cloned())
                });
            let (x, y, width, height) = item
                .map(|item| (item.x, item.y, item.width, item.height))
                .unwrap_or((0.0, 0.0, default_width, default_height));
            if let Ok(webview) = resize_handle.lock() {
                let bounds = tauri::Rect {
                    position: LogicalPosition::new(x, y + 58.0).into(),
                    size: LogicalSize::new(width, height).into(),
                };
                let _ = webview.set_bounds(bounds);
            }
        }
    });
    activate_webview(app, &label)?;
    if let Some(registry) = app.try_state::<PanelRegistry>() {
        if let Ok(mut state) = registry.state.lock() {
            state.panels.insert(
                label.clone(),
                dockpanda_api::PanelDescriptor {
                    panel_id: label.clone(),
                    url: parsed.to_string(),
                    profile_id: profile.id,
                    profile: profile.name.clone(),
                    visible: true,
                },
            );
            state.layout.insert(
                label.clone(),
                dockpanda_api::PanelLayoutItem {
                    id: label.clone(),
                    x: 0.0,
                    y: 0.0,
                    width,
                    height,
                    z: 0,
                    visible: true,
                },
            );
        }
    }
    let _ = app_handle.emit_to(
        "main",
        "panel-opened",
        serde_json::json!({ "windowId": label.clone(), "url": parsed.as_str(), "profile": profile.name }),
    );
    Ok(label)
}

#[derive(Default)]
struct ActivePanel(std::sync::Mutex<Option<String>>);

#[derive(Default)]
struct PanelRegistry {
    state: std::sync::Mutex<PanelRegistryState>,
}

#[derive(Default)]
struct PanelRegistryState {
    panels: std::collections::HashMap<String, dockpanda_api::PanelDescriptor>,
    layout: std::collections::HashMap<String, dockpanda_api::PanelLayoutItem>,
    revision: u64,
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
    let active = app.state::<ActivePanel>();
    let mut active = active
        .0
        .lock()
        .map_err(|_| "Active panel lock poisoned".to_owned())?;
    if let Some(registry) = app.try_state::<PanelRegistry>() {
        if let Ok(mut state) = registry.state.lock() {
            let visible = state
                .panels
                .iter()
                .filter(|(id, panel)| id.as_str() != label && panel.visible)
                .map(|(id, _)| id.clone())
                .collect::<Vec<_>>();
            for id in visible {
                if let Some(webview) = app.get_webview(&id) {
                    let _ = webview.hide();
                }
                if let Some(panel) = state.panels.get_mut(&id) {
                    panel.visible = false;
                }
                if let Some(item) = state.layout.get_mut(&id) {
                    item.visible = false;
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
    Ok(())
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
    if let Some(label) = label {
        if let Some(webview) = app.get_webview(&label) {
            webview.hide().map_err(|e| e.to_string())?;
        }
        if let Some(registry) = app.try_state::<PanelRegistry>() {
            if let Ok(mut state) = registry.state.lock() {
                if let Some(panel) = state.panels.get_mut(&label) {
                    panel.visible = false;
                }
                if let Some(item) = state.layout.get_mut(&label) {
                    item.visible = false;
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
fn create_shortcut(
    app: tauri::AppHandle,
    window: tauri::Webview,
    name: String,
    url: String,
    profile: Option<String>,
    fullscreen: Option<bool>,
) -> Result<dockpanda_core::Shortcut, String> {
    ensure_trusted_shell(&window)?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let store = dockpanda_core::Store::new(root.join("state.json"));
    let mut state = store.load().map_err(|e| e.to_string())?;
    let id = state
        .create_shortcut(&name, &url, profile.as_deref())
        .map_err(|e| e.to_string())?
        .id;
    let record = state.shortcuts.get_mut(&id).expect("created shortcut");
    record.fullscreen = fullscreen.unwrap_or(false);
    let shortcut = record.clone();
    store.save(&state).map_err(|e| e.to_string())?;
    Ok(shortcut)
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
    let profile = state
        .profiles
        .get(&shortcut.profile_id)
        .ok_or_else(|| dockpanda_core::DomainError::ProfileNotFound.to_string())?;
    opener.open_shortcut(id, &shortcut.url, profile.id, &profile.name)
}

/// Websites paired with the local API (CORS allowlist), for the shell's
/// Local API dialog.
#[tauri::command]
fn list_allowed_origins(
    app: tauri::AppHandle,
    window: tauri::Webview,
) -> Result<Vec<String>, String> {
    ensure_trusted_shell(&window)?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let state = dockpanda_core::Store::new(root.join("state.json"))
        .load()
        .map_err(|e| e.to_string())?;
    Ok(state.allowed_origins)
}

#[tauri::command]
fn set_allowed_origins(
    app: tauri::AppHandle,
    window: tauri::Webview,
    origins: Vec<String>,
) -> Result<Vec<String>, String> {
    ensure_trusted_shell(&window)?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let store = dockpanda_core::Store::new(root.join("state.json"));
    let mut state = store.load().map_err(|e| e.to_string())?;
    let list = state
        .set_allowed_origins(&origins)
        .map_err(|e| e.to_string())?
        .to_vec();
    store.save(&state).map_err(|e| e.to_string())?;
    Ok(list)
}

struct AppWindowOpener {
    app: tauri::AppHandle,
    shortcuts: std::sync::Arc<
        std::sync::Mutex<std::collections::HashMap<uuid::Uuid, (String, String, uuid::Uuid)>>,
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
    ) -> Result<String, String> {
        let shortcuts = self.shortcuts.clone();
        self.dispatch(move |app| {
            (|| {
                if let Some((shortcut_id, shortcut_profile)) = shortcut {
                    let mut windows = shortcuts
                        .lock()
                        .map_err(|_| "Shortcut window map poisoned".to_owned())?;
                    if let Some((label, old_url, old_profile)) = windows.get(&shortcut_id).cloned()
                    {
                        if old_url == url && old_profile == shortcut_profile {
                            if app.get_webview(&label).is_some() {
                                activate_webview(&app, &label)?;
                                return Ok(label);
                            }
                        }
                        if let Some(webview) = app.get_webview(&label) {
                            let _ = webview.close();
                        }
                        windows.remove(&shortcut_id);
                    }
                    let label = open_profile_window(&app, &url, Some(&profile_name), None)?;
                    windows.insert(shortcut_id, (label.clone(), url, shortcut_profile));
                    return Ok(label);
                }
                open_profile_window(&app, &url, Some(&profile_name), None)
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
        self.run_on_ui(url.to_owned(), profile_name.to_owned(), None)
    }

    fn open_shortcut(
        &self,
        shortcut_id: uuid::Uuid,
        url: &str,
        profile_id: uuid::Uuid,
        profile_name: &str,
    ) -> Result<String, String> {
        self.run_on_ui(
            url.to_owned(),
            profile_name.to_owned(),
            Some((shortcut_id, profile_id)),
        )
    }

    fn supports_panel_management(&self) -> bool {
        true
    }

    fn list_panels(&self) -> Result<Vec<dockpanda_api::PanelDescriptor>, String> {
        let registry = self.app.state::<PanelRegistry>();
        let state = registry
            .state
            .lock()
            .map_err(|_| "Panel registry lock poisoned".to_owned())?;
        Ok(state
            .panels
            .values()
            .filter(|panel| self.app.get_webview(&panel.panel_id).is_some())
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

    fn set_fullscreen(&self, enabled: bool) -> Result<bool, String> {
        self.dispatch(move |app| set_workspace_fullscreen(&app, Some(enabled)))
    }

    fn supports_panel_layout(&self) -> bool {
        true
    }

    fn get_layout(&self) -> Result<dockpanda_api::PanelLayout, String> {
        let registry = self.app.state::<PanelRegistry>();
        let state = registry
            .state
            .lock()
            .map_err(|_| "Panel registry lock poisoned".to_owned())?;
        let mut items = state.layout.values().cloned().collect::<Vec<_>>();
        items.sort_by(|a, b| a.z.cmp(&b.z).then(a.id.cmp(&b.id)));
        Ok(dockpanda_api::PanelLayout {
            revision: state.revision,
            items,
        })
    }

    fn set_layout(
        &self,
        layout: dockpanda_api::PanelLayout,
    ) -> Result<dockpanda_api::PanelLayout, String> {
        self.dispatch(move |app| apply_panel_layout(&app, layout))
    }
}

#[tauri::command]
fn shell_fullscreen(window: tauri::Webview, enabled: Option<bool>) -> Result<bool, String> {
    ensure_trusted_shell(&window)?;
    set_workspace_fullscreen(window.app_handle(), enabled)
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
    layout.validate().map_err(str::to_owned)?;
    let registry = app.state::<PanelRegistry>();
    let (previous_revision, previous_items, descriptors) = {
        let state = registry
            .state
            .lock()
            .map_err(|_| "Panel registry lock poisoned".to_owned())?;
        let expected = state.revision.saturating_add(1);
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
        if app.get_webview(&item.id).is_none() || !descriptors.contains_key(&item.id) {
            return Err("panel_not_found".into());
        }
    }

    let restore = |items: &[dockpanda_api::PanelLayoutItem]| -> Result<(), String> {
        let mut failures = Vec::new();
        for item in items {
            if let Some(webview) = app.get_webview(&item.id) {
                let bounds = layout_bounds(item);
                if let Err(error) = webview.set_bounds(bounds) {
                    failures.push(error.to_string());
                }
                let result = if item.visible {
                    webview.show()
                } else {
                    webview.hide()
                };
                if let Err(error) = result {
                    failures.push(error.to_string());
                }
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("; "))
        }
    };

    let mut apply_error = None;
    for item in &layout.items {
        let Some(webview) = app.get_webview(&item.id) else {
            apply_error = Some("Page panel is unavailable".to_owned());
            break;
        };
        if let Err(error) = webview.set_bounds(layout_bounds(item)) {
            apply_error = Some(error.to_string());
            break;
        }
        let result = if item.visible {
            webview.show()
        } else {
            webview.hide()
        };
        if let Err(error) = result {
            apply_error = Some(error.to_string());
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
    for item in &layout.items {
        if let Some(descriptor) = state.panels.get_mut(&item.id) {
            descriptor.visible = item.visible;
        }
        state.layout.insert(item.id.clone(), item.clone());
    }
    state.revision = layout.revision;
    if !active.as_ref().is_some_and(|id| {
        layout
            .items
            .iter()
            .any(|item| item.id == *id && item.visible)
    }) {
        *active = layout
            .items
            .iter()
            .find(|item| item.visible)
            .map(|item| item.id.clone());
    }
    Ok(layout)
}

fn layout_bounds(item: &dockpanda_api::PanelLayoutItem) -> tauri::Rect {
    tauri::Rect {
        position: tauri::LogicalPosition::new(item.x, item.y + 58.0).into(),
        size: tauri::LogicalSize::new(item.width, item.height).into(),
    }
}

fn apply_panel_action(
    app: &tauri::AppHandle,
    id: &str,
    action: dockpanda_api::PanelAction,
) -> Result<dockpanda_api::PanelDescriptor, String> {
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
        dockpanda_api::PanelAction::Maximize => {
            activate_webview(app, id)?;
            let window = app
                .get_window("main")
                .ok_or_else(|| "Main DockPanda window is unavailable".to_owned())?;
            let scale = window.scale_factor().map_err(|e| e.to_string())?;
            let size = window.inner_size().map_err(|e| e.to_string())?;
            let width = f64::from(size.width) / scale;
            let height = (f64::from(size.height) / scale - 58.0).max(1.0);
            webview
                .set_bounds(tauri::Rect {
                    position: tauri::LogicalPosition::new(0.0, 58.0).into(),
                    size: tauri::LogicalSize::new(width, height).into(),
                })
                .map_err(|e| e.to_string())?;
            maximized_geometry = Some((width, height));
            descriptor.visible = true;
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
    if action == dockpanda_api::PanelAction::Close {
        state.panels.remove(id);
        state.layout.remove(id);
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
    Ok(descriptor)
}

#[derive(serde::Serialize)]
struct ApiInfo {
    endpoint: &'static str,
    token: String,
}

#[tauri::command]
fn get_api_info(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
) -> Result<ApiInfo, String> {
    ensure_trusted_shell(&window)?;
    Ok(ApiInfo {
        endpoint: "http://127.0.0.1:19340/v1",
        token: api.token(),
    })
}

#[tauri::command]
fn rotate_api_token(
    app: tauri::AppHandle,
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::Webview,
) -> Result<ApiInfo, String> {
    ensure_trusted_shell(&window)?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let token = new_token();
    save_token(&root, &token).map_err(|e| e.to_string())?;
    api.replace_token(token.clone())?;
    Ok(ApiInfo {
        endpoint: "http://127.0.0.1:19340/v1",
        token,
    })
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

fn new_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

fn load_or_create_token(root: &std::path::Path) -> std::io::Result<String> {
    let path = root.join("api-token");
    if path.exists() {
        return std::fs::read_to_string(path).map(|value| value.trim().to_owned());
    }
    let token = new_token();
    save_token(root, &token)?;
    Ok(token)
}

fn save_token(root: &std::path::Path, token: &str) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = root.join("api-token.tmp");
    let path = root.join("api-token");
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&tmp)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(token.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(tmp, path)
}
