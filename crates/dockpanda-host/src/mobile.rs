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

#[derive(serde::Serialize)]
struct ApiInfo {
    endpoint: &'static str,
    token: String,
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

#[tauri::command]
fn get_api_info(
    api: tauri::State<'_, ApiServer>,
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
    api: tauri::State<'_, ApiServer>,
    window: tauri::Webview,
) -> Result<ApiInfo, String> {
    ensure_trusted_shell(&window)?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let token = crate::new_token();
    crate::save_token(&root, &token).map_err(|e| e.to_string())?;
    api.replace_token(token.clone())?;
    Ok(ApiInfo {
        endpoint: "http://127.0.0.1:19340/v1",
        token,
    })
}

/// The pairing request waiting for the user, if any (the shell asks on load).
#[tauri::command]
fn pending_connect(
    api: tauri::State<'_, ApiServer>,
    window: tauri::Webview,
) -> Result<Option<dockpanda_api::ConnectPrompt>, String> {
    ensure_trusted_shell(&window)?;
    Ok(api.pending_connect())
}

/// Allow or Deny from the connect card.
#[tauri::command]
fn resolve_connect(
    api: tauri::State<'_, ApiServer>,
    window: tauri::Webview,
    request_id: String,
    allow: bool,
) -> Result<dockpanda_api::ConnectPrompt, String> {
    ensure_trusted_shell(&window)?;
    api.resolve_connect(&request_id, allow)
}

/// Connected apps, for the shell's Connected apps dialog.
#[tauri::command]
fn list_grants(
    api: tauri::State<'_, ApiServer>,
    window: tauri::Webview,
) -> Result<Vec<dockpanda_api::GrantView>, String> {
    ensure_trusted_shell(&window)?;
    api.list_grants()
}

#[tauri::command]
fn revoke_grant(
    api: tauri::State<'_, ApiServer>,
    window: tauri::Webview,
    origin: String,
) -> Result<bool, String> {
    ensure_trusted_shell(&window)?;
    api.revoke_grant(&origin)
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
            let api = ApiServer::new(crate::load_or_create_token(&root)?);
            app.manage(api.clone());
            // A pairing request asks the shell to show its Allow / Deny card.
            use tauri::Emitter;
            let notify_handle = app.handle().clone();
            api.set_connect_notifier(move |prompt| {
                let _ = notify_handle.emit_to("main", "connect-requested", &prompt);
            });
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
            tauri::async_runtime::spawn(async move {
                if let Err(error) = api.serve(19_340, store, opener).await {
                    eprintln!("DockPanda local API failed to start: {error}");
                }
            });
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
            get_api_info,
            rotate_api_token,
            pending_connect,
            resolve_connect,
            list_grants,
            revoke_grant,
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
