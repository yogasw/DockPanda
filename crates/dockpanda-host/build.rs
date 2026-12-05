fn main() {
    let version_path = std::path::Path::new("../../VERSION");
    let version =
        std::fs::read_to_string(version_path).expect("VERSION must exist at the workspace root");
    println!("cargo:rerun-if-changed={}", version_path.display());
    println!("cargo:rustc-env=DOCKPANDA_VERSION={}", version.trim());
    // Optional build info for the About panel; absent when git is unavailable.
    let commit = std::process::Command::new("git")
        .args(["rev-parse", "--short=9", "HEAD"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty());
    if let Some(commit) = commit {
        println!("cargo:rustc-env=DOCKPANDA_COMMIT={commit}");
    }
    let secs = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|value| value.parse::<i64>().ok())
        .or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()
                .and_then(|d| i64::try_from(d.as_secs()).ok())
        });
    if let Some(secs) = secs {
        // Civil date from days since 1970-01-01 (proleptic Gregorian).
        let z = secs.div_euclid(86_400) + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + i64::from(month <= 2);
        println!("cargo:rustc-env=DOCKPANDA_BUILD_DATE={year:04}-{month:02}-{day:02}");
    }
    tauri_build::build()
}
