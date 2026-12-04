#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|arg| arg == "--version" || arg == "-V") {
        println!("DockPanda {}", env!("DOCKPANDA_VERSION"));
        return;
    }
    tauri::Builder::default()
        .setup(|app| {
            use tauri::Manager;
            let root = app.path().app_data_dir()?;
            std::fs::create_dir_all(&root)?;
            let store = dockpanda_core::Store::new(root.join("state.json"));
            store.load()?;
            let api = dockpanda_api::ApiServer::new(load_or_create_token(&root)?);
            app.manage(api.clone());
            let opener = std::sync::Arc::new(AppWindowOpener::new(app.handle().clone()));
            tauri::async_runtime::spawn(async move {
                if let Err(error) = api.serve(19_340, store, opener).await {
                    eprintln!("DockPanda local API failed to start: {error}");
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_web_window,
            list_profiles,
            get_api_info,
            rotate_api_token
        ])
        .run(tauri::generate_context!())
        .expect("DockPanda failed to start");
}

#[tauri::command]
fn open_web_window(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    url: String,
    profile: Option<String>,
) -> Result<String, String> {
    ensure_trusted_shell(&window)?;
    open_profile_window(&app, &url, profile.as_deref())
}

fn open_profile_window(
    app: &tauri::AppHandle,
    url: &str,
    profile_name: Option<&str>,
    existing_label: Option<String>,
) -> Result<String, String> {
    use dockpanda_core::{validate_web_url, Store, DEFAULT_PROFILE_NAME};
    use tauri::Manager;
    let parsed = validate_web_url(url).map_err(|e| e.to_string())?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let store = Store::new(root.join("state.json"));
    let state = store.load().map_err(|e| e.to_string())?;
    let profile = state
        .resolve_profile(profile_name.or(Some(DEFAULT_PROFILE_NAME)))
        .map_err(|e| e.to_string())?;
    let profile_data_dir = root.join("profiles").join(profile.id.to_string());
    std::fs::create_dir_all(&profile_data_dir).map_err(|e| e.to_string())?;
    let id = existing_label.unwrap_or_else(|| format!("win-{}", uuid::Uuid::new_v4()));
    let label = id.clone();
    let title = format!("DockPanda — {}", profile.name);
    tauri::WebviewWindowBuilder::new(app, label.clone(), tauri::WebviewUrl::External(parsed))
        .title(title)
        .data_directory(profile_data_dir)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(label)
}

#[tauri::command]
fn list_profiles(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
) -> Result<Vec<dockpanda_core::Profile>, String> {
    use tauri::Manager;
    ensure_trusted_shell(&window)?;
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let state = dockpanda_core::Store::new(root.join("state.json"))
        .load()
        .map_err(|e| e.to_string())?;
    Ok(state.profiles.into_values().collect())
}

struct AppWindowOpener(tauri::AppHandle);
impl dockpanda_api::WindowOpener for AppWindowOpener {
    fn open(
        &self,
        url: &str,
        _profile_id: uuid::Uuid,
        profile_name: &str,
    ) -> Result<String, String> {
        self.run_on_ui(url.to_owned(), profile_name.to_owned(), None)
    }
}

#[derive(serde::Serialize)]
struct ApiInfo {
    endpoint: &'static str,
    token: String,
}

#[tauri::command]
fn get_api_info(
    api: tauri::State<'_, dockpanda_api::ApiServer>,
    window: tauri::WebviewWindow,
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
    window: tauri::WebviewWindow,
) -> Result<ApiInfo, String> {
    use tauri::Manager;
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

fn ensure_trusted_shell(window: &tauri::WebviewWindow) -> Result<(), String> {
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
