//! Update download for the trusted shell: asks GitHub for the latest release,
//! downloads the installer for this platform into a cache folder and verifies
//! it against the release's checksum file before anything may run it.
//!
//! The flow is a function over an [`UpdateSource`], so it is tested without a
//! network; [`UreqSource`] is the real one. What to download is decided by
//! `dockpanda_core::update`; the shell never supplies a URL.

use dockpanda_core::update::{
    checksum_for, evaluate, latest_release_url, pick_assets, release_by_tag_url,
    trusted_download_url, verify_digest, Platform, Release, Sha256Stream, UpdateInfo, Version,
    MAX_DOWNLOAD_BYTES,
};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use ureq::ResponseExt;
use url::Url;

pub const USER_AGENT: &str = "DockPanda-updater";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// A transfer that delivers nothing for this long is abandoned.
const STALL_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_RELEASE_JSON_BYTES: u64 = 2 * 1024 * 1024;
const MAX_CHECKSUM_BYTES: u64 = 256 * 1024;
const MAX_REDIRECTS: u32 = 5;

/// A byte stream and its announced length, when the server gave one.
pub struct Download {
    pub reader: Box<dyn Read + Send>,
    pub length: Option<u64>,
}

pub trait UpdateSource {
    fn latest_release(&self, repo: &str) -> Result<Release, String>;
    /// One release by its tag name (the running version, to reinstall it).
    fn release_by_tag(&self, repo: &str, tag: &str) -> Result<Release, String>;
    fn open(&self, url: &Url) -> Result<Download, String>;
}

pub struct UreqSource {
    agent: ureq::Agent,
}

impl Default for UreqSource {
    fn default() -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_resolve(Some(CONNECT_TIMEOUT))
            .timeout_per_read(Some(STALL_TIMEOUT))
            .max_redirects(MAX_REDIRECTS)
            .https_only(true)
            .http_status_as_error(true)
            .user_agent(USER_AGENT)
            .build()
            .into();
        Self { agent }
    }
}

impl UreqSource {
    fn release_json(&self, url: &str) -> Result<Release, String> {
        let mut response = self
            .agent
            .get(url)
            .header("Accept", "application/vnd.github+json")
            .call()
            .map_err(|e| format!("could not reach GitHub: {e}"))?;
        let mut body = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(MAX_RELEASE_JSON_BYTES + 1)
            .read_to_end(&mut body)
            .map_err(|e| e.to_string())?;
        if body.len() as u64 > MAX_RELEASE_JSON_BYTES {
            return Err("the release information is too large".into());
        }
        serde_json::from_slice(&body).map_err(|e| format!("unexpected release information: {e}"))
    }
}

impl UpdateSource for UreqSource {
    fn latest_release(&self, repo: &str) -> Result<Release, String> {
        self.release_json(&latest_release_url(repo).map_err(|e| e.to_string())?)
    }

    fn release_by_tag(&self, repo: &str, tag: &str) -> Result<Release, String> {
        self.release_json(&release_by_tag_url(repo, tag).map_err(|e| e.to_string())?)
    }

    fn open(&self, url: &Url) -> Result<Download, String> {
        let response = self
            .agent
            .get(url.as_str())
            .call()
            .map_err(|e| format!("download failed: {e}"))?;
        // A redirect must stay on GitHub's hosts.
        trusted_download_url(&response.get_uri().to_string()).map_err(|e| e.to_string())?;
        let length = response
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok());
        let reader = response.into_body().into_reader();
        Ok(Download {
            reader: Box::new(reader),
            length,
        })
    }
}

/// Checks for a newer release (the shell's "Check for updates").
pub fn check(
    source: &dyn UpdateSource,
    repo: &str,
    current: &str,
    platform: Option<Platform>,
) -> Result<UpdateInfo, String> {
    let release = source.latest_release(repo)?;
    evaluate(&release, current, platform).map_err(|e| e.to_string())
}

/// A verified installer on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    pub path: PathBuf,
    pub platform: Platform,
    pub version: String,
    pub asset_name: String,
}

/// Copies `reader` to `writer` while hashing, refusing more than `limit`
/// bytes. `progress` gets the bytes received so far. Returns the length and
/// the lower-case SHA-256 hex digest.
pub fn copy_hashed(
    reader: &mut dyn Read,
    writer: &mut dyn Write,
    limit: u64,
    progress: &mut dyn FnMut(u64),
) -> Result<(u64, String), String> {
    let mut hash = Sha256Stream::new();
    let mut buffer = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = reader
            .read(&mut buffer)
            .map_err(|e| format!("download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > limit {
            return Err("the download is larger than allowed".into());
        }
        hash.update(&buffer[..n]);
        writer
            .write_all(&buffer[..n])
            .map_err(|e| format!("could not save the download: {e}"))?;
        progress(total);
    }
    Ok((total, hash.finish()))
}

fn read_small(download: Download, limit: u64) -> Result<String, String> {
    let mut text = Vec::new();
    download
        .reader
        .take(limit + 1)
        .read_to_end(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() as u64 > limit {
        return Err("the checksum file is too large".into());
    }
    String::from_utf8(text).map_err(|_| "the checksum file is not text".into())
}

/// Downloads the installer of the latest release into `dir` and verifies it.
/// Refuses when the release is not newer than `current`, when the release has
/// no checksum file or no entry for the installer, and when the hash differs
/// (the file is removed). `progress` gets `(received, total)`; `total` is 0
/// when unknown.
pub fn prepare(
    source: &dyn UpdateSource,
    repo: &str,
    current: &str,
    platform: Platform,
    dir: &Path,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Prepared, String> {
    let release = source.latest_release(repo)?;
    let latest = Version::parse(&release.tag_name).map_err(|e| e.to_string())?;
    let current = Version::parse(current).map_err(|e| e.to_string())?;
    if latest <= current {
        return Err("DockPanda is already up to date".into());
    }
    download_verified(source, &release, platform, dir, progress)
}

/// Downloads and verifies the installer of the running version again, for a
/// reinstall. The release is looked up by tag (`v<current>`, then
/// `<current>`), so it never installs a different version, and it goes
/// through exactly the same checksum verification as an update.
pub fn prepare_reinstall(
    source: &dyn UpdateSource,
    repo: &str,
    current: &str,
    platform: Platform,
    dir: &Path,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Prepared, String> {
    let current = Version::parse(current)
        .map_err(|e| e.to_string())?
        .to_string();
    let release = source
        .release_by_tag(repo, &format!("v{current}"))
        .or_else(|first| source.release_by_tag(repo, &current).map_err(|_| first))
        .map_err(|e| format!("could not find the release of version {current}: {e}"))?;
    let tag = Version::parse(&release.tag_name).map_err(|e| e.to_string())?;
    if tag.to_string() != current {
        return Err("the release does not match the running version".into());
    }
    download_verified(source, &release, platform, dir, progress)
}

fn download_verified(
    source: &dyn UpdateSource,
    release: &Release,
    platform: Platform,
    dir: &Path,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Prepared, String> {
    let latest = Version::parse(&release.tag_name).map_err(|e| e.to_string())?;
    let plan = pick_assets(release, platform).map_err(|e| e.to_string())?;
    let name = plan.installer.name.as_str();
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\']) {
        return Err("the release lists an invalid file name".into());
    }

    let sums_url =
        trusted_download_url(&plan.checksums.browser_download_url).map_err(|e| e.to_string())?;
    let sums = read_small(source.open(&sums_url)?, MAX_CHECKSUM_BYTES)?;
    let expected = checksum_for(&sums, name).map_err(|e| e.to_string())?;

    let url =
        trusted_download_url(&plan.installer.browser_download_url).map_err(|e| e.to_string())?;
    let mut download = source.open(&url)?;
    let total = download.length.unwrap_or(plan.installer.size);
    if total > MAX_DOWNLOAD_BYTES {
        return Err("the download is larger than allowed".into());
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let target = dir.join(name);
    let partial = dir.join(format!("{name}.part"));
    let outcome = (|| {
        let mut file = fs::File::create(&partial).map_err(|e| e.to_string())?;
        let (_, digest) = copy_hashed(
            &mut download.reader,
            &mut file,
            MAX_DOWNLOAD_BYTES,
            &mut |received| progress(received, total),
        )?;
        file.sync_all().map_err(|e| e.to_string())?;
        verify_digest(&digest, &expected).map_err(|e| e.to_string())?;
        fs::rename(&partial, &target).map_err(|e| e.to_string())
    })();
    if let Err(error) = outcome {
        let _ = fs::remove_file(&partial);
        return Err(error);
    }
    Ok(Prepared {
        path: target,
        platform,
        version: latest.to_string(),
        asset_name: name.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use dockpanda_core::update::{sha256_hex, ReleaseAsset};
    use std::{collections::HashMap, io::Cursor};

    struct Fake {
        release: Release,
        files: HashMap<String, Vec<u8>>,
    }

    impl UpdateSource for Fake {
        fn latest_release(&self, _repo: &str) -> Result<Release, String> {
            Ok(self.release.clone())
        }
        fn release_by_tag(&self, _repo: &str, tag: &str) -> Result<Release, String> {
            if tag == format!("v{}", self.release.tag_name.trim_start_matches('v')) {
                Ok(self.release.clone())
            } else {
                Err(format!("404 {tag}"))
            }
        }
        fn open(&self, url: &Url) -> Result<Download, String> {
            let bytes = self
                .files
                .get(url.as_str())
                .ok_or_else(|| format!("404 {url}"))?
                .clone();
            Ok(Download {
                length: Some(bytes.len() as u64),
                reader: Box::new(Cursor::new(bytes)),
            })
        }
    }

    fn url(name: &str) -> String {
        format!("https://github.com/acme/app/releases/download/v1.4.0/{name}")
    }

    fn fake(installer: &[u8], sums: Option<String>) -> Fake {
        let mut release = Release {
            tag_name: "v1.4.0".into(),
            body: None,
            html_url: None,
            assets: vec![ReleaseAsset {
                name: "DockPanda_1.4.0_amd64.deb".into(),
                browser_download_url: url("DockPanda_1.4.0_amd64.deb"),
                size: installer.len() as u64,
            }],
        };
        let mut files = HashMap::new();
        files.insert(url("DockPanda_1.4.0_amd64.deb"), installer.to_vec());
        if let Some(sums) = sums {
            release.assets.push(ReleaseAsset {
                name: "SHA256SUMS-linux".into(),
                browser_download_url: url("SHA256SUMS-linux"),
                size: sums.len() as u64,
            });
            files.insert(url("SHA256SUMS-linux"), sums.into_bytes());
        }
        Fake { release, files }
    }

    fn run(fake: &Fake, dir: &Path, current: &str) -> (Result<Prepared, String>, Vec<(u64, u64)>) {
        let mut seen = Vec::new();
        let result = prepare(
            fake,
            "acme/app",
            current,
            Platform::LinuxDeb,
            dir,
            &mut |r, t| seen.push((r, t)),
        );
        (result, seen)
    }

    fn no_leftovers(dir: &Path) -> bool {
        fs::read_dir(dir).map(|d| d.count() == 0).unwrap_or(true)
    }

    #[test]
    fn downloads_and_verifies_the_installer() {
        let bytes = b"installer bytes".to_vec();
        let sums = format!(
            "{}  bundle/deb/DockPanda_1.4.0_amd64.deb\n",
            sha256_hex(&bytes)
        );
        let dir = tempfile::tempdir().unwrap();
        let (result, seen) = run(&fake(&bytes, Some(sums)), dir.path(), "1.3.0");
        let prepared = result.unwrap();
        assert_eq!(prepared.version, "1.4.0");
        assert_eq!(fs::read(&prepared.path).unwrap(), bytes);
        assert_eq!(seen.last(), Some(&(bytes.len() as u64, bytes.len() as u64)));
        assert!(!dir.path().join("DockPanda_1.4.0_amd64.deb.part").exists());
    }

    #[test]
    fn reinstall_downloads_the_running_version_through_the_same_checks() {
        let bytes = b"installer bytes".to_vec();
        let sums = format!("{}  DockPanda_1.4.0_amd64.deb\n", sha256_hex(&bytes));
        let source = fake(&bytes, Some(sums));
        let dir = tempfile::tempdir().unwrap();
        let reinstall = |source: &Fake, current: &str, dir: &Path| {
            prepare_reinstall(
                source,
                "acme/app",
                current,
                Platform::LinuxDeb,
                dir,
                &mut |_, _| {},
            )
        };
        // Not newer than the running version, yet allowed: it is the same version.
        let prepared = reinstall(&source, "1.4.0", dir.path()).unwrap();
        assert_eq!(prepared.version, "1.4.0");
        assert_eq!(fs::read(&prepared.path).unwrap(), bytes);
        // A different running version has no matching release: nothing is downloaded.
        let other = tempfile::tempdir().unwrap();
        let error = reinstall(&source, "1.3.0", other.path()).unwrap_err();
        assert!(
            error.contains("could not find the release of version 1.3.0"),
            "{error}"
        );
        assert!(no_leftovers(other.path()));
        // A wrong checksum still removes the file and fails.
        let bad = fake(
            b"installer bytes",
            Some(format!(
                "{}  DockPanda_1.4.0_amd64.deb\n",
                sha256_hex(b"other")
            )),
        );
        let third = tempfile::tempdir().unwrap();
        assert_eq!(
            reinstall(&bad, "1.4.0", third.path()).unwrap_err(),
            "the downloaded file does not match its checksum"
        );
        assert!(no_leftovers(third.path()));
    }

    #[test]
    fn a_wrong_checksum_removes_the_file_and_fails() {
        let sums = format!(
            "{}  DockPanda_1.4.0_amd64.deb\n",
            sha256_hex(b"something else")
        );
        let dir = tempfile::tempdir().unwrap();
        let (result, _) = run(&fake(b"installer bytes", Some(sums)), dir.path(), "1.3.0");
        assert_eq!(
            result.unwrap_err(),
            "the downloaded file does not match its checksum"
        );
        assert!(no_leftovers(dir.path()));
    }

    #[test]
    fn a_missing_checksum_file_or_entry_refuses_before_downloading() {
        let dir = tempfile::tempdir().unwrap();
        let (none, seen) = run(&fake(b"x", None), dir.path(), "1.3.0");
        assert!(none.unwrap_err().contains("no checksum file"));
        assert!(seen.is_empty());
        let sums = format!("{}  Other.deb\n", sha256_hex(b"x"));
        let (missing, seen) = run(&fake(b"x", Some(sums)), dir.path(), "1.3.0");
        assert!(missing.unwrap_err().contains("does not list the installer"));
        assert!(seen.is_empty() && no_leftovers(dir.path()));
    }

    #[test]
    fn refuses_when_there_is_nothing_newer() {
        let sums = format!("{}  DockPanda_1.4.0_amd64.deb\n", sha256_hex(b"x"));
        let dir = tempfile::tempdir().unwrap();
        for current in ["1.4.0", "2.0.0"] {
            let (result, _) = run(&fake(b"x", Some(sums.clone())), dir.path(), current);
            assert_eq!(result.unwrap_err(), "DockPanda is already up to date");
        }
    }

    #[test]
    fn copy_hashed_enforces_the_limit_and_reports_progress() {
        let mut seen = Vec::new();
        let mut out = Vec::new();
        let (n, digest) = copy_hashed(&mut Cursor::new(b"abc".to_vec()), &mut out, 3, &mut |r| {
            seen.push(r)
        })
        .unwrap();
        assert_eq!(
            (n, out.as_slice(), seen.as_slice()),
            (3, &b"abc"[..], &[3u64][..])
        );
        assert_eq!(digest, sha256_hex(b"abc"));
        let over = copy_hashed(
            &mut Cursor::new(b"abcd".to_vec()),
            &mut Vec::new(),
            3,
            &mut |_| {},
        );
        assert!(over.is_err());
    }

    #[test]
    fn check_reports_the_newer_version() {
        let f = fake(b"x", Some("a".into()));
        let info = check(&f, "acme/app", "1.3.0", Some(Platform::LinuxDeb)).unwrap();
        assert!(info.available && info.latest == "1.4.0");
    }
}
