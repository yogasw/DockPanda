use serde::Deserialize;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

#[derive(Deserialize)]
struct Config {
    app: App,
    shell: Shell,
    #[serde(default)]
    update: Update,
}
#[derive(Deserialize, Default)]
struct Update {
    /// `owner/name` of the GitHub repository whose releases the in-app
    /// updater reads. Absent: DockPanda's own.
    repo: Option<String>,
}
#[derive(Deserialize)]
struct App {
    id: String,
    name: String,
    icon: Option<String>,
}
#[derive(Deserialize)]
struct Shell {
    assets_dir: PathBuf,
    start_url: Option<String>,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let mut config_path = None;
    let mut release = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" => config_path = args.next().map(PathBuf::from),
            "--release" => release = true,
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    match command.as_str() {
        "doctor" => doctor(),
        "dev" | "build" => {
            let path = config_path.ok_or_else(|| "pass --config <launcher.toml>".to_owned())?;
            let config = read_config(&path)?;
            validate_config(&config)?;
            println!(
                "{} configuration validated (app `{}` / `{}`)",
                command, config.app.name, config.app.id
            );
            if let Some(icon) = &config.app.icon {
                println!("icon: {icon}");
            }
            if let Some(url) = config
                .shell
                .start_url
                .as_deref()
                .filter(|value| !value.is_empty())
            {
                println!("configured start URL: {url}");
            }
            if command == "dev" {
                println!(
                    "default shell assets: {}",
                    config.shell.assets_dir.display()
                );
            }
            let root = env::current_dir().map_err(|e| e.to_string())?;
            let generated = write_tauri_config(&config, &root)?;
            let mut cargo = Command::new("cargo");
            cargo.args(["tauri", if command == "dev" { "dev" } else { "build" }]);
            cargo.arg("--config").arg(&generated);
            if release {
                cargo.arg("--release");
            }
            if let Some(repo) = &config.update.repo {
                cargo.env("DOCKPANDA_UPDATE_REPO", repo);
            }
            cargo.current_dir(root.join("crates/dockpanda-host"));
            let status = cargo.status().map_err(|e| format!("could not start cargo tauri: {e}; install tauri-cli with `cargo install tauri-cli --locked`"))?;
            if !status.success() {
                return Err("desktop build command failed".into());
            }
            Ok(())
        }
        _ => {
            Err("usage: cargo xtask <doctor|dev|build> [--config launcher.toml] [--release]".into())
        }
    }
}

fn read_config(path: &Path) -> Result<Config, String> {
    let input =
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    toml::from_str(&input).map_err(|e| format!("invalid launcher configuration: {e}"))
}

fn validate_config(config: &Config) -> Result<(), String> {
    if config.app.id.split('.').count() < 2
        || config
            .app
            .id
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
    {
        return Err(
            "app.id must be a reverse-domain identifier such as com.example.browser".into(),
        );
    }
    if config.app.name.trim().is_empty() {
        return Err("app.name must not be empty".into());
    }
    if let Some(repo) = &config.update.repo {
        dockpanda_core::update::validate_repo(repo)
            .map_err(|_| "update.repo must look like owner/name".to_owned())?;
    }
    let index = config.shell.assets_dir.join("index.html");
    if !index.is_file() {
        return Err(format!(
            "shell.assets_dir must contain index.html (missing {})",
            index.display()
        ));
    }
    if let Some(url) = config
        .shell
        .start_url
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        if !url.starts_with("https://") && !url.starts_with("http://") {
            return Err("shell.start_url must use HTTP or HTTPS".into());
        }
    }
    Ok(())
}

fn write_tauri_config(config: &Config, root: &Path) -> Result<PathBuf, String> {
    let assets = if config.shell.assets_dir.is_absolute() {
        config.shell.assets_dir.clone()
    } else {
        root.join(&config.shell.assets_dir)
    };
    let assets =
        fs::canonicalize(&assets).map_err(|e| format!("cannot resolve shell.assets_dir: {e}"))?;
    let mut generated = serde_json::json!({
        "productName": config.app.name,
        "identifier": config.app.id,
        "build": { "frontendDist": assets },
    });
    if let Some(url) = config
        .shell
        .start_url
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        generated["app"] = serde_json::json!({
            "windows": [{ "label": "main", "title": config.app.name, "url": url }]
        });
    }
    if let Some(icon) = &config.app.icon {
        let path = PathBuf::from(icon);
        let path = if path.is_absolute() {
            path
        } else {
            root.join(path)
        };
        let path = fs::canonicalize(&path).map_err(|e| format!("cannot resolve app.icon: {e}"))?;
        generated["bundle"] = serde_json::json!({ "icon": [path] });
    }
    let config_dir = root.join("target/xtask").join(&config.app.id);
    fs::create_dir_all(&config_dir)
        .map_err(|e| format!("cannot create generated config directory: {e}"))?;
    let path = config_dir.join("tauri.conf.json");
    fs::write(
        &path,
        serde_json::to_vec_pretty(&generated).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("cannot write generated Tauri config: {e}"))?;
    Ok(path)
}

fn doctor() -> Result<(), String> {
    println!("DockPanda doctor");
    for program in ["rustc", "cargo", "node", "npm"] {
        let result = Command::new(program).arg("--version").output();
        match result {
            Ok(out) if out.status.success() => {
                println!("{program}: {}", String::from_utf8_lossy(&out.stdout).trim())
            }
            _ => println!("{program}: not found"),
        }
    }
    if cfg!(target_os = "linux") {
        println!(
            "Linux desktop builds require GTK 3, WebKitGTK 4.1, and the Tauri system dependencies."
        );
    }
    if cfg!(target_os = "windows") {
        println!("Windows desktop builds use WebView2; the Edge WebView2 runtime is required to run the app.");
    }
    if cfg!(target_os = "macos") {
        println!("macOS desktop builds use WKWebView.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask lives in the repository")
            .to_path_buf()
    }

    fn check(path: &Path) -> Result<Config, String> {
        let mut config = read_config(path)?;
        // validate_config resolves assets_dir against the working directory.
        config.shell.assets_dir = repo_root().join(&config.shell.assets_dir);
        validate_config(&config)?;
        Ok(config)
    }

    #[test]
    fn wick_launcher_example_is_valid() {
        let config = check(&repo_root().join("examples/wick-launcher/launcher.toml")).unwrap();
        assert_eq!(config.app.id, "com.dockpanda.wick");
        assert_eq!(config.app.name, "Wick Desktop");
        assert!(config
            .shell
            .start_url
            .as_deref()
            .is_none_or(|url| url.is_empty()));
    }

    #[test]
    fn every_example_and_the_default_config_validate() {
        let root = repo_root();
        let mut paths = vec![root.join("launcher.toml")];
        for entry in fs::read_dir(root.join("examples")).unwrap() {
            let candidate = entry.unwrap().path().join("launcher.toml");
            if candidate.is_file() {
                paths.push(candidate);
            }
        }
        assert!(paths.len() >= 3);
        for path in paths {
            check(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        }
    }

    #[test]
    fn rejects_a_bad_app_id() {
        let config = Config {
            app: App {
                id: "nodots".into(),
                name: "X".into(),
                icon: None,
            },
            shell: Shell {
                assets_dir: repo_root().join("shells/default"),
                start_url: None,
            },
            update: Update::default(),
        };
        assert!(validate_config(&config).is_err());
    }

    #[test]
    fn update_repo_is_optional_and_must_be_owner_slash_name() {
        let toml = |repo: &str| {
            format!(
                "[app]\nid = \"com.example.app\"\nname = \"X\"\n[shell]\nassets_dir = \"shells/default\"\n{repo}"
            )
        };
        let check = |text: String| -> Result<(), String> {
            let mut config: Config = toml::from_str(&text).unwrap();
            config.shell.assets_dir = repo_root().join(&config.shell.assets_dir);
            validate_config(&config)
        };
        assert!(check(toml("")).is_ok());
        assert!(check(toml("[update]\nrepo = \"acme/launcher\"")).is_ok());
        for bad in ["acme", "acme/", "https://github.com/acme/x", "a/b/c"] {
            assert!(
                check(toml(&format!("[update]\nrepo = \"{bad}\""))).is_err(),
                "{bad}"
            );
        }
    }
}
