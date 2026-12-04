use std::path::Path;
use tauri::{Runtime, WebviewBuilder};
use uuid::Uuid;

/// Opt in to locally installed, unpacked MV3 packages for this profile.
pub fn configure<R: Runtime>(
    builder: WebviewBuilder<R>,
    root: &Path,
    profile: Uuid,
) -> Result<WebviewBuilder<R>, String> {
    #[cfg(target_os = "windows")]
    {
        let builder = builder.browser_extensions_enabled(true);
        let extensions = root.join("profile-extensions").join(profile.to_string());
        if !extensions.exists() {
            return Ok(builder);
        }
        for entry in std::fs::read_dir(&extensions).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            if !entry
                .file_type()
                .map_err(|error| error.to_string())?
                .is_dir()
            {
                return Err(format!(
                    "Expected an unpacked extension folder at {}",
                    entry.path().display()
                ));
            }
            let manifest = entry.path().join("manifest.json");
            let input = std::fs::read_to_string(&manifest)
                .map_err(|error| format!("Could not read {}: {error}", manifest.display()))?;
            let data: serde_json::Value = serde_json::from_str(&input).map_err(|error| {
                format!("Invalid extension manifest {}: {error}", manifest.display())
            })?;
            if data
                .get("manifest_version")
                .and_then(serde_json::Value::as_u64)
                != Some(3)
            {
                return Err(format!(
                    "Extension {} must use Manifest V3",
                    manifest.display()
                ));
            }
        }
        Ok(builder.extensions_path(extensions))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (root, profile);
        Ok(builder)
    }
}
