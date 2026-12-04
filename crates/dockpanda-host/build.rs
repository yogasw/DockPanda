fn main() {
    let version_path = std::path::Path::new("../../VERSION");
    let version =
        std::fs::read_to_string(version_path).expect("VERSION must exist at the workspace root");
    println!("cargo:rerun-if-changed={}", version_path.display());
    println!("cargo:rustc-env=DOCKPANDA_VERSION={}", version.trim());
    tauri_build::build()
}
