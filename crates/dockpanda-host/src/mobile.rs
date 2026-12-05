//! Android and iOS. A phone has one window, so DockPanda runs in single-page
//! mode: the shell (start page, shortcuts, profiles, Local API settings) opens
//! a site by navigating the app's only webview to it, and the system Back
//! gesture returns to the shell. Panels, layouts, fullscreen of the launcher
//! window and extensions are desktop features; the API reports them as
//! unavailable here. Profiles are kept as data, but the mobile webviews share
//! one cookie store until per-profile storage is proven on each OS.

use dockpanda_api::{ApiServer, WindowOpener};
use dockpanda_core::{Profile, Shortcut, Store};
use tauri::Manager;

fn store(app: &tauri::AppHandle) -> Result<Store, String> {
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    Ok(Store::new(root.join("state.json")))
}

fn ensure_trusted_shell(window: &tauri::Webview) -> Result<(), String> {
    let url = window.url().map_err(|e| e.to_string())?;
    let local = (url.scheme() == "tauri" && url.host_str() == Some("localhost"))
        || (matches!(url.scheme(), "http" | "https") && url.host_str() == Some("tauri.localhost"));
    if window.label() != "main" || !local {
        return Err("This command is available only to DockPanda's trusted local shell".into());
    }
    Ok(())
}

/// Opens a page in the app's webview (validated like every other entry point).
fn navigate(app: &tauri::AppHandle, url: &str) -> Result<String, String> {
    let parsed = dockpanda_core::validate_web_url(url).map_err(|e| e.to_string())?;
    let main = app
        .get_webview_window("main")
        .ok_or_else(|| "DockPanda's window is unavailable".to_owned())?;
    main.navigate(parsed).map_err(|e| e.to_string())?;
    Ok("main".into())
}

pub(crate) fn open_link(
    app: &tauri::AppHandle,
    link: &dockpanda_core::OpenLink,
) -> Result<String, String> {
    match link {
        dockpanda_core::OpenLink::Web { url, .. } => navigate(app, url.as_str()),
        dockpanda_core::OpenLink::Shortcut { id } => {
            let state = store(app)?.load().map_err(|e| e.to_string())?;
            let shortcut = state
                .shortcuts
                .get(id)
                .ok_or_else(|| dockpanda_core::DomainError::ShortcutNotFound.to_string())?;
            navigate(app, &shortcut.url)
        }
    }
}

struct MobileOpener {
    app: tauri::AppHandle,
}

impl WindowOpener for MobileOpener {
    fn open(
        &self,
        url: &str,
        _profile_id: uuid::Uuid,
        _profile_name: &str,
    ) -> Result<String, String> {
        navigate(&self.app, url)
    }
}

#[tauri::command]
fn open_web_window(
    app: tauri::AppHandle,
    window: tauri::Webview,
    url: String,
    profile: Option<String>,
) -> Result<String, String> {
    ensure_trusted_shell(&window)?;
    let state = store(&app)?.load().map_err(|e| e.to_string())?;
    state
        .resolve_profile(profile.as_deref())
        .map_err(|e| e.to_string())?;
    navigate(&app, &url)
}

#[tauri::command]
fn list_profiles(app: tauri::AppHandle, window: tauri::Webview) -> Result<Vec<Profile>, String> {
    ensure_trusted_shell(&window)?;
    let state = store(&app)?.load().map_err(|e| e.to_string())?;
    Ok(state.profiles.into_values().collect())
}

#[tauri::command]
fn create_profile(
    app: tauri::AppHandle,
    window: tauri::Webview,
    name: String,
) -> Result<Profile, String> {
    ensure_trusted_shell(&window)?;
    let store = store(&app)?;
    let mut state = store.load().map_err(|e| e.to_string())?;
    let profile = state
        .create_profile(&name)
        .map_err(|e| e.to_string())?
        .clone();
    store.save(&state).map_err(|e| e.to_string())?;
    Ok(profile)
}

#[tauri::command]
fn list_shortcuts(app: tauri::AppHandle, window: tauri::Webview) -> Result<Vec<Shortcut>, String> {
    ensure_trusted_shell(&window)?;
    let state = store(&app)?.load().map_err(|e| e.to_string())?;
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
) -> Result<Shortcut, String> {
    ensure_trusted_shell(&window)?;
    let store = store(&app)?;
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

/// Moves an app to another profile and/or shows or hides its address bar.
#[tauri::command]
fn update_shortcut(
    app: tauri::AppHandle,
    window: tauri::Webview,
    id: String,
    profile: Option<String>,
    show_address_bar: Option<bool>,
) -> Result<Shortcut, String> {
    ensure_trusted_shell(&window)?;
    crate::update_shortcut_view(&app, &id, profile.as_deref(), show_address_bar)
}

/// Version, platform and links (the shell's About panel).
#[tauri::command]
fn app_info(window: tauri::Webview) -> Result<crate::AppInfo, String> {
    ensure_trusted_shell(&window)?;
    Ok(crate::app_info())
}

/// OS shortcuts are a desktop feature.
#[tauri::command]
fn create_desktop_shortcut(window: tauri::Webview, id: String) -> Result<String, String> {
    ensure_trusted_shell(&window)?;
    // Named `id` because Tauri maps argument names to the keys invoke() sends.
    let _ = id;
    Err("Desktop shortcuts are not available on mobile".into())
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
    let store = store(&app)?;
    let mut state = store.load().map_err(|e| e.to_string())?;
    state.remove_shortcut(id).map_err(|e| e.to_string())?;
    store.save(&state).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_shortcut(
    app: tauri::AppHandle,
    window: tauri::Webview,
    id: String,
) -> Result<String, String> {
    ensure_trusted_shell(&window)?;
    let id = uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let state = store(&app)?.load().map_err(|e| e.to_string())?;
    let shortcut = state
        .shortcuts
        .get(&id)
        .ok_or_else(|| dockpanda_core::DomainError::ShortcutNotFound.to_string())?;
    navigate(&app, &shortcut.url)
}

/// Mobile pages open in the one webview and do not get the in-page SDK, so the permission
/// list stays empty here; the shell still asks for these commands.
#[tauri::command]
fn pending_ask(window: tauri::Webview) -> Result<Option<dockpanda_api::OriginPrompt>, String> {
    ensure_trusted_shell(&window)?;
    Ok(None)
}

#[tauri::command]
fn resolve_ask(window: tauri::Webview, request_id: String, allow: bool) -> Result<(), String> {
    ensure_trusted_shell(&window)?;
    let _ = (request_id, allow);
    Err("unknown request".into())
}

/// Does the app's server answer? Updates the connection state pages can read, and
/// returns it with the plain hint the shell shows ("Check your VPN connection or the
/// server."). The probe blocks, so it runs on the blocking pool.
#[tauri::command]
async fn probe_server(
    api: tauri::State<'_, ApiServer>,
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

/// The remembered decision for the current page's origin (`allow`, `block`, or none
/// when the page was never asked), for the "This site" toggle in the menu.
#[tauri::command]
fn site_policy(
    api: tauri::State<'_, ApiServer>,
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
    api: tauri::State<'_, ApiServer>,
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
    api: tauri::State<'_, ApiServer>,
    window: tauri::Webview,
) -> Result<dockpanda_api::Theme, String> {
    ensure_trusted_shell(&window)?;
    api.theme()
}

/// The Theme menu changes the color mode only; tokens and css stay.
#[tauri::command]
fn set_theme_mode(
    api: tauri::State<'_, ApiServer>,
    window: tauri::Webview,
    mode: dockpanda_api::ThemeMode,
) -> Result<dockpanda_api::Theme, String> {
    ensure_trusted_shell(&window)?;
    api.set_theme_mode(mode)
}

/// "Reset web app theme": back to the built-in look.
#[tauri::command]
fn reset_theme(
    api: tauri::State<'_, ApiServer>,
    window: tauri::Webview,
) -> Result<dockpanda_api::Theme, String> {
    ensure_trusted_shell(&window)?;
    api.reset_theme()
}

/// The app manifest of a shortcut (`dockpanda.manifest/v1`).
#[tauri::command]
fn get_manifest(
    api: tauri::State<'_, ApiServer>,
    window: tauri::Webview,
    id: String,
) -> Result<serde_json::Value, String> {
    ensure_trusted_shell(&window)?;
    api.manifest(uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?)
}

/// Replaces a shortcut's manifest; the error lists every problem with its JSON pointer.
#[tauri::command]
fn set_manifest(
    api: tauri::State<'_, ApiServer>,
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
    api: tauri::State<'_, ApiServer>,
    window: tauri::Webview,
    manifest: serde_json::Value,
) -> Result<String, String> {
    ensure_trusted_shell(&window)?;
    api.create_from_manifest(&manifest).map(|id| id.to_string())
}

/// Dry run for the manifest editor's live validation.
#[tauri::command]
fn validate_manifest(
    api: tauri::State<'_, ApiServer>,
    window: tauri::Webview,
    manifest: serde_json::Value,
) -> Result<serde_json::Value, String> {
    ensure_trusted_shell(&window)?;
    Ok(api.validate_manifest(&manifest))
}

/// The manifest JSON Schema the shell renders its form and autocomplete from.
#[tauri::command]
fn get_manifest_schema(
    api: tauri::State<'_, ApiServer>,
    window: tauri::Webview,
) -> Result<serde_json::Value, String> {
    ensure_trusted_shell(&window)?;
    Ok(api.manifest_schema())
}

/// The built-in templates of the manifest editor.
#[tauri::command]
fn list_templates(
    api: tauri::State<'_, ApiServer>,
    window: tauri::Webview,
) -> Result<serde_json::Value, String> {
    ensure_trusted_shell(&window)?;
    Ok(api.manifest_templates())
}

/// Mobile keeps its chrome: the shell's auto-hide options and chrome report are desktop only.
#[tauri::command]
fn set_chrome_layout(
    _rail: f64,
    _toolbar: f64,
    _bar: f64,
    _scale: Option<f64>,
) -> Result<(), String> {
    Ok(())
}

/// Desktop-only controls answer harmlessly so the shared shell keeps working.
/// Mobile apps are closed by the system, not by the app.
#[tauri::command]
fn shell_exit() -> Result<(), String> {
    Err("Exit is not available on mobile".to_owned())
}

#[tauri::command]
fn shell_fullscreen(enabled: Option<bool>) -> Result<bool, String> {
    let _ = enabled;
    Ok(false)
}
#[tauri::command]
fn hide_active_panel() -> Result<(), String> {
    Ok(())
}
#[tauri::command]
fn show_active_panel() -> Result<(), String> {
    Ok(())
}
#[tauri::command]
fn inset_active_panel(left: Option<f64>, right: Option<f64>) -> Result<(), String> {
    let _ = (left, right);
    Ok(())
}
#[tauri::command]
fn navigate_back(window: tauri::Webview) -> Result<(), String> {
    window.eval("history.back()").map_err(|e| e.to_string())
}
#[tauri::command]
fn navigate_forward(window: tauri::Webview) -> Result<(), String> {
    window.eval("history.forward()").map_err(|e| e.to_string())
}
#[tauri::command]
fn reload_active(window: tauri::Webview) -> Result<(), String> {
    window.eval("location.reload()").map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_deep_link::init())
        .setup(|app| {
            let root = app.path().app_data_dir()?;
            std::fs::create_dir_all(&root)?;
            let store = Store::new(root.join("state.json"));
            store.load()?;
            let api = ApiServer::new();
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
            let opener = std::sync::Arc::new(MobileOpener {
                app: app.handle().clone(),
            });
            // No server: the API is reached only in-process.
            api.attach(store, opener);
            app.manage(crate::updater::UpdateState::default());
            crate::updater::spawn_startup_check(app.handle());
            crate::listen_for_links(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_web_window,
            navigate_back,
            navigate_forward,
            reload_active,
            shell_fullscreen,
            shell_exit,
            hide_active_panel,
            show_active_panel,
            inset_active_panel,
            list_profiles,
            create_profile,
            list_shortcuts,
            create_shortcut,
            update_shortcut,
            create_desktop_shortcut,
            app_info,
            inspect_app,
            check_update,
            pending_update,
            install_update,
            delete_shortcut,
            open_shortcut,
            pending_ask,
            resolve_ask,
            probe_server,
            site_policy,
            set_site_policy,
            get_theme,
            set_theme_mode,
            reset_theme,
            get_manifest,
            set_manifest,
            create_from_manifest,
            validate_manifest,
            list_templates,
            get_manifest_schema,
            set_chrome_layout
        ])
        .run(tauri::generate_context!())
        .expect("DockPanda failed to start");
}
