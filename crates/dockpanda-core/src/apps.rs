//! The catalog of OS applications a connected app may launch.
//!
//! The catalog is scanned from well-known OS locations (Windows Start Menu
//! shortcuts and registered App Paths, macOS `.app` bundles, Linux `.desktop`
//! files). A launch request carries only a catalog id: the program to run is
//! looked up in the scanned catalog and never taken from the request, and it
//! is started without a shell, so nothing a caller sends can become a command
//! line or a path.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// How long a scan stays valid before the next listing scans again.
pub const CATALOG_TTL: Duration = Duration::from_secs(60);
/// Upper bound on catalog entries, so a pathological machine cannot flood a client.
pub const MAX_APPS: usize = 2000;
const MAX_DEPTH: usize = 3;
const MAX_NAME_CHARS: usize = 120;
const ID_PREFIX: &str = "app_";
const ID_HEX_LEN: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppKind {
    /// A Windows Start Menu `.lnk` shortcut.
    StartMenu,
    /// A program registered under the Windows App Paths registry key.
    AppPath,
    /// A macOS `.app` bundle.
    Bundle,
    /// A Linux `.desktop` entry.
    Desktop,
}

impl AppKind {
    fn tag(self) -> &'static str {
        match self {
            Self::StartMenu => "start-menu",
            Self::AppPath => "app-path",
            Self::Bundle => "bundle",
            Self::Desktop => "desktop",
        }
    }

    /// Windows paths compare case-insensitively.
    fn case_insensitive(self) -> bool {
        matches!(self, Self::StartMenu | Self::AppPath)
    }
}

/// What a client sees of one launchable app. It never carries a path or a
/// command line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    /// Stable for one source path (`app_` and 16 hex digits), so a client can remember it.
    pub id: String,
    pub name: String,
    /// A small PNG `data:` URL. Omitted when the scan has no icon.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub kind: AppKind,
}

/// A catalog entry: the public view plus what is needed to start it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    pub app: InstalledApp,
    pub source: PathBuf,
    /// Only for `.desktop` entries: the parsed command line.
    pub command: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AppsError {
    #[error("app id is not valid")]
    InvalidId,
    #[error("app was not found in the catalog")]
    NotFound,
    #[error("launching apps is not supported on this system")]
    Unsupported,
    #[error("the app could not be started: {0}")]
    Launch(String),
}

/// A stable id for an app source: the same path always gives the same id.
pub fn app_id(kind: AppKind, path: &str) -> String {
    let mut normalized = path.replace('\\', "/");
    if kind.case_insensitive() {
        normalized = normalized.to_lowercase();
    }
    let digest = Sha256::digest(format!("{}\n{normalized}", kind.tag()).as_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("{ID_PREFIX}{}", &hex[..ID_HEX_LEN])
}

/// True for the exact shape [`app_id`] produces. Checked before any lookup.
pub fn is_valid_app_id(id: &str) -> bool {
    id.strip_prefix(ID_PREFIX).is_some_and(|hex| {
        hex.len() == ID_HEX_LEN
            && hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

fn clean_name(raw: &str) -> Option<String> {
    let name: String = raw.chars().filter(|c| !c.is_control()).collect();
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    Some(name.chars().take(MAX_NAME_CHARS).collect())
}

/// The display name of a file-based app: its file name without the extension
/// (`Notepad++.lnk` becomes `Notepad++`).
pub fn name_from_file(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_str()?;
    if stem.starts_with('.') {
        return None;
    }
    clean_name(stem)
}

/// The parts of a `.desktop` file a launcher needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopEntry {
    pub name: String,
    /// The `Exec` line, still carrying its field codes.
    pub exec: String,
}

/// Reads a `.desktop` file. Entries that are not applications, are hidden, ask
/// for a terminal or have no command yield `None`.
pub fn parse_desktop(contents: &str) -> Option<DesktopEntry> {
    let mut in_entry = false;
    let (mut name, mut exec, mut kind) = (None, None, None);
    let mut skip = false;
    for line in contents.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        match key {
            "Name" => name = Some(value.to_owned()),
            "Exec" => exec = Some(value.to_owned()),
            "Type" => kind = Some(value.to_owned()),
            "NoDisplay" | "Hidden" | "Terminal" if value.eq_ignore_ascii_case("true") => {
                skip = true
            }
            _ => {}
        }
    }
    if skip || kind.as_deref() != Some("Application") {
        return None;
    }
    let exec = exec.filter(|e| !e.is_empty())?;
    Some(DesktopEntry {
        name: clean_name(&name?)?,
        exec,
    })
}

/// Splits a `.desktop` `Exec` value into program and arguments (quotes and
/// backslash escapes per the Desktop Entry spec) and drops the field codes
/// (`%f`, `%U`, ...) that stand for files or URLs, since nothing is passed.
/// `%%` becomes a literal percent sign.
pub fn parse_exec(exec: &str) -> Option<Vec<String>> {
    let mut args: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut has_token = false;
    let mut quoted = false;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                has_token = true;
            }
            '\\' if quoted => match chars.next() {
                Some(next @ ('"' | '`' | '$' | '\\')) => current.push(next),
                Some(next) => {
                    current.push('\\');
                    current.push(next);
                }
                None => current.push('\\'),
            },
            '%' => match chars.next() {
                Some('%') => {
                    current.push('%');
                    has_token = true;
                }
                Some(
                    'f' | 'F' | 'u' | 'U' | 'i' | 'c' | 'k' | 'd' | 'D' | 'n' | 'N' | 'v' | 'm',
                ) => {}
                _ => return None,
            },
            c if c.is_whitespace() && !quoted => {
                if has_token {
                    args.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            c => {
                current.push(c);
                has_token = true;
            }
        }
    }
    if quoted {
        return None;
    }
    if has_token {
        args.push(current);
    }
    let program = args.first()?;
    if program.is_empty() || program.chars().any(char::is_control) {
        return None;
    }
    Some(args)
}

/// Reads the output of `reg query "<App Paths key>" /s /ve` into
/// `(display name, executable path)` pairs. Values are expanded by Windows
/// only when they are plain paths, so entries that still hold `%VARS%` or that
/// are not an `.exe` are dropped.
pub fn parse_reg_app_paths(output: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut key: Option<String> = None;
    for line in output.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if !line.starts_with(char::is_whitespace) {
            key = Some(line.trim().to_owned());
            continue;
        }
        let Some(key) = key.as_deref() else { continue };
        let line = line.trim();
        let Some(rest) = line.strip_prefix("(Default)") else {
            continue;
        };
        let Some((_, value)) = rest.trim().split_once("REG_SZ") else {
            continue;
        };
        let exe = value.trim().trim_matches('"');
        if !exe.to_lowercase().ends_with(".exe") || exe.contains('%') {
            continue;
        }
        let leaf = key.rsplit('\\').next().unwrap_or(key);
        let stem = leaf
            .strip_suffix(".exe")
            .or_else(|| leaf.strip_suffix(".EXE"))
            .unwrap_or(leaf);
        if let Some(name) = clean_name(stem) {
            found.push((name, exe.to_owned()));
        }
    }
    found
}

/// Names that only clutter a launcher: uninstallers, help pages and the like.
fn is_noise(name: &str) -> bool {
    let lower = name.to_lowercase();
    [
        "uninstall",
        "readme",
        "release notes",
        "license",
        "documentation",
    ]
    .iter()
    .any(|word| lower.contains(word))
}

/// Cleans a scanned list: drops noise, keeps one entry per display name (the
/// first seen wins, so earlier scan roots take priority), sorts by name and
/// bounds the size.
pub fn filter_catalog(entries: Vec<CatalogEntry>) -> Vec<CatalogEntry> {
    let mut seen = std::collections::HashSet::new();
    let mut kept: Vec<CatalogEntry> = entries
        .into_iter()
        .filter(|e| !is_noise(&e.app.name) && seen.insert(e.app.name.to_lowercase()))
        .collect();
    kept.sort_by(|a, b| {
        a.app
            .name
            .to_lowercase()
            .cmp(&b.app.name.to_lowercase())
            .then_with(|| a.app.id.cmp(&b.app.id))
    });
    kept.truncate(MAX_APPS);
    kept
}

/// Finds the entry for a client-supplied id. The id is validated first, then
/// matched exactly against the scanned catalog.
pub fn find_entry<'a>(
    entries: &'a [CatalogEntry],
    id: &str,
) -> Result<&'a CatalogEntry, AppsError> {
    if !is_valid_app_id(id) {
        return Err(AppsError::InvalidId);
    }
    entries
        .iter()
        .find(|e| e.app.id == id)
        .ok_or(AppsError::NotFound)
}

/// What to run for an entry: a program and its arguments, never a shell line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchCommand {
    pub program: String,
    pub args: Vec<String>,
}

pub fn launch_command(entry: &CatalogEntry) -> Result<LaunchCommand, AppsError> {
    let source = entry.source.to_string_lossy().into_owned();
    match entry.app.kind {
        // The shell opens the shortcut the way a double click would.
        AppKind::StartMenu => Ok(LaunchCommand {
            program: "explorer.exe".into(),
            args: vec![source],
        }),
        AppKind::AppPath => Ok(LaunchCommand {
            program: source,
            args: Vec::new(),
        }),
        AppKind::Bundle => Ok(LaunchCommand {
            program: "open".into(),
            args: vec![source],
        }),
        AppKind::Desktop => {
            let mut parts = entry.command.iter().cloned();
            let program = parts.next().ok_or(AppsError::Unsupported)?;
            Ok(LaunchCommand {
                program,
                args: parts.collect(),
            })
        }
    }
}

/// Starts the app and returns at once; the child is reaped in the background.
pub fn launch(entry: &CatalogEntry) -> Result<(), AppsError> {
    let command = launch_command(entry)?;
    let mut process = std::process::Command::new(&command.program);
    process
        .args(&command.args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let mut child = process
        .spawn()
        .map_err(|e| AppsError::Launch(e.kind().to_string()))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Collects files with `extension` under `root`, at most [`MAX_DEPTH`] levels
/// deep. Symlinks are never followed. With `descend_into_matches` false a
/// matching directory (a `.app` bundle) is a result, not a place to look in.
fn collect_files(root: &Path, extension: &str, want_dirs: bool) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: usize, extension: &str, want_dirs: bool, out: &mut Vec<PathBuf>) {
        let Ok(read) = std::fs::read_dir(dir) else {
            return;
        };
        let mut children: Vec<_> = read.flatten().collect();
        children.sort_by_key(|c| c.file_name());
        for child in children {
            let Ok(kind) = child.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            let path = child.path();
            let matches = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case(extension));
            if matches && (kind.is_dir() == want_dirs) {
                out.push(path);
            } else if kind.is_dir() && depth < MAX_DEPTH {
                walk(&path, depth + 1, extension, want_dirs, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, 1, extension, want_dirs, &mut out);
    out
}

/// Entries for every `.lnk` shortcut under the given Start Menu folders.
pub fn scan_start_menu(roots: &[PathBuf]) -> Vec<CatalogEntry> {
    roots
        .iter()
        .flat_map(|root| collect_files(root, "lnk", false))
        .filter_map(|path| file_entry(AppKind::StartMenu, path))
        .collect()
}

/// Entries for every `.app` bundle under the given folders.
pub fn scan_bundles(roots: &[PathBuf]) -> Vec<CatalogEntry> {
    roots
        .iter()
        .flat_map(|root| collect_files(root, "app", true))
        .filter_map(|path| file_entry(AppKind::Bundle, path))
        .collect()
}

/// Entries for every launchable `.desktop` file under the given folders.
pub fn scan_desktop_files(roots: &[PathBuf]) -> Vec<CatalogEntry> {
    roots
        .iter()
        .flat_map(|root| collect_files(root, "desktop", false))
        .filter_map(|path| {
            let contents = std::fs::read_to_string(&path).ok()?;
            let entry = parse_desktop(&contents)?;
            let command = parse_exec(&entry.exec)?;
            let source = path.to_string_lossy().into_owned();
            Some(CatalogEntry {
                app: InstalledApp {
                    id: app_id(AppKind::Desktop, &source),
                    name: entry.name,
                    icon: None,
                    kind: AppKind::Desktop,
                },
                source: path,
                command,
            })
        })
        .collect()
}

/// Entries for registered programs whose executable exists.
pub fn app_path_entries(pairs: Vec<(String, String)>) -> Vec<CatalogEntry> {
    pairs
        .into_iter()
        .filter(|(_, exe)| Path::new(exe).is_file())
        .map(|(name, exe)| CatalogEntry {
            app: InstalledApp {
                id: app_id(AppKind::AppPath, &exe),
                name,
                icon: None,
                kind: AppKind::AppPath,
            },
            source: PathBuf::from(exe),
            command: Vec::new(),
        })
        .collect()
}

fn file_entry(kind: AppKind, path: PathBuf) -> Option<CatalogEntry> {
    let source = path.to_string_lossy().into_owned();
    Some(CatalogEntry {
        app: InstalledApp {
            id: app_id(kind, &source),
            name: name_from_file(&path)?,
            icon: None,
            kind,
        },
        source: path,
        command: Vec::new(),
    })
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// Reads the registered App Paths of one registry hive (Windows only; empty elsewhere).
fn registry_app_paths() -> Vec<(String, String)> {
    if !cfg!(windows) {
        return Vec::new();
    }
    let mut pairs = Vec::new();
    for hive in ["HKLM", "HKCU"] {
        let key = format!(r"{hive}\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths");
        let Ok(output) = std::process::Command::new("reg")
            .args(["query", &key, "/s", "/ve"])
            .output()
        else {
            continue;
        };
        pairs.extend(parse_reg_app_paths(&String::from_utf8_lossy(
            &output.stdout,
        )));
    }
    pairs
}

/// Scans this machine. Start Menu shortcuts come first so they win a name clash with App Paths.
pub fn scan_system() -> Vec<CatalogEntry> {
    let mut entries = Vec::new();
    if cfg!(windows) {
        let roots: Vec<PathBuf> = ["ProgramData", "APPDATA"]
            .iter()
            .filter_map(|v| env_dir(v))
            .map(|p| p.join(r"Microsoft\Windows\Start Menu\Programs"))
            .collect();
        entries.extend(scan_start_menu(&roots));
        entries.extend(app_path_entries(registry_app_paths()));
    } else if cfg!(target_os = "macos") {
        let mut roots = vec![
            PathBuf::from("/Applications"),
            PathBuf::from("/System/Applications"),
        ];
        roots.extend(env_dir("HOME").map(|h| h.join("Applications")));
        entries.extend(scan_bundles(&roots));
    } else if cfg!(target_os = "linux") {
        let mut roots: Vec<PathBuf> = [
            "/usr/share/applications",
            "/usr/local/share/applications",
            "/var/lib/flatpak/exports/share/applications",
            "/var/lib/snapd/desktop/applications",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        if let Some(home) = env_dir("HOME") {
            roots.push(home.join(".local/share/applications"));
            roots.push(home.join(".local/share/flatpak/exports/share/applications"));
        }
        entries.extend(scan_desktop_files(&roots));
    }
    filter_catalog(entries)
}

/// True on systems that have a scanner.
pub fn is_supported() -> bool {
    cfg!(any(windows, target_os = "macos", target_os = "linux"))
}

/// A scanned catalog kept for [`CATALOG_TTL`], so repeated listings and
/// launches do not rescan the disk.
pub struct AppCatalog {
    scan: fn() -> Vec<CatalogEntry>,
    ttl: Duration,
    cached: Mutex<Option<(Instant, Arc<Vec<CatalogEntry>>)>>,
}

impl Default for AppCatalog {
    fn default() -> Self {
        Self::new(scan_system, CATALOG_TTL)
    }
}

impl AppCatalog {
    pub fn new(scan: fn() -> Vec<CatalogEntry>, ttl: Duration) -> Self {
        Self {
            scan,
            ttl,
            cached: Mutex::new(None),
        }
    }

    pub fn entries(&self) -> Arc<Vec<CatalogEntry>> {
        let mut cached = self.cached.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, entries)) = cached.as_ref() {
            if at.elapsed() < self.ttl {
                return entries.clone();
            }
        }
        let entries = Arc::new((self.scan)());
        *cached = Some((Instant::now(), entries.clone()));
        entries
    }

    pub fn list(&self) -> Vec<InstalledApp> {
        self.entries().iter().map(|e| e.app.clone()).collect()
    }

    /// Launches an app by catalog id and returns its public view.
    pub fn launch(&self, id: &str) -> Result<InstalledApp, AppsError> {
        let entries = self.entries();
        let entry = find_entry(&entries, id)?;
        launch(entry)?;
        Ok(entry.app.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: AppKind, name: &str, path: &str) -> CatalogEntry {
        CatalogEntry {
            app: InstalledApp {
                id: app_id(kind, path),
                name: name.into(),
                icon: None,
                kind,
            },
            source: PathBuf::from(path),
            command: Vec::new(),
        }
    }

    #[test]
    fn ids_are_stable_and_shaped() {
        let a = app_id(AppKind::Desktop, "/usr/share/applications/a.desktop");
        assert_eq!(
            a,
            app_id(AppKind::Desktop, "/usr/share/applications/a.desktop")
        );
        assert_ne!(
            a,
            app_id(AppKind::Desktop, "/usr/share/applications/b.desktop")
        );
        assert_ne!(
            a,
            app_id(AppKind::Bundle, "/usr/share/applications/a.desktop")
        );
        assert!(is_valid_app_id(&a));
        assert_eq!(a.len(), 4 + 16);
    }

    #[test]
    fn windows_ids_ignore_case_and_slash_style() {
        assert_eq!(
            app_id(AppKind::StartMenu, r"C:\Menu\Notepad.lnk"),
            app_id(AppKind::StartMenu, "c:/menu/notepad.lnk")
        );
        assert_ne!(
            app_id(AppKind::Desktop, "/A.desktop"),
            app_id(AppKind::Desktop, "/a.desktop")
        );
    }

    #[test]
    fn invalid_ids_are_rejected_before_lookup() {
        for bad in [
            "",
            "app_",
            "app_ZZZZZZZZZZZZZZZZ",
            "app_0123456789abcde",
            "app_0123456789abcdef0",
            "APP_0123456789abcdef",
            "../../etc/passwd",
            "C:\\Windows\\notepad.exe",
            "app_0123456789abcdef; rm -rf /",
            "app_0123456789abcdef\n",
        ] {
            assert!(!is_valid_app_id(bad), "{bad:?}");
            assert_eq!(find_entry(&[], bad), Err(AppsError::InvalidId));
        }
        assert_eq!(
            find_entry(&[], "app_0123456789abcdef"),
            Err(AppsError::NotFound)
        );
    }

    #[test]
    fn find_entry_matches_only_scanned_ids() {
        let known = entry(AppKind::Bundle, "Notes", "/Applications/Notes.app");
        let id = known.app.id.clone();
        let list = vec![known];
        assert_eq!(find_entry(&list, &id).unwrap().app.name, "Notes");
        assert_eq!(
            find_entry(&list, &app_id(AppKind::Bundle, "/Applications/Other.app")),
            Err(AppsError::NotFound)
        );
    }

    #[test]
    fn names_come_from_file_stems() {
        assert_eq!(
            name_from_file(Path::new("/m/Notepad++.lnk")).as_deref(),
            Some("Notepad++")
        );
        assert_eq!(
            name_from_file(Path::new("/Applications/Safari.app")).as_deref(),
            Some("Safari")
        );
        assert_eq!(name_from_file(Path::new("/m/.lnk")), None);
    }

    #[test]
    fn desktop_files_keep_only_launchable_applications() {
        let ok = "# comment\n[Desktop Entry]\nType=Application\nName=Editor\nName[de]=Bearbeiter\nExec=editor %U\n[Desktop Action new]\nName=New\nExec=editor --new\n";
        let parsed = parse_desktop(ok).unwrap();
        assert_eq!(parsed.name, "Editor");
        assert_eq!(parsed.exec, "editor %U");
        for bad in [
            "[Desktop Entry]\nType=Application\nName=X\nExec=x\nNoDisplay=true\n",
            "[Desktop Entry]\nType=Application\nName=X\nExec=x\nHidden=true\n",
            "[Desktop Entry]\nType=Application\nName=X\nExec=x\nTerminal=true\n",
            "[Desktop Entry]\nType=Link\nName=X\nURL=https://example.com\n",
            "[Desktop Entry]\nType=Application\nName=X\n",
            "[Desktop Entry]\nType=Application\nExec=x\n",
            "[Other]\nType=Application\nName=X\nExec=x\n",
        ] {
            assert_eq!(parse_desktop(bad), None, "{bad:?}");
        }
        // Keys of a later group never leak into the main entry.
        let tricky = "[Desktop Entry]\nType=Application\nName=X\nExec=x\n[Desktop Action a]\nNoDisplay=true\n";
        assert!(parse_desktop(tricky).is_some());
    }

    #[test]
    fn exec_lines_split_without_a_shell() {
        let split = |s| parse_exec(s);
        assert_eq!(split("editor %U"), Some(vec!["editor".into()]));
        assert_eq!(
            split(r#"/opt/My App/run --flag "two words" %f"#),
            Some(vec![
                "/opt/My".into(),
                "App/run".into(),
                "--flag".into(),
                "two words".into()
            ])
        );
        assert_eq!(
            split(r#""/opt/My App/run" --name=%% -x"#),
            Some(vec![
                "/opt/My App/run".into(),
                "--name=%".into(),
                "-x".into()
            ])
        );
        assert_eq!(
            split(r#"sh -c "echo \"hi\"""#),
            Some(vec!["sh".into(), "-c".into(), r#"echo "hi""#.into()])
        );
        // Shell syntax stays literal text: nothing interprets it.
        assert_eq!(
            split("app; rm -rf /"),
            Some(vec!["app;".into(), "rm".into(), "-rf".into(), "/".into()])
        );
        assert_eq!(split(""), None);
        assert_eq!(split("   "), None);
        assert_eq!(split(r#""unterminated"#), None);
        assert_eq!(split("app %z"), None);
        assert_eq!(split("app %"), None);
    }

    #[test]
    fn reg_output_yields_plain_executable_paths() {
        let output = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\notepad++.exe\r\n    (Default)    REG_SZ    C:\\Program Files\\Notepad++\\notepad++.exe\r\n\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\vars.exe\r\n    (Default)    REG_EXPAND_SZ    %ProgramFiles%\\x\\vars.exe\r\n\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\quoted.exe\r\n    (Default)    REG_SZ    \"C:\\Tools\\quoted.exe\"\r\n\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\script.cmd\r\n    (Default)    REG_SZ    C:\\Tools\\script.cmd\r\n";
        assert_eq!(
            parse_reg_app_paths(output),
            vec![
                (
                    "notepad++".to_owned(),
                    r"C:\Program Files\Notepad++\notepad++.exe".to_owned()
                ),
                ("quoted".to_owned(), r"C:\Tools\quoted.exe".to_owned()),
            ]
        );
        assert!(parse_reg_app_paths("").is_empty());
    }

    #[test]
    fn filter_drops_noise_dedupes_and_sorts() {
        let list = vec![
            entry(AppKind::StartMenu, "Zed", "/m/Zed.lnk"),
            entry(AppKind::StartMenu, "Uninstall Zed", "/m/u.lnk"),
            entry(AppKind::StartMenu, "alpha", "/m/alpha.lnk"),
            entry(AppKind::AppPath, "ALPHA", "/x/alpha.exe"),
            entry(AppKind::StartMenu, "Beta Readme", "/m/r.lnk"),
        ];
        let names: Vec<_> = filter_catalog(list)
            .into_iter()
            .map(|e| e.app.name)
            .collect();
        assert_eq!(names, ["alpha", "Zed"]);
    }

    #[test]
    fn launch_commands_never_use_a_shell_or_the_request() {
        let lnk = entry(AppKind::StartMenu, "A", r"C:\Menu\A.lnk");
        assert_eq!(
            launch_command(&lnk).unwrap(),
            LaunchCommand {
                program: "explorer.exe".into(),
                args: vec![r"C:\Menu\A.lnk".into()]
            }
        );
        let exe = entry(AppKind::AppPath, "A", r"C:\Tools\a.exe");
        assert_eq!(
            launch_command(&exe).unwrap(),
            LaunchCommand {
                program: r"C:\Tools\a.exe".into(),
                args: vec![]
            }
        );
        let bundle = entry(AppKind::Bundle, "A", "/Applications/A.app");
        assert_eq!(
            launch_command(&bundle).unwrap(),
            LaunchCommand {
                program: "open".into(),
                args: vec!["/Applications/A.app".into()]
            }
        );
        let mut desktop = entry(AppKind::Desktop, "A", "/usr/share/applications/a.desktop");
        desktop.command = vec!["a".into(), "--x".into()];
        assert_eq!(
            launch_command(&desktop).unwrap(),
            LaunchCommand {
                program: "a".into(),
                args: vec!["--x".into()]
            }
        );
        desktop.command.clear();
        assert_eq!(launch_command(&desktop), Err(AppsError::Unsupported));
    }

    #[test]
    fn scans_walk_folders_without_following_links() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(
            root.join("a.desktop"),
            "[Desktop Entry]\nType=Application\nName=Alpha\nExec=alpha %U\n",
        )
        .unwrap();
        std::fs::write(
            root.join("sub/b.desktop"),
            "[Desktop Entry]\nType=Application\nName=Beta\nExec=\"/opt/b b/run\"\n",
        )
        .unwrap();
        std::fs::write(root.join("sub/skip.txt"), "x").unwrap();
        std::fs::write(
            root.join("hidden.desktop"),
            "[Desktop Entry]\nType=Application\nName=H\nExec=h\nNoDisplay=true\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            let outside = tempfile::tempdir().unwrap();
            std::fs::write(
                outside.path().join("c.desktop"),
                "[Desktop Entry]\nType=Application\nName=Linked\nExec=c\n",
            )
            .unwrap();
            std::os::unix::fs::symlink(outside.path(), root.join("link")).unwrap();
        }
        let list = filter_catalog(scan_desktop_files(&[root.to_path_buf()]));
        let names: Vec<_> = list.iter().map(|e| e.app.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "Beta"]);
        assert_eq!(list[1].command, vec!["/opt/b b/run".to_owned()]);

        std::fs::create_dir_all(root.join("Utilities/Tool.app/Contents/Inner.app")).unwrap();
        std::fs::create_dir_all(root.join("Notes.app")).unwrap();
        let bundles = filter_catalog(scan_bundles(&[root.to_path_buf()]));
        let names: Vec<_> = bundles.iter().map(|e| e.app.name.as_str()).collect();
        assert_eq!(names, ["Notes", "Tool"]);

        std::fs::write(root.join("Pad.LNK"), "").unwrap();
        let menu = scan_start_menu(&[root.to_path_buf()]);
        assert_eq!(menu.len(), 1);
        assert_eq!(menu[0].app.name, "Pad");
    }

    #[test]
    fn the_catalog_scans_once_per_ttl_and_launches_only_known_ids() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static SCANS: AtomicUsize = AtomicUsize::new(0);
        fn scan() -> Vec<CatalogEntry> {
            SCANS.fetch_add(1, Ordering::SeqCst);
            vec![entry(
                AppKind::Desktop,
                "Fake",
                "/usr/share/applications/fake.desktop",
            )]
        }
        let catalog = AppCatalog::new(scan, Duration::from_secs(3600));
        assert_eq!(catalog.list().len(), 1);
        assert_eq!(catalog.list().len(), 1);
        assert_eq!(SCANS.load(Ordering::SeqCst), 1);
        assert_eq!(catalog.launch("nope"), Err(AppsError::InvalidId));
        assert_eq!(
            catalog.launch("app_0123456789abcdef"),
            Err(AppsError::NotFound)
        );
        let json = serde_json::to_value(&catalog.list()[0]).unwrap();
        assert_eq!(json["kind"], "desktop");
        assert!(json.get("icon").is_none());
        assert!(json.get("source").is_none() && json.get("path").is_none());

        let expired = AppCatalog::new(scan, Duration::ZERO);
        expired.list();
        expired.list();
        assert_eq!(SCANS.load(Ordering::SeqCst), 3);
    }
}
