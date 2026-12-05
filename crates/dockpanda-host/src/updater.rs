//! In-app updates for the trusted shell (every platform). The shell asks
//! `check_update`, then `install_update`; the host never installs on its own.
//! What to download and how to verify it lives in `dockpanda_api::update` and
//! `dockpanda_core::update`; this file adds the cache folder, the events and
//! the per-OS last step (run the installer, replace the AppImage, open it).

use dockpanda_core::update::{check_due, validate_repo, Platform, UpdateInfo, DEFAULT_UPDATE_REPO};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{Emitter, Manager};

/// Repository the updater reads. `cargo xtask` sets `DOCKPANDA_UPDATE_REPO`
/// from `[update] repo` in `launcher.toml`; without it this is DockPanda's own.
/// The release page of this build's repository (the About panel's links).
pub(crate) fn repo_url() -> String {
    format!("https://github.com/{}", repo())
}

fn repo() -> &'static str {
    option_env!("DOCKPANDA_UPDATE_REPO")
        .filter(|repo| validate_repo(repo).is_ok())
        .unwrap_or(DEFAULT_UPDATE_REPO)
}

fn current_version() -> &'static str {
    env!("DOCKPANDA_VERSION")
}

fn platform() -> Option<Platform> {
    Platform::current(std::env::var_os("APPIMAGE").is_some())
}

/// What the shell remembers between the startup check and the user opening
/// the dialog, and whether an install is already running.
#[derive(Default)]
pub(crate) struct UpdateState {
    pending: Mutex<Option<UpdateInfo>>,
    installing: AtomicBool,
}

/// What happened after a verified installer was handed over.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[cfg_attr(mobile, allow(dead_code))]
#[serde(rename_all = "camelCase", tag = "action")]
pub(crate) enum InstallOutcome {
    /// The app is about to close: the installer runs, or the new AppImage starts.
    Restarting,
    /// The installer was opened and the user finishes it (macOS disk image,
    /// Linux .deb).
    InstallerOpened { path: String },
    /// This platform cannot install from inside the app (Android): the shell
    /// opens the release page and the user installs the APK from there.
    OpenPage { url: String },
}

fn unavailable() -> String {
    "Updates are not available on this platform".to_owned()
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn check_blocking() -> Result<UpdateInfo, String> {
    let platform = platform().ok_or_else(unavailable)?;
    dockpanda_api::update::check(
        &dockpanda_api::update::UreqSource::default(),
        repo(),
        current_version(),
        Some(platform),
    )
}

/// The newest release compared with the running version (never installs).
pub(crate) async fn check(app: tauri::AppHandle) -> Result<UpdateInfo, String> {
    let info = tauri::async_runtime::spawn_blocking(check_blocking)
        .await
        .map_err(|e| e.to_string())??;
    remember(&app, &info);
    Ok(info)
}

fn remember(app: &tauri::AppHandle, info: &UpdateInfo) {
    if let Some(state) = app.try_state::<UpdateState>() {
        if let Ok(mut pending) = state.pending.lock() {
            *pending = info.available.then(|| info.clone());
        }
    }
}

/// The update the startup check found, if any (the shell asks when it loads,
/// so a check that finished before the page did is not lost).
pub(crate) fn pending(app: &tauri::AppHandle) -> Option<UpdateInfo> {
    app.try_state::<UpdateState>()
        .and_then(|state| state.pending.lock().ok().and_then(|p| p.clone()))
}

fn last_check_file(app: &tauri::AppHandle) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|dir| dir.join("update-check"))
}

fn read_last_check(path: &Path) -> Option<u64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// Checks once a day, a few seconds after start, and tells the shell. It only
/// announces; installing always needs the user.
pub(crate) fn spawn_startup_check(app: &tauri::AppHandle) {
    if platform().is_none() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        std::thread::sleep(Duration::from_secs(5));
        let Some(file) = last_check_file(&app) else {
            return;
        };
        if !check_due(read_last_check(&file), now_secs()) {
            return;
        }
        let Ok(info) = check_blocking() else {
            // Offline or rate limited: try again on the next start.
            return;
        };
        let _ = std::fs::write(&file, now_secs().to_string());
        remember(&app, &info);
        if info.available {
            let _ = app.emit_to("main", "update-available", &info);
        }
    });
}

#[derive(Serialize, Clone, Copy)]
struct Progress {
    received: u64,
    total: u64,
}

/// Downloads, verifies and hands over the installer. `update-progress`
/// events carry `{received, total}`.
pub(crate) async fn install(
    app: tauri::AppHandle,
    reinstall: bool,
) -> Result<InstallOutcome, String> {
    let platform = platform().ok_or_else(unavailable)?;
    if platform == Platform::Android {
        // Opening an APK needs the system package installer, which this app
        // does not bundle a plugin for yet: hand the user the release page.
        return Ok(InstallOutcome::OpenPage {
            url: format!("https://github.com/{}/releases/latest", repo()),
        });
    }
    let state = app.state::<UpdateState>();
    if state.installing.swap(true, Ordering::SeqCst) {
        return Err("An update is already being installed".into());
    }
    let worker = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        install_blocking(&worker, platform, reinstall)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|result| result);
    state.installing.store(false, Ordering::SeqCst);
    result
}

fn install_blocking(
    app: &tauri::AppHandle,
    platform: Platform,
    reinstall: bool,
) -> Result<InstallOutcome, String> {
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join("update");
    let mut last_emit = Instant::now()
        .checked_sub(Duration::from_secs(1))
        .unwrap_or_else(Instant::now);
    let mut progress = |received, total| {
        if received == total || last_emit.elapsed() >= Duration::from_millis(100) {
            last_emit = Instant::now();
            let _ = app.emit_to("main", "update-progress", Progress { received, total });
        }
    };
    let source = dockpanda_api::update::UreqSource::default();
    let prepared = if reinstall {
        dockpanda_api::update::prepare_reinstall(
            &source,
            repo(),
            current_version(),
            platform,
            &dir,
            &mut progress,
        )?
    } else {
        dockpanda_api::update::prepare(
            &source,
            repo(),
            current_version(),
            platform,
            &dir,
            &mut progress,
        )?
    };
    hand_over(app, platform, &prepared.path)
}

#[cfg(desktop)]
fn hand_over(
    app: &tauri::AppHandle,
    platform: Platform,
    path: &Path,
) -> Result<InstallOutcome, String> {
    use std::process::Command;
    let opened = || InstallOutcome::InstallerOpened {
        path: path.display().to_string(),
    };
    let spawn = |command: &mut Command| {
        command
            .spawn()
            .map(|_child| ())
            .map_err(|e| format!("could not start the installer: {e}"))
    };
    match platform {
        Platform::Windows => {
            if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("msi"))
            {
                spawn(Command::new("msiexec").arg("/i").arg(path))?;
            } else {
                spawn(&mut Command::new(path))?;
            }
            app.exit(0);
            Ok(InstallOutcome::Restarting)
        }
        Platform::Macos => {
            spawn(Command::new("open").arg(path))?;
            Ok(opened())
        }
        Platform::LinuxDeb => {
            spawn(Command::new("xdg-open").arg(path))?;
            Ok(opened())
        }
        Platform::LinuxAppimage => {
            let current = std::env::var_os("APPIMAGE")
                .map(PathBuf::from)
                .ok_or("DockPanda was not started from an AppImage")?;
            replace_file(path, &current)?;
            // Start the new copy a moment later, so the single-instance lock
            // of this process is gone; the old AppImage's variables are dropped.
            spawn(
                Command::new("sh")
                    .args(["-c", "sleep 1; exec \"$0\""])
                    .arg(&current)
                    .env_remove("APPIMAGE")
                    .env_remove("APPDIR")
                    .env_remove("ARGV0")
                    .env_remove("OWD"),
            )?;
            app.exit(0);
            Ok(InstallOutcome::Restarting)
        }
        Platform::Android => Err(unavailable()),
    }
}

#[cfg(mobile)]
fn hand_over(
    _app: &tauri::AppHandle,
    _platform: Platform,
    _path: &Path,
) -> Result<InstallOutcome, String> {
    Err(unavailable())
}

/// Replaces `target` with `new` atomically: the file is copied next to the
/// target first (a rename across disks is not atomic), made executable, then
/// renamed over it. On Linux the running AppImage can be replaced this way.
#[cfg(desktop)]
fn replace_file(new: &Path, target: &Path) -> Result<(), String> {
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("the AppImage path is invalid")?;
    let staged = target.with_file_name(format!(".{name}.update"));
    let result = (|| -> std::io::Result<()> {
        std::fs::copy(new, &staged)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))?;
        }
        std::fs::rename(&staged, target)
    })();
    result.map_err(|e| {
        let _ = std::fs::remove_file(&staged);
        format!("could not replace {}: {e}", target.display())
    })
}
