//! Finding a newer Velorbit release and installing it (R99, ADR 0023): GitHub's latest release,
//! its version against the running one, and on Windows, Android and Linux its installer,
//! downloaded and installed over the running Velorbit (on Android by Velorbit's Android plugin,
//! ADR 0024; on Linux the release's AppImage takes the place of the running one, R268), and
//! installing Velorbit into the desktop and uninstalling it ([`desktop`], R343).

pub mod desktop;
#[cfg(target_os = "linux")]
mod linux;

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::io::AsyncWriteExt;

/// GitHub's latest published release of Velorbit; drafts and pre-releases are never "latest".
pub const LATEST_RELEASE: &str = "https://api.github.com/repos/hanlexon/velorbit/releases/latest";

/// The installer's platform in release asset names: the APK on Android, the AppImage for this
/// processor on Linux, the MSI elsewhere (run only on Windows).
const PLATFORM: &str = if cfg!(target_os = "android") {
    "android-arm64.apk"
} else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
    "linux-arm64.AppImage"
} else if cfg!(target_os = "linux") {
    "linux-x86_64.AppImage"
} else {
    "windows-x86_64.msi"
};

/// The installer's release name, e.g. `Velorbit-0.5.2-windows-x86_64.msi`,
/// `Velorbit-0.5.2-android-arm64.apk` or `Velorbit-0.5.2-linux-x86_64.AppImage` (#322).
#[must_use]
pub fn installer_name(version: Version) -> String {
    format!("Velorbit-{version}-{PLATFORM}")
}

/// Something went wrong looking for, downloading or installing an update.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// GitHub could not be reached, or answered with an error.
    #[error("cannot reach GitHub: {0}")]
    Unreachable(String),
    /// GitHub's answer is not a release Velorbit understands.
    #[error("unexpected answer from GitHub: {0}")]
    Unexpected(String),
    /// The installer could not be downloaded or saved.
    #[error("cannot download the installer: {0}")]
    Download(String),
    /// The installer could not be started.
    #[error("cannot start the installer: {0}")]
    Install(String),
}

/// A release version, `major.minor.patch`, as the tags name them (`v0.4.0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    /// Breaking changes.
    pub major: u64,
    /// Features.
    pub minor: u64,
    /// Fixes.
    pub patch: u64,
}

impl Version {
    /// Reads `0.4.0` or `v0.4.0`; anything else, such as a pre-release suffix, is `None`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.trim().trim_start_matches('v').split('.');
        let mut number = || parts.next()?.parse::<u64>().ok();
        let version = Self {
            major: number()?,
            minor: number()?,
            patch: number()?,
        };
        parts.next().is_none().then_some(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A published release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Its version.
    pub version: Version,
    /// The release's page, with its notes.
    pub page: String,
    /// This system's installer ([`installer_name`]), when the release carries one.
    pub installer: Option<Installer>,
}

impl Release {
    /// Whether this release is newer than the running `current` version (`0.4.0`); a running
    /// version that is no release version, e.g. a development build's, is never older.
    #[must_use]
    pub fn is_newer_than(&self, current: &str) -> bool {
        Version::parse(current).is_some_and(|current| self.version > current)
    }
}

/// A release's installer, to download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installer {
    /// Where to download it.
    pub url: String,
    /// Its size in bytes, to tell a complete download.
    pub size: u64,
    /// Its SHA-256, as GitHub lists it for the release's files, to tell the very file the
    /// release holds; older answers without it are checked by their size only.
    pub sha256: Option<[u8; 32]>,
}

/// The SHA-256 in GitHub's `digest` of a release file, `sha256:<64 hex digits>`.
fn sha256_of(digest: &str) -> Option<[u8; 32]> {
    let hex = digest.strip_prefix("sha256:")?;
    if hex.len() != 64 {
        return None;
    }
    let mut bytes = [0u8; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(bytes)
}

/// SHA-256 as the TLS library computes it, so updates need no hashing crate of their own.
fn sha256_hasher() -> Box<dyn rustls::crypto::hash::Context> {
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    provider
        .cipher_suites
        .iter()
        .filter_map(rustls::SupportedCipherSuite::tls13)
        .map(|suite| suite.common.hash_provider)
        .find(|hash| hash.algorithm() == rustls::crypto::hash::HashAlgorithm::SHA256)
        .expect("TLS 1.3 always offers SHA-256")
        .start()
}

fn client(timeout: Duration) -> Result<reqwest::Client, UpdateError> {
    reqwest::Client::builder()
        .user_agent(concat!(
            "Velorbit/",
            env!("CARGO_PKG_VERSION"),
            " (+https://github.com/hanlexon/velorbit)"
        ))
        .timeout(timeout)
        .build()
        .map_err(|e| UpdateError::Unreachable(format!("no HTTP client: {e}")))
}

/// The public route library's catalogue (ADR 0102), as the Velorbit repository publishes it.
pub const ROUTE_LIBRARY: &str =
    "https://raw.githubusercontent.com/hanlexon/velorbit/main/library/routes.json";

/// A file asked for again with the tag its last copy came with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fetched {
    /// It has not changed since the copy tagged so.
    Unchanged,
    /// It is new or changed: its bytes, and the tag to ask with next time.
    Changed {
        /// The file.
        body: Vec<u8>,
        /// Its `ETag`, if the server gave one.
        tag: Option<String>,
    },
}

/// The file at `url` (normally [`ROUTE_LIBRARY`]), unless it is the copy tagged `tag`: the
/// server then answers without sending it again.
///
/// # Errors
/// [`UpdateError::Unreachable`] without an answer or with an error status.
pub async fn fetch_if_changed(url: &str, tag: Option<&str>) -> Result<Fetched, UpdateError> {
    let mut request = client(Duration::from_secs(30))?.get(url);
    if let Some(tag) = tag {
        request = request.header(reqwest::header::IF_NONE_MATCH, tag);
    }
    let response = request
        .send()
        .await
        .map_err(|e| UpdateError::Unreachable(e.to_string()))?;
    if response.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(Fetched::Unchanged);
    }
    if !response.status().is_success() {
        return Err(UpdateError::Unreachable(format!(
            "the server answered {}",
            response.status()
        )));
    }
    let tag = response
        .headers()
        .get(reqwest::header::ETAG)
        .and_then(|value| value.to_str().ok())
        .map(ToOwned::to_owned);
    let body = response
        .bytes()
        .await
        .map_err(|e| UpdateError::Unreachable(e.to_string()))?
        .to_vec();
    Ok(Fetched::Changed { body, tag })
}

/// Asks `url` (normally [`LATEST_RELEASE`]) for the latest release.
///
/// # Errors
/// [`UpdateError::Unreachable`] without an answer or with an error status,
/// [`UpdateError::Unexpected`] when the answer is no release.
pub async fn latest_release(url: &str) -> Result<Release, UpdateError> {
    let response = client(Duration::from_secs(20))?
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| UpdateError::Unreachable(e.to_string()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(UpdateError::Unreachable(format!("HTTP {status}")));
    }
    let body = response
        .text()
        .await
        .map_err(|e| UpdateError::Unreachable(e.to_string()))?;
    parse_release(&body)
}

/// A release from GitHub's JSON for one.
///
/// # Errors
/// [`UpdateError::Unexpected`] when it is no JSON, or its tag no version.
pub fn parse_release(json: &str) -> Result<Release, UpdateError> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| UpdateError::Unexpected(e.to_string()))?;
    let tag = value["tag_name"].as_str().unwrap_or_default();
    let version = Version::parse(tag)
        .ok_or_else(|| UpdateError::Unexpected(format!("tag {tag:?} is no version")))?;
    let name = installer_name(version);
    let installer = value["assets"].as_array().and_then(|assets| {
        assets
            .iter()
            .find(|asset| asset["name"] == name.as_str())
            .and_then(|asset| {
                Some(Installer {
                    url: asset["browser_download_url"].as_str()?.to_owned(),
                    size: asset["size"].as_u64()?,
                    sha256: asset["digest"].as_str().and_then(sha256_of),
                })
            })
    });
    Ok(Release {
        version,
        page: value["html_url"].as_str().unwrap_or_default().to_owned(),
        installer,
    })
}

/// Downloads `installer` into `dir` as `name`, replacing an earlier download, and returns
/// its path. A download that ends early never lies there under that name.
///
/// # Errors
/// [`UpdateError::Download`] if it cannot be fetched or saved, or arrives incomplete or other
/// than the release's file (R345).
pub async fn download(
    installer: &Installer,
    dir: &Path,
    name: &str,
) -> Result<PathBuf, UpdateError> {
    let failed = |e: &dyn fmt::Display| UpdateError::Download(e.to_string());
    tokio::fs::create_dir_all(dir)
        .await
        .map_err(|e| failed(&e))?;
    let path = dir.join(name);
    let partial = dir.join(format!("{name}.part"));
    // A whole installer over a slow line takes minutes; only a stalled one fails.
    let mut response = client(Duration::from_mins(30))?
        .get(&installer.url)
        .send()
        .await
        .map_err(|e| failed(&e))?;
    if !response.status().is_success() {
        return Err(UpdateError::Download(format!("HTTP {}", response.status())));
    }
    let mut file = tokio::fs::File::create(&partial)
        .await
        .map_err(|e| failed(&e))?;
    let mut received = 0_u64;
    let mut hash = sha256_hasher();
    while let Some(chunk) = response.chunk().await.map_err(|e| failed(&e))? {
        received += chunk.len() as u64;
        hash.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| failed(&e))?;
    }
    file.flush().await.map_err(|e| failed(&e))?;
    drop(file);
    if received != installer.size {
        let _ = tokio::fs::remove_file(&partial).await;
        return Err(UpdateError::Download(format!(
            "{received} of {} bytes arrived",
            installer.size
        )));
    }
    // Installed without the rider looking (R345): only the release's very file.
    if let Some(expected) = installer.sha256
        && hash.finish().as_ref() != expected
    {
        let _ = tokio::fs::remove_file(&partial).await;
        return Err(UpdateError::Download(
            "it is not the release's file (its SHA-256 differs)".to_owned(),
        ));
    }
    tokio::fs::rename(&partial, &path)
        .await
        .map_err(|e| failed(&e))?;
    Ok(path)
}

/// Whether the running Velorbit can install an update itself; elsewhere the rider downloads it.
/// On Linux only an AppImage in a folder the rider may change can (R268, R343).
#[must_use]
pub fn can_install() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::env::current_exe().is_ok_and(|app| linux::can_install(&app))
    }
    #[cfg(not(target_os = "linux"))]
    {
        cfg!(any(windows, target_os = "android"))
    }
}

/// The name a downloaded installer of `version` is saved as, ending as its release name does.
#[must_use]
pub fn download_name(version: Version) -> String {
    let extension = PLATFORM.split_once('.').map_or("", |(_, e)| e);
    format!("Velorbit-{version}.{extension}")
}

/// Removes what an update left beside the running Velorbit, once the new one has started: on
/// Linux an interrupted update's copy. Elsewhere the installer leaves nothing beside it.
pub fn clean_up() {
    #[cfg(target_os = "linux")]
    if let Ok(app) = std::env::current_exe() {
        linux::clean_up(&app);
    }
}

/// Starts the Velorbit an update already put in place once this one has quit (R345): on Linux
/// the replaced AppImage. Elsewhere an update is installed only as Velorbit quits.
///
/// # Errors
/// [`UpdateError::Install`] where nothing is in place to start.
pub fn start_again_when_quit() -> Result<(), UpdateError> {
    #[cfg(target_os = "linux")]
    {
        linux::start_again_when_quit()
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err(UpdateError::Install(
            "only an updated AppImage is started again".to_owned(),
        ))
    }
}

/// Starts installing `installer` over the running Velorbit, and with `restart` starting `app`
/// again afterwards; the caller quits at once. On Windows the MSI replaces Velorbit's files
/// once it has quit, and Windows asks for permission, as Velorbit is installed for all users.
/// On Linux the release's AppImage takes the place of the running one. Without `restart` it
/// is an update applied as the rider quits (R345): the new version opens next time.
///
/// # Errors
/// [`UpdateError::Install`] if the installer cannot be started or the AppImage put in place,
/// or on another system: on Android, Velorbit's Android plugin installs the APK.
pub fn install(installer: &Path, app: &Path, restart: bool) -> Result<(), UpdateError> {
    #[cfg(target_os = "linux")]
    {
        linux::install(installer, app, restart)
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// Runs without a console window flashing up.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        // `ping` waits a few seconds without needing a console (unlike `timeout`), so Velorbit
        // has quit before the installer replaces its files. `/S` keeps cmd's quoting simple.
        let then_start = if restart {
            format!(" && start \"\" \"{}\"", app.display())
        } else {
            String::new()
        };
        let script = format!(
            "/S /C \"ping -n 4 127.0.0.1 >nul & msiexec /i \"{}\" /passive /norestart{then_start}\"",
            installer.display()
        );
        std::process::Command::new("cmd")
            .raw_arg(script)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(drop)
            .map_err(|e| UpdateError::Install(e.to_string()))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (installer, app, restart);
        Err(UpdateError::Install(
            "velo^orbit installs updates itself only on Windows and Linux".to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;
    use tokio::net::TcpListener;

    /// GitHub's answer for a release, cut to what Velorbit reads.
    fn release_json(tag: &str, assets: &str) -> String {
        format!(
            r#"{{"tag_name":"{tag}","html_url":"https://github.com/hanlexon/velorbit/releases/tag/{tag}","draft":false,"prerelease":false,"assets":[{assets}]}}"#
        )
    }

    fn asset(name: &str, url: &str, size: u64) -> String {
        format!(r#"{{"name":"{name}","size":{size},"browser_download_url":"{url}"}}"#)
    }

    /// Answers each connection with the next of `answers`, an HTTP status and body.
    async fn serve(answers: Vec<(&'static str, Vec<u8>)>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let site = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            for (status, body) in answers {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0; 4096];
                let _ = socket.read(&mut request).await.unwrap();
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                socket.write_all(head.as_bytes()).await.unwrap();
                socket.write_all(&body).await.unwrap();
            }
        });
        site
    }

    #[tokio::test]
    async fn the_catalogue_is_sent_again_only_once_it_has_changed() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let site = format!("http://{}/routes.json", listener.local_addr().unwrap());
        let asked = tokio::spawn(async move {
            let mut requests = Vec::new();
            for head in [
                "200 OK\r\nETag: \"v1\"\r\nContent-Length: 2",
                "304 Not Modified\r\nContent-Length: 0",
            ] {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0; 4096];
                let read = socket.read(&mut request).await.unwrap();
                requests.push(String::from_utf8_lossy(&request[..read]).to_lowercase());
                let body = if head.starts_with("200") { "{}" } else { "" };
                let answer = format!("HTTP/1.1 {head}\r\nConnection: close\r\n\r\n{body}");
                socket.write_all(answer.as_bytes()).await.unwrap();
            }
            requests
        });

        let first = fetch_if_changed(&site, None).await.unwrap();
        let Fetched::Changed { body, tag } = first else {
            panic!("the first copy is sent: {first:?}");
        };
        let again = fetch_if_changed(&site, tag.as_deref()).await.unwrap();

        assert_eq!(body, b"{}");
        assert_eq!(tag.as_deref(), Some("\"v1\""));
        assert_eq!(again, Fetched::Unchanged);
        let requests = asked.await.unwrap();
        assert!(!requests[0].contains("if-none-match"));
        assert!(
            requests[1].contains("if-none-match: \"v1\""),
            "{}",
            requests[1]
        );
    }

    #[test]
    fn versions_compare_by_number_not_by_text() {
        let v = |text| Version::parse(text).unwrap();

        assert!(v("v0.10.0") > v("v0.9.9"));
        assert!(v("1.0.0") > v("0.42.7"));
        assert_eq!(v("v0.4.0"), v("0.4.0"));
        assert_eq!(v("0.4.0").to_string(), "0.4.0");
        assert_eq!(
            Version::parse("v0.5.0-rc.1"),
            None,
            "pre-releases are not offered"
        );
        assert_eq!(Version::parse("0.5"), None);
        assert_eq!(Version::parse("0.5.0.0"), None);
    }

    #[test]
    fn only_a_newer_release_is_an_update() {
        let release = parse_release(&release_json("v0.5.0", "")).unwrap();

        assert!(release.is_newer_than("0.4.0"));
        assert!(!release.is_newer_than("0.5.0"), "the running version");
        assert!(
            !release.is_newer_than("0.6.0"),
            "a build ahead of the release"
        );
        assert!(!release.is_newer_than("dev"), "not a release version");
    }

    #[test]
    fn the_windows_installer_is_found_among_the_assets() {
        let json = release_json(
            "v0.5.0",
            &[
                asset("Velorbit-0.5.0-windows-x86_64.zip", "https://x/zip", 1),
                asset(
                    &installer_name(Version::parse("0.5.0").unwrap()),
                    "https://x/msi",
                    130_000_000,
                ),
            ]
            .join(","),
        );

        let release = parse_release(&json).unwrap();

        assert_eq!(release.version, Version::parse("0.5.0").unwrap());
        assert!(release.page.ends_with("/releases/tag/v0.5.0"));
        assert_eq!(
            release.installer,
            Some(Installer {
                url: "https://x/msi".to_owned(),
                size: 130_000_000,
                sha256: None,
            })
        );
    }

    #[test]
    fn the_installer_named_with_the_release_version_is_taken() {
        let platform = PLATFORM;
        let both = release_json(
            "v0.5.2",
            &[
                asset(&format!("Velorbit-0.5.1-{platform}"), "https://x/old", 1),
                asset(
                    &format!("Velorbit-0.5.2-{platform}"),
                    "https://x/versioned",
                    2,
                ),
            ]
            .join(","),
        );
        let another_version = release_json(
            "v0.5.2",
            &asset(&format!("Velorbit-0.5.1-{platform}"), "https://x/old", 3),
        );

        let installer = parse_release(&both).unwrap().installer.unwrap();
        assert_eq!(installer.url, "https://x/versioned");
        assert_eq!(parse_release(&another_version).unwrap().installer, None);
    }

    #[test]
    fn each_system_takes_its_own_installer() {
        let json = release_json(
            "v0.5.1",
            &[
                asset(
                    "Velorbit-0.5.1-android-arm64.apk",
                    "https://x/apk",
                    160_000_000,
                ),
                asset(
                    "Velorbit-0.5.1-windows-x86_64.msi",
                    "https://x/msi",
                    220_000_000,
                ),
                asset(
                    "Velorbit-0.5.1-linux-x86_64.AppImage",
                    "https://x/linux-x86_64",
                    90_000_000,
                ),
                asset(
                    "Velorbit-0.5.1-linux-arm64.AppImage",
                    "https://x/linux-arm64",
                    90_000_000,
                ),
            ]
            .join(","),
        );

        let (url, name) = if cfg!(target_os = "android") {
            ("https://x/apk", "Velorbit-0.5.1.apk")
        } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
            ("https://x/linux-arm64", "Velorbit-0.5.1.AppImage")
        } else if cfg!(target_os = "linux") {
            ("https://x/linux-x86_64", "Velorbit-0.5.1.AppImage")
        } else {
            ("https://x/msi", "Velorbit-0.5.1.msi")
        };
        let installer = parse_release(&json).unwrap().installer.unwrap();
        assert_eq!(installer.url, url);
        assert_eq!(download_name(Version::parse("0.5.1").unwrap()), name);
    }

    #[test]
    fn a_release_without_an_installer_still_counts() {
        let json = release_json(
            "v0.5.0",
            &asset("Velorbit-macos-universal.zip", "https://x/m", 1),
        );

        let release = parse_release(&json).unwrap();

        assert_eq!(
            release.installer, None,
            "offered as a download page instead"
        );
    }

    #[test]
    fn answers_that_are_no_release_are_errors() {
        assert!(matches!(
            parse_release("not json"),
            Err(UpdateError::Unexpected(_))
        ));
        assert!(matches!(
            parse_release(&release_json("nightly", "")),
            Err(UpdateError::Unexpected(_))
        ));
    }

    #[tokio::test]
    async fn the_latest_release_comes_from_github() {
        let json = release_json("v0.5.0", "");
        let site = serve(vec![("200 OK", json.into_bytes())]).await;

        let release = latest_release(&site).await.unwrap();

        assert_eq!(release.version.to_string(), "0.5.0");
    }

    #[tokio::test]
    async fn an_error_status_is_unreachable() {
        let site = serve(vec![("403 Forbidden", b"{}".to_vec())]).await;

        assert!(matches!(
            latest_release(&site).await,
            Err(UpdateError::Unreachable(_))
        ));
    }

    #[tokio::test]
    async fn the_installer_is_saved_only_when_complete() {
        let dir = std::env::temp_dir().join(format!("orqwa-update-{}", std::process::id()));
        let site = serve(vec![
            ("200 OK", b"MSI!".to_vec()),
            ("200 OK", b"MS".to_vec()),
        ])
        .await;
        let installer = Installer {
            url: site.clone(),
            size: 4,
            sha256: None,
        };

        let path = download(&installer, &dir, "Velorbit-0.5.0.msi")
            .await
            .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"MSI!");
        std::fs::remove_file(&path).unwrap();

        let cut = download(&installer, &dir, "Velorbit-0.5.0.msi").await;
        assert!(matches!(cut, Err(UpdateError::Download(_))), "{cut:?}");
        assert!(
            !path.exists(),
            "nothing incomplete under the installer's name"
        );
        assert!(!dir.join("Velorbit-0.5.0.msi.part").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_release_names_its_installer_s_sha256() {
        let hex = "00".repeat(31) + "ff";
        let json = release_json(
            "v0.5.0",
            &format!(
                r#"{{"name":"{}","size":4,"browser_download_url":"https://x/i","digest":"sha256:{hex}"}}"#,
                installer_name(Version::parse("0.5.0").unwrap())
            ),
        );
        let mut expected = [0u8; 32];
        expected[31] = 0xff;

        let installer = parse_release(&json).unwrap().installer.unwrap();

        assert_eq!(installer.sha256, Some(expected));
        assert_eq!(sha256_of("md5:00"), None);
        assert_eq!(sha256_of("sha256:00"), None);
    }

    #[tokio::test]
    async fn an_installer_is_kept_only_when_it_is_the_release_s_very_file() {
        let dir = std::env::temp_dir().join(format!("orqwa-update-sha-{}", std::process::id()));
        let site = serve(vec![
            ("200 OK", b"MSI!".to_vec()),
            ("200 OK", b"MSI?".to_vec()),
        ])
        .await;
        let mut hash = sha256_hasher();
        hash.update(b"MSI!");
        let right: [u8; 32] = hash.finish().as_ref().try_into().unwrap();
        let installer = Installer {
            url: site.clone(),
            size: 4,
            sha256: Some(right),
        };

        let path = download(&installer, &dir, "Velorbit-0.5.0.msi")
            .await
            .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"MSI!");
        std::fs::remove_file(&path).unwrap();

        // The same size, other bytes: a swapped or corrupted file.
        let swapped = download(&installer, &dir, "Velorbit-0.5.0.msi").await;
        assert!(
            matches!(swapped, Err(UpdateError::Download(_))),
            "{swapped:?}"
        );
        assert!(!path.exists());
        assert!(!dir.join("Velorbit-0.5.0.msi.part").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
