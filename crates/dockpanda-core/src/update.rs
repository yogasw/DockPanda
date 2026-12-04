//! In-app updates, as pure functions: no network and no file access. The
//! host fetches the GitHub release JSON and the files; this module decides
//! whether an update exists, which asset fits the running platform, and
//! whether downloaded bytes match the release's checksum file.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use url::Url;

/// Repository checked for releases unless a build overrides it
/// (`[update] repo` in `launcher.toml`).
pub const DEFAULT_UPDATE_REPO: &str = "yogasw/DockPanda";
/// The automatic check runs at most once per this many seconds.
pub const CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;
/// Release notes are cut to this many characters for the dialog.
pub const MAX_NOTES_CHARS: usize = 1500;
/// Upper bound on a downloaded installer (refuses a runaway download).
pub const MAX_DOWNLOAD_BYTES: u64 = 600 * 1024 * 1024;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum UpdateError {
    #[error("version must look like 1.2.3")]
    InvalidVersion,
    #[error("update repository must look like owner/name")]
    InvalidRepo,
    #[error("this release has no installer for this platform")]
    NoAsset,
    #[error("this release has no checksum file for this platform")]
    NoChecksumFile,
    #[error("the checksum file does not list the installer")]
    NoChecksumEntry,
    #[error("the downloaded file does not match its checksum")]
    ChecksumMismatch,
    #[error("download address is not a GitHub HTTPS address")]
    UntrustedUrl,
}

/// `major.minor.patch`. Pre-release and build suffixes are not accepted:
/// DockPanda releases are plain versions, and a tag that is not one is ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    /// Parses `1.2.3` or `v1.2.3` (a release tag). Whitespace around it is ignored.
    pub fn parse(raw: &str) -> Result<Self, UpdateError> {
        let raw = raw.trim();
        let raw = raw.strip_prefix('v').unwrap_or(raw);
        let mut parts = raw.split('.');
        let mut next = || -> Result<u64, UpdateError> {
            let part = parts.next().ok_or(UpdateError::InvalidVersion)?;
            if part.is_empty()
                || !part.bytes().all(|b| b.is_ascii_digit())
                || (part.len() > 1 && part.starts_with('0'))
            {
                return Err(UpdateError::InvalidVersion);
            }
            part.parse().map_err(|_| UpdateError::InvalidVersion)
        };
        let version = Self {
            major: next()?,
            minor: next()?,
            patch: next()?,
        };
        if parts.next().is_some() {
            return Err(UpdateError::InvalidVersion);
        }
        Ok(version)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Checks `owner/name` (letters, digits, `-`, `_`, `.`) and returns it.
pub fn validate_repo(repo: &str) -> Result<&str, UpdateError> {
    let ok = |part: &str| {
        !part.is_empty()
            && part.len() <= 100
            && part != "."
            && part != ".."
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    match repo.split_once('/') {
        Some((owner, name)) if ok(owner) && ok(name) => Ok(repo),
        _ => Err(UpdateError::InvalidRepo),
    }
}

/// Address of the latest-release JSON for a repository.
pub fn latest_release_url(repo: &str) -> Result<String, UpdateError> {
    Ok(format!(
        "https://api.github.com/repos/{}/releases/latest",
        validate_repo(repo)?
    ))
}

/// Address of one release's JSON by tag name (used to reinstall the running
/// version). The tag may only hold letters, digits and `. - _ +`.
pub fn release_by_tag_url(repo: &str, tag: &str) -> Result<String, UpdateError> {
    if tag.is_empty()
        || tag.len() > 64
        || !tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
    {
        return Err(UpdateError::InvalidRepo);
    }
    Ok(format!(
        "https://api.github.com/repos/{}/releases/tags/{tag}",
        validate_repo(repo)?
    ))
}

/// Whether the automatic check is due: never run, or at least a day ago (or the
/// clock went backwards, which counts as due so a wrong clock cannot stop it).
pub fn check_due(last_checked: Option<u64>, now: u64) -> bool {
    match last_checked {
        None => true,
        Some(last) => now < last || now - last >= CHECK_INTERVAL_SECS,
    }
}

/// The installer kinds DockPanda publishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Platform {
    Windows,
    Macos,
    LinuxDeb,
    LinuxAppimage,
    Android,
}

impl Platform {
    /// The platform this binary runs on. On Linux, `appimage` says whether
    /// the app was started from an AppImage (the `APPIMAGE` variable is set).
    /// iOS has no installer and returns `None`.
    pub fn current(appimage: bool) -> Option<Self> {
        if cfg!(target_os = "windows") {
            Some(Self::Windows)
        } else if cfg!(target_os = "macos") {
            Some(Self::Macos)
        } else if cfg!(target_os = "android") {
            Some(Self::Android)
        } else if cfg!(target_os = "linux") {
            Some(if appimage {
                Self::LinuxAppimage
            } else {
                Self::LinuxDeb
            })
        } else {
            None
        }
    }

    /// Name of the checksum file the release publishes for this platform.
    pub fn checksum_file(self) -> &'static str {
        match self {
            Self::Windows => "SHA256SUMS-windows",
            Self::Macos => "SHA256SUMS-macos",
            Self::LinuxDeb | Self::LinuxAppimage => "SHA256SUMS-linux",
            Self::Android => "SHA256SUMS-android",
        }
    }

    /// File-name endings to look for, most preferred first.
    fn suffixes(self) -> &'static [&'static str] {
        match self {
            Self::Windows => &["_x64-setup.exe", ".msi"],
            Self::Macos => &["_aarch64.dmg"],
            Self::LinuxDeb => &["_amd64.deb"],
            Self::LinuxAppimage => &["_amd64.AppImage"],
            Self::Android => &[".apk"],
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
}

/// The parts of GitHub's release JSON the updater reads.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub html_url: Option<String>,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

/// What the check found, ready for the shell's dialog.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub available: bool,
    pub notes: String,
    pub asset_name: Option<String>,
    pub size: Option<u64>,
    pub release_url: Option<String>,
}

/// The files to download for one platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdatePlan {
    pub installer: ReleaseAsset,
    pub checksums: ReleaseAsset,
}

/// Picks the installer and its checksum file. The installer is chosen by its
/// file-name ending, trying the preferred ending first.
pub fn pick_assets(release: &Release, platform: Platform) -> Result<UpdatePlan, UpdateError> {
    let installer = platform
        .suffixes()
        .iter()
        .find_map(|suffix| {
            release
                .assets
                .iter()
                .find(|asset| asset.name.ends_with(suffix))
        })
        .ok_or(UpdateError::NoAsset)?;
    let checksums = release
        .assets
        .iter()
        .find(|asset| asset.name == platform.checksum_file())
        .ok_or(UpdateError::NoChecksumFile)?;
    for asset in [installer, checksums] {
        trusted_download_url(&asset.browser_download_url)?;
    }
    Ok(UpdatePlan {
        installer: installer.clone(),
        checksums: checksums.clone(),
    })
}

/// Downloads must be HTTPS and come from GitHub (release assets redirect to a
/// `githubusercontent.com` host).
pub fn trusted_download_url(raw: &str) -> Result<Url, UpdateError> {
    let url = Url::parse(raw).map_err(|_| UpdateError::UntrustedUrl)?;
    let host = url.host_str().unwrap_or_default();
    let github = host == "github.com" || host.ends_with(".github.com");
    let content = host == "githubusercontent.com" || host.ends_with(".githubusercontent.com");
    if url.scheme() != "https" || !(github || content) {
        return Err(UpdateError::UntrustedUrl);
    }
    Ok(url)
}

/// Compares a release with the running version and summarises it. A platform
/// without a matching installer still reports the newer version (with no
/// asset), so the shell can point the user at the release page.
pub fn evaluate(
    release: &Release,
    current: &str,
    platform: Option<Platform>,
) -> Result<UpdateInfo, UpdateError> {
    let current = Version::parse(current)?;
    let latest = Version::parse(&release.tag_name)?;
    let asset = platform
        .and_then(|platform| pick_assets(release, platform).ok())
        .map(|plan| plan.installer);
    Ok(UpdateInfo {
        current: current.to_string(),
        latest: latest.to_string(),
        available: latest > current,
        notes: trim_notes(release.body.as_deref().unwrap_or_default()),
        asset_name: asset.as_ref().map(|a| a.name.clone()),
        size: asset.as_ref().map(|a| a.size),
        release_url: release.html_url.clone(),
    })
}

/// Plain-text release notes: Markdown noise removed lightly, blank runs
/// collapsed, cut at [`MAX_NOTES_CHARS`].
pub fn trim_notes(body: &str) -> String {
    let mut out = String::new();
    let mut blank = false;
    for line in body.replace('\r', "").lines() {
        let line = line.trim_end().trim_start_matches('#').trim_start();
        if line.is_empty() {
            blank = !out.is_empty();
            continue;
        }
        if blank {
            out.push('\n');
            blank = false;
        }
        out.push_str(line);
        out.push('\n');
    }
    let out = out.trim_end();
    if out.chars().count() <= MAX_NOTES_CHARS {
        return out.to_owned();
    }
    let cut: String = out.chars().take(MAX_NOTES_CHARS).collect();
    format!("{}…", cut.trim_end())
}

/// Finds `file_name` in a `SHA256SUMS` file (`<64 hex>  <path>` lines, `sha256sum`
/// or `shasum` style, an optional `*` before the path). The path is matched by
/// its last component, so `nsis/App_x64-setup.exe` matches `App_x64-setup.exe`.
/// Returns the lower-case hash.
pub fn checksum_for(sums: &str, file_name: &str) -> Result<String, UpdateError> {
    for line in sums.lines() {
        let Some((hash, path)) = line.trim().split_once(char::is_whitespace) else {
            continue;
        };
        let path = path.trim_start().trim_start_matches('*');
        let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
        if name == file_name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(hash.to_ascii_lowercase());
        }
    }
    Err(UpdateError::NoChecksumEntry)
}

/// Incremental SHA-256 for a download that is hashed while it is written.
#[derive(Default)]
pub struct Sha256Stream(Sha256);

impl Sha256Stream {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    /// Lower-case hex digest.
    pub fn finish(self) -> String {
        self.0
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

/// SHA-256 of `bytes` as lower-case hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut stream = Sha256Stream::new();
    stream.update(bytes);
    stream.finish()
}

/// Succeeds only when `bytes` hash to `expected` (hex, any case).
pub fn verify_sha256(bytes: &[u8], expected: &str) -> Result<(), UpdateError> {
    verify_digest(&sha256_hex(bytes), expected)
}

/// Compares a computed digest with the expected one.
pub fn verify_digest(actual: &str, expected: &str) -> Result<(), UpdateError> {
    if actual.eq_ignore_ascii_case(expected.trim()) {
        Ok(())
    } else {
        Err(UpdateError::ChecksumMismatch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn asset(name: &str) -> ReleaseAsset {
        ReleaseAsset {
            name: name.into(),
            browser_download_url: format!(
                "https://github.com/acme/app/releases/download/v1.4.0/{name}"
            ),
            size: 10,
        }
    }

    fn release(names: &[&str]) -> Release {
        Release {
            tag_name: "v1.4.0".into(),
            body: Some("## What's new\r\n\r\n\r\n- faster start\n".into()),
            html_url: Some("https://github.com/acme/app/releases/tag/v1.4.0".into()),
            assets: names.iter().map(|n| asset(n)).collect(),
        }
    }

    const ALL: [&str; 11] = [
        "DockPanda_1.4.0_x64-setup.exe",
        "DockPanda_1.4.0_x64_en-US.msi",
        "DockPanda_1.4.0_aarch64.dmg",
        "DockPanda_1.4.0_amd64.deb",
        "DockPanda_1.4.0_amd64.AppImage",
        "app-universal-release.apk",
        "SHA256SUMS-windows",
        "SHA256SUMS-macos",
        "SHA256SUMS-linux",
        "SHA256SUMS-android",
        "SHA256SUMS-sdk",
    ];

    #[test]
    fn parses_and_compares_versions() {
        assert_eq!(Version::parse("v1.2.3").unwrap().to_string(), "1.2.3");
        assert_eq!(Version::parse(" 0.2.0\n").unwrap().minor, 2);
        assert!(Version::parse("1.10.0").unwrap() > Version::parse("1.9.9").unwrap());
        assert!(Version::parse("2.0.0").unwrap() > Version::parse("1.99.99").unwrap());
        for bad in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "01.2.3",
            "1.2.3-rc.1",
            "v",
            "1..3",
            "-1.2.3",
        ] {
            assert_eq!(
                Version::parse(bad),
                Err(UpdateError::InvalidVersion),
                "{bad}"
            );
        }
    }

    #[test]
    fn checks_repository_names_and_builds_the_api_url() {
        assert_eq!(
            latest_release_url("yogasw/DockPanda").unwrap(),
            "https://api.github.com/repos/yogasw/DockPanda/releases/latest"
        );
        for bad in [
            "", "acme", "acme/", "/app", "a/b/c", "a b/c", "../x", "acme/..", "a?x/b",
        ] {
            assert_eq!(
                latest_release_url(bad),
                Err(UpdateError::InvalidRepo),
                "{bad}"
            );
        }
    }

    #[test]
    fn the_daily_check_runs_once_a_day() {
        assert!(check_due(None, 100));
        assert!(!check_due(Some(1000), 1000 + CHECK_INTERVAL_SECS - 1));
        assert!(check_due(Some(1000), 1000 + CHECK_INTERVAL_SECS));
        assert!(check_due(Some(5000), 100), "a clock set back still checks");
    }

    #[test]
    fn picks_the_installer_and_checksum_file_per_platform() {
        let r = release(&ALL);
        let pick = |p| pick_assets(&r, p).unwrap();
        assert_eq!(
            pick(Platform::Windows).installer.name,
            "DockPanda_1.4.0_x64-setup.exe"
        );
        assert_eq!(pick(Platform::Windows).checksums.name, "SHA256SUMS-windows");
        assert_eq!(
            pick(Platform::Macos).installer.name,
            "DockPanda_1.4.0_aarch64.dmg"
        );
        assert_eq!(
            pick(Platform::LinuxDeb).installer.name,
            "DockPanda_1.4.0_amd64.deb"
        );
        assert_eq!(pick(Platform::LinuxDeb).checksums.name, "SHA256SUMS-linux");
        assert_eq!(
            pick(Platform::LinuxAppimage).installer.name,
            "DockPanda_1.4.0_amd64.AppImage"
        );
        assert_eq!(
            pick(Platform::LinuxAppimage).checksums.name,
            "SHA256SUMS-linux"
        );
        assert_eq!(
            pick(Platform::Android).installer.name,
            "app-universal-release.apk"
        );
        assert_eq!(pick(Platform::Android).checksums.name, "SHA256SUMS-android");
    }

    #[test]
    fn windows_falls_back_to_the_msi_and_gaps_are_reported() {
        let r = release(&["DockPanda_1.4.0_x64_en-US.msi", "SHA256SUMS-windows"]);
        assert_eq!(
            pick_assets(&r, Platform::Windows).unwrap().installer.name,
            "DockPanda_1.4.0_x64_en-US.msi"
        );
        let no_sums = release(&["DockPanda_1.4.0_amd64.deb"]);
        assert_eq!(
            pick_assets(&no_sums, Platform::LinuxDeb),
            Err(UpdateError::NoChecksumFile)
        );
        let no_installer = release(&["SHA256SUMS-macos"]);
        assert_eq!(
            pick_assets(&no_installer, Platform::Macos),
            Err(UpdateError::NoAsset)
        );
        // An Intel Mac build is not an Apple-silicon one.
        let intel = release(&["DockPanda_1.4.0_x64.dmg", "SHA256SUMS-macos"]);
        assert_eq!(
            pick_assets(&intel, Platform::Macos),
            Err(UpdateError::NoAsset)
        );
    }

    #[test]
    fn refuses_download_addresses_that_are_not_github_https() {
        for bad in [
            "http://github.com/a/b/releases/download/v1/x.deb",
            "https://evil.example.com/x.deb",
            "https://github.com.evil.example.com/x.deb",
            "file:///tmp/x.deb",
            "ftp://github.com/x.deb",
            "not a url",
        ] {
            assert_eq!(
                trusted_download_url(bad),
                Err(UpdateError::UntrustedUrl),
                "{bad}"
            );
        }
        assert!(trusted_download_url("https://github.com/a/b/releases/download/v1/x.deb").is_ok());
        assert!(trusted_download_url("https://release-assets.githubusercontent.com/x").is_ok());
        let mut r = release(&ALL);
        r.assets[3].browser_download_url = "https://evil.example.com/x.deb".into();
        assert_eq!(
            pick_assets(&r, Platform::LinuxDeb),
            Err(UpdateError::UntrustedUrl)
        );
    }

    #[test]
    fn evaluates_a_release_against_the_running_version() {
        let r = release(&ALL);
        let newer = evaluate(&r, "1.3.9", Some(Platform::LinuxDeb)).unwrap();
        assert!(newer.available);
        assert_eq!(
            (newer.current.as_str(), newer.latest.as_str()),
            ("1.3.9", "1.4.0")
        );
        assert_eq!(
            newer.asset_name.as_deref(),
            Some("DockPanda_1.4.0_amd64.deb")
        );
        assert_eq!(newer.notes, "What's new\n\n- faster start");
        let same = evaluate(&r, "1.4.0", Some(Platform::LinuxDeb)).unwrap();
        assert!(!same.available);
        let ahead = evaluate(&r, "1.5.0", None).unwrap();
        assert!(!ahead.available && ahead.asset_name.is_none());
        assert_eq!(evaluate(&r, "dev", None), Err(UpdateError::InvalidVersion));
        let mut bad_tag = r.clone();
        bad_tag.tag_name = "nightly".into();
        assert_eq!(
            evaluate(&bad_tag, "1.0.0", None),
            Err(UpdateError::InvalidVersion)
        );
    }

    #[test]
    fn parses_the_release_json_github_returns() {
        let json = r#"{"tag_name":"v1.4.0","name":"x","draft":false,"body":null,
            "assets":[{"name":"a.apk","browser_download_url":"https://github.com/a/b/a.apk","size":5,"id":1}]}"#;
        let r: Release = serde_json::from_str(json).unwrap();
        assert_eq!(r.assets[0].size, 5);
        assert!(r.body.is_none());
    }

    #[test]
    fn trims_release_notes() {
        assert_eq!(trim_notes("# T\n\n\n\n## A\n- x\r\n"), "T\n\nA\n- x");
        assert_eq!(trim_notes(""), "");
        let long = "x".repeat(MAX_NOTES_CHARS + 50);
        let cut = trim_notes(&long);
        assert_eq!(cut.chars().count(), MAX_NOTES_CHARS + 1);
        assert!(cut.ends_with('…'));
    }

    #[test]
    fn finds_a_file_in_a_checksum_list() {
        let other = "0".repeat(64);
        let sums = format!(
            "{other}  nsis/Other_x64-setup.exe\n{upper}  *./nsis/DockPanda_1.4.0_x64-setup.exe\nnot a line\n{HASH}  DockPanda_1.4.0_amd64.deb\n",
            upper = HASH.to_ascii_uppercase()
        );
        assert_eq!(
            checksum_for(&sums, "DockPanda_1.4.0_x64-setup.exe").unwrap(),
            HASH
        );
        assert_eq!(
            checksum_for(&sums, "DockPanda_1.4.0_amd64.deb").unwrap(),
            HASH
        );
        assert_eq!(
            checksum_for(&sums, "missing.deb"),
            Err(UpdateError::NoChecksumEntry)
        );
        assert_eq!(
            checksum_for(&sums, "x_64-setup.exe"),
            Err(UpdateError::NoChecksumEntry),
            "only whole file names match"
        );
        let short = "abc123  DockPanda.deb\n";
        assert_eq!(
            checksum_for(short, "DockPanda.deb"),
            Err(UpdateError::NoChecksumEntry)
        );
    }

    #[test]
    fn verifies_bytes_against_a_checksum() {
        assert_eq!(sha256_hex(b"abc"), HASH);
        assert!(verify_sha256(b"abc", HASH).is_ok());
        assert!(verify_sha256(b"abc", &HASH.to_ascii_uppercase()).is_ok());
        assert_eq!(
            verify_sha256(b"abd", HASH),
            Err(UpdateError::ChecksumMismatch)
        );
        assert_eq!(
            verify_sha256(b"abc", ""),
            Err(UpdateError::ChecksumMismatch)
        );
        let mut stream = Sha256Stream::new();
        stream.update(b"a");
        stream.update(b"bc");
        assert_eq!(stream.finish(), HASH);
    }

    #[test]
    fn platform_keys_serialize_like_the_docs_say() {
        assert_eq!(
            serde_json::to_string(&Platform::LinuxAppimage).unwrap(),
            "\"linux-appimage\""
        );
        assert_eq!(
            serde_json::to_string(&Platform::Macos).unwrap(),
            "\"macos\""
        );
        assert!(Platform::current(false).is_some() || cfg!(target_os = "ios"));
    }

    #[test]
    fn release_by_tag_addresses_are_built_safely() {
        assert_eq!(
            release_by_tag_url("acme/app", "v1.2.3").unwrap(),
            "https://api.github.com/repos/acme/app/releases/tags/v1.2.3"
        );
        for bad in ["", "v1/../x", "a b", "v1?x=1", "é"] {
            assert!(release_by_tag_url("acme/app", bad).is_err(), "{bad:?}");
        }
        assert!(release_by_tag_url("acme", "v1").is_err());
    }
}
