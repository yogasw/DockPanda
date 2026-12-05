//! DockPanda app. Desktop (Windows, macOS, Linux) runs the multi-panel
//! workspace; Android and iOS run the same shell in single-page mode.
//! Both start the loopback API and accept `dockpanda://open?url=…` links.

#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;
mod updater;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(desktop)]
    desktop::run();
    #[cfg(mobile)]
    mobile::run();
}

/// Opens `dockpanda://open?url=…` links the OS hands over: the one that
/// started the app and every later one (a second instance forwards its link
/// to this one on Windows and Linux).
pub(crate) fn listen_for_links(app: &tauri::AppHandle) {
    use tauri_plugin_deep_link::DeepLinkExt;
    #[cfg(any(target_os = "linux", all(debug_assertions, target_os = "windows")))]
    if let Err(error) = app.deep_link().register_all() {
        eprintln!("DockPanda could not register its link scheme: {error}");
    }
    let handle = app.clone();
    let run = move |raw: &str| match dockpanda_core::parse_open_link(raw) {
        Ok(link) => {
            if let Err(error) = open_link(&handle, &link) {
                eprintln!("DockPanda could not open a link: {error}");
            }
        }
        Err(error) => eprintln!("DockPanda ignored a link: {error}"),
    };
    if let Ok(Some(urls)) = app.deep_link().get_current() {
        for url in urls {
            run(url.as_str());
        }
    }
    app.deep_link().on_open_url(move |event| {
        for url in event.urls() {
            run(url.as_str());
        }
    });
}

/// What the About panel shows.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppInfo {
    version: &'static str,
    /// `windows`, `macos`, `linux`, `android` or `ios`.
    os: &'static str,
    arch: &'static str,
    /// Short git commit of the build, when it was known at build time.
    commit: Option<&'static str>,
    /// UTC build date, `YYYY-MM-DD`.
    build_date: Option<&'static str>,
    /// The repository releases and docs are published from.
    repo_url: String,
}

pub(crate) fn app_info() -> AppInfo {
    AppInfo {
        version: env!("DOCKPANDA_VERSION"),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        commit: option_env!("DOCKPANDA_COMMIT"),
        build_date: option_env!("DOCKPANDA_BUILD_DATE"),
        repo_url: updater::repo_url(),
    }
}

/// Changes which profile an app uses and whether its address bar shows (the
/// shell's profile popover and menu). Same validation as the API's PATCH.
pub(crate) fn update_shortcut_view(
    app: &tauri::AppHandle,
    id: &str,
    profile: Option<&str>,
    show_address_bar: Option<bool>,
) -> Result<dockpanda_core::Shortcut, String> {
    use tauri::Manager;
    let id = uuid::Uuid::parse_str(id).map_err(|e| e.to_string())?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let store = dockpanda_core::Store::new(root.join("state.json"));
    let mut state = store.load().map_err(|e| e.to_string())?;
    let shortcut = state
        .update_shortcut_view(id, profile, show_address_bar)
        .map_err(|e| e.to_string())?
        .clone();
    store.save(&state).map_err(|e| e.to_string())?;
    Ok(shortcut)
}

/// Loads the state, applies one change to an app's profile list and saves it. Shared by the
/// shell's add and remove commands, which use the same rules as the loopback API.
#[cfg(desktop)]
pub(crate) fn change_app_profiles(
    app: &tauri::AppHandle,
    id: &str,
    change: impl FnOnce(
        &mut dockpanda_core::PersistedState,
        uuid::Uuid,
    ) -> Result<dockpanda_core::Shortcut, dockpanda_core::DomainError>,
) -> Result<dockpanda_core::Shortcut, String> {
    use tauri::Manager;
    let id = uuid::Uuid::parse_str(id).map_err(|e| e.to_string())?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let store = dockpanda_core::Store::new(root.join("state.json"));
    let mut state = store.load().map_err(|e| e.to_string())?;
    let shortcut = change(&mut state, id).map_err(|e| e.to_string())?;
    store.save(&state).map_err(|e| e.to_string())?;
    Ok(shortcut)
}

fn open_link(app: &tauri::AppHandle, link: &dockpanda_core::OpenLink) -> Result<String, String> {
    #[cfg(desktop)]
    return desktop::open_link(app, link);
    #[cfg(mobile)]
    return mobile::open_link(app, link);
}

/// Reads a site's manifest, title and icon for the shell's Add server dialog.
/// The fetch blocks, so it runs on the blocking pool. Same function as the
/// loopback API's `POST /v1/apps/inspect`.
pub(crate) async fn inspect_site(url: String) -> Result<dockpanda_api::AppInspection, String> {
    tauri::async_runtime::spawn_blocking(move || dockpanda_api::inspect_app(&url))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

pub(crate) fn new_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

pub(crate) fn load_or_create_token(root: &std::path::Path) -> std::io::Result<String> {
    let path = root.join("api-token");
    if path.exists() {
        return std::fs::read_to_string(path).map(|value| value.trim().to_owned());
    }
    let token = new_token();
    save_token(root, &token)?;
    Ok(token)
}

pub(crate) fn save_token(root: &std::path::Path, token: &str) -> std::io::Result<()> {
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
