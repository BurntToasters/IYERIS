//! Update checks and (not yet field-tested) self-install, compatible with v3's Tauri updater.
//!
//! v3 published static manifests per target on GitHub Releases and signed every package with
//! minisign. v4 keeps all of that so existing releases, the release key and the app identifier
//! carry over unchanged:
//!
//! - Manifest: `{base}/latest-{target}-{arch}.json`, where `target` is `darwin`, `linux` or
//!   `windows`, with `-beta` appended on the beta channel, and `arch` is Rust's target arch
//!   (`x86_64`, `aarch64`, `i686`, `armv7`). `base` defaults to the latest-release download URL.
//! - Manifest body (Tauri static format): `{ "version", "notes", "pub_date",
//!   "platforms": { "<target>-<arch>": { "url", "signature" } } }`.
//! - Signature: the `signature` field is base64 of a minisign signature file; the public key is
//!   [`TAURI_UPDATER_PUBLIC_KEY`], copied from v3's `tauri.conf.json` (key id FC764C3FA4D05D63).
//!
//! # Failure modes
//!
//! 1. The beta channel reads the stable manifest or the reverse: [`manifest_url`] derives the
//!    target from the channel and the installed version exactly as v3's `getCheckTarget` did.
//! 2. A store, Flatpak or MSI install offers a self-update: [`check_for_updates`] returns the
//!    store message from [`StoreInstall`] before any request.
//! 3. A newer-looking but malformed version (or a downgrade) is offered: versions are compared
//!    as semver and only a strictly greater version counts.
//! 4. The manifest lacks this platform: the check reports no download URL instead of guessing.
//! 5. A tampered or unsigned package is installed: [`verify_signature`] must accept the bytes
//!    with the pinned key before [`install_update`] touches the installation.
//! 6. A hung server blocks forever: requests have connect and overall timeouts.
//! 7. A huge or endless response exhausts memory: manifests are capped at 1 MiB and packages at
//!    1 GiB while downloading.
//! 8. Tests reach the network: a `base` that is a local folder is read from disk.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::settings_v4::UpdateChannel;

/// v3's minisign public key (`plugins.updater.pubkey` in `src-tauri/tauri.conf.json`).
pub const TAURI_UPDATER_PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEZDNzY0QzNGQTREMDVENjMKUldSalhkQ2tQMHgyL0Q1MzVEckJXU05jS0ZMa2lqOGdGZnoxTHpYL1J5Y2JhdFVwNzY1bmFreEIK";
/// Where `latest-*.json` manifests live (v3's first updater endpoint).
pub const DEFAULT_MANIFEST_BASE: &str =
    "https://github.com/BurntToasters/IYERIS/releases/latest/download";
/// The release page a "Download" button opens.
pub const RELEASES_PAGE: &str = "https://github.com/BurntToasters/IYERIS/releases";

const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAX_PACKAGE_BYTES: u64 = 1024 * 1024 * 1024;

/// An install whose updates someone else manages. v3 showed these messages verbatim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreInstall {
    Flatpak,
    MacAppStore,
    MicrosoftStore,
    Msi,
}

impl StoreInstall {
    pub fn detect(mas_feature_enabled: bool) -> Option<Self> {
        if crate::system::is_flatpak() {
            Some(Self::Flatpak)
        } else if crate::system::is_mas(mas_feature_enabled) {
            Some(Self::MacAppStore)
        } else if crate::system::is_ms_store() {
            Some(Self::MicrosoftStore)
        } else if crate::system::is_msi() {
            Some(Self::Msi)
        } else {
            None
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::Flatpak => "Updates are managed by Flatpak. Run: flatpak update run.rosie.iyeris",
            Self::MacAppStore => "Updates are managed by the Mac App Store.",
            Self::MicrosoftStore => "Updates are managed by the Microsoft Store.",
            Self::Msi => {
                "This is an enterprise installation. Updates are managed by your IT administrator. To enable auto-updates, uninstall the MSI version and install the regular version from the website."
            }
        }
    }
}

/// The outcome of one check.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub is_beta: bool,
    pub notes: Option<String>,
    /// The package for this platform, when the manifest lists one.
    pub download_url: Option<String>,
    pub signature: Option<String>,
    /// Set instead of a check for store-managed installs.
    pub store_message: Option<String>,
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    platforms: std::collections::BTreeMap<String, PlatformEntry>,
}

#[derive(Deserialize)]
struct PlatformEntry {
    url: String,
    signature: String,
}

/// True for prerelease builds, as v3's `/-(beta|alpha|rc)/i` test.
pub fn is_prerelease(version: &str) -> bool {
    let lower = version.to_ascii_lowercase();
    ["-beta", "-alpha", "-rc"]
        .iter()
        .any(|marker| lower.contains(marker))
}

/// v3 `isCheckingBetaChannel`.
pub fn uses_beta_channel(channel: UpdateChannel, current_version: &str) -> bool {
    match channel {
        UpdateChannel::Beta => true,
        UpdateChannel::Stable => false,
        UpdateChannel::Auto => is_prerelease(current_version),
    }
}

/// Tauri's target name for this OS.
pub fn os_target() -> &'static str {
    if cfg!(target_os = "macos") {
        "darwin"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    }
}

/// Tauri's arch name for this build.
pub fn arch_target() -> &'static str {
    match std::env::consts::ARCH {
        "x86" => "i686",
        "arm" => "armv7",
        other => other,
    }
}

/// The manifest file name for a channel, e.g. `latest-darwin-beta-aarch64.json`.
pub fn manifest_name(beta: bool) -> String {
    let target = if beta {
        format!("{}-beta", os_target())
    } else {
        os_target().to_string()
    };
    format!("latest-{target}-{}.json", arch_target())
}

/// The manifest location under `base` (a URL or, for fixtures, a local folder).
pub fn manifest_url(base: &str, beta: bool) -> String {
    format!("{}/{}", base.trim_end_matches('/'), manifest_name(beta))
}

fn is_remote(location: &str) -> bool {
    location.starts_with("https://") || location.starts_with("http://")
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(60)))
        .user_agent(concat!("IYERIS/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn read_capped(reader: impl Read, cap: u64, what: &str) -> Result<Vec<u8>, CoreError> {
    let mut bytes = Vec::new();
    reader
        .take(cap + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| CoreError::Message(format!("Could not read the {what}: {error}")))?;
    if bytes.len() as u64 > cap {
        return Err(CoreError::Message(format!("The {what} is too large")));
    }
    Ok(bytes)
}

fn fetch(location: &str, cap: u64, what: &str) -> Result<Vec<u8>, CoreError> {
    if !is_remote(location) {
        let file = std::fs::File::open(location)
            .map_err(|error| CoreError::Message(format!("Could not open the {what}: {error}")))?;
        return read_capped(file, cap, what);
    }
    let response = agent()
        .get(location)
        .call()
        .map_err(|error| CoreError::Message(format!("Could not download the {what}: {error}")))?;
    read_capped(response.into_body().into_reader(), cap, what)
}

/// Reads the channel's manifest and compares it with `current_version`. Blocking; call it from
/// `spawn_blocking`. `base` overrides [`DEFAULT_MANIFEST_BASE`].
pub fn check_for_updates(
    channel: UpdateChannel,
    current_version: &str,
    base: Option<&str>,
    store: Option<StoreInstall>,
) -> Result<UpdateCheck, CoreError> {
    let is_beta = uses_beta_channel(channel, current_version);
    if let Some(store) = store {
        return Ok(UpdateCheck {
            current_version: current_version.to_string(),
            latest_version: current_version.to_string(),
            has_update: false,
            is_beta,
            notes: None,
            download_url: None,
            signature: None,
            store_message: Some(store.message().to_string()),
        });
    }
    let location = manifest_url(base.unwrap_or(DEFAULT_MANIFEST_BASE), is_beta);
    let bytes = fetch(&location, MAX_MANIFEST_BYTES, "update manifest")?;
    parse_manifest(&bytes, current_version, is_beta)
}

/// Parses a Tauri static manifest. Split out so the format is checked without a network.
pub fn parse_manifest(
    bytes: &[u8],
    current_version: &str,
    is_beta: bool,
) -> Result<UpdateCheck, CoreError> {
    let manifest: Manifest = serde_json::from_slice(bytes)
        .map_err(|error| CoreError::Message(format!("The update manifest is invalid: {error}")))?;
    let latest =
        semver::Version::parse(manifest.version.trim_start_matches('v')).map_err(|error| {
            CoreError::Message(format!("The update manifest version is invalid: {error}"))
        })?;
    let current =
        semver::Version::parse(current_version.trim_start_matches('v')).map_err(|error| {
            CoreError::Message(format!("The installed version is invalid: {error}"))
        })?;
    let key = format!("{}-{}", os_target(), arch_target());
    let beta_key = format!("{}-beta-{}", os_target(), arch_target());
    let entry = manifest
        .platforms
        .get(&key)
        .or_else(|| manifest.platforms.get(&beta_key));
    Ok(UpdateCheck {
        current_version: current_version.to_string(),
        latest_version: latest.to_string(),
        has_update: latest > current,
        is_beta,
        notes: manifest.notes.filter(|notes| !notes.trim().is_empty()),
        download_url: entry.map(|entry| entry.url.clone()),
        signature: entry.map(|entry| entry.signature.clone()),
        store_message: None,
    })
}

/// Checks `bytes` against a Tauri-format `signature` (base64 of a minisign signature file) with
/// `public_key` (base64 of a minisign public key file), as `tauri-plugin-updater` did.
pub fn verify_signature(bytes: &[u8], signature: &str, public_key: &str) -> Result<(), CoreError> {
    let decode = |value: &str, what: &str| -> Result<String, CoreError> {
        let raw = base64::engine::general_purpose::STANDARD
            .decode(value.trim())
            .map_err(|error| CoreError::Message(format!("The {what} is not base64: {error}")))?;
        String::from_utf8(raw).map_err(|_| CoreError::Message(format!("The {what} is not text")))
    };
    let key_text = decode(public_key, "update public key")?;
    let signature_text = decode(signature, "update signature")?;
    let key = minisign_verify::PublicKey::decode(&key_text).map_err(|error| {
        CoreError::Message(format!("The update public key is invalid: {error}"))
    })?;
    let signature = minisign_verify::Signature::decode(&signature_text)
        .map_err(|error| CoreError::Message(format!("The update signature is invalid: {error}")))?;
    key.verify(bytes, &signature, false).map_err(|error| {
        CoreError::Message(format!(
            "The update package signature does not match: {error}"
        ))
    })
}

/// Downloads the package for `check` into `dir` and verifies it. Blocking. Returns the file.
///
/// Not yet exercised against a real signed release; see the module notes.
pub fn download_update(check: &UpdateCheck, dir: &Path) -> Result<PathBuf, CoreError> {
    let url = check
        .download_url
        .as_deref()
        .ok_or_else(|| CoreError::Message("No update package for this platform".into()))?;
    let signature = check
        .signature
        .as_deref()
        .ok_or_else(|| CoreError::Message("The update package is not signed".into()))?;
    let bytes = fetch(url, MAX_PACKAGE_BYTES, "update package")?;
    verify_signature(&bytes, signature, TAURI_UPDATER_PUBLIC_KEY)?;
    let name = url
        .rsplit('/')
        .next()
        .filter(|name| !name.is_empty() && !name.contains(['\\', ':']))
        .unwrap_or("iyeris-update");
    std::fs::create_dir_all(dir).map_err(|source| CoreError::Io {
        path: Some(dir.to_path_buf()),
        source,
    })?;
    let path = dir.join(name);
    std::fs::write(&path, &bytes).map_err(|source| CoreError::Io {
        path: Some(path.clone()),
        source,
    })?;
    Ok(path)
}

/// Installs a verified package the way Tauri's updater did. Not yet field-tested:
///
/// - macOS: `.app.tar.gz` is unpacked next to the running bundle and swapped in.
/// - Windows: an NSIS `-setup.exe` runs with `/P /R` (passive, relaunch) and IYERIS exits.
/// - Linux: an `.AppImage` replaces `$APPIMAGE`; other Linux installs are not self-updated.
pub fn install_update(package: &Path, current_exe: &Path) -> Result<(), CoreError> {
    let name = package
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if cfg!(target_os = "macos") && name.ends_with(".app.tar.gz") {
        return install_macos_bundle(package, current_exe);
    }
    if cfg!(target_os = "windows") && name.ends_with(".exe") {
        std::process::Command::new(package)
            .args(["/P", "/R"])
            .spawn()
            .map_err(|error| {
                CoreError::Message(format!("Could not start the installer: {error}"))
            })?;
        return Ok(());
    }
    if cfg!(target_os = "linux") && name.ends_with(".appimage") {
        let target = std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .ok_or_else(|| CoreError::Message("Only AppImage installs update themselves".into()))?;
        return replace_file(package, &target);
    }
    Err(CoreError::Message(format!(
        "This update package type is not supported here: {name}"
    )))
}

fn install_macos_bundle(package: &Path, current_exe: &Path) -> Result<(), CoreError> {
    // current_exe is .../IYERIS.app/Contents/MacOS/iyeris
    let bundle = current_exe
        .ancestors()
        .find(|path| path.extension().is_some_and(|extension| extension == "app"))
        .ok_or_else(|| CoreError::Message("IYERIS is not running from an app bundle".into()))?
        .to_path_buf();
    let parent = bundle
        .parent()
        .ok_or_else(|| CoreError::Message("The app bundle has no parent folder".into()))?;
    let staging = tempfile::Builder::new()
        .prefix(".iyeris-update-")
        .tempdir_in(parent)
        .map_err(|error| CoreError::Message(format!("Could not stage the update: {error}")))?;
    let file = std::fs::File::open(package).map_err(|source| CoreError::Io {
        path: Some(package.to_path_buf()),
        source,
    })?;
    tar::Archive::new(flate2::read::GzDecoder::new(file))
        .unpack(staging.path())
        .map_err(|error| CoreError::Message(format!("Could not unpack the update: {error}")))?;
    let new_bundle = std::fs::read_dir(staging.path())
        .map_err(|error| CoreError::Message(format!("Could not read the update: {error}")))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|extension| extension == "app"))
        .ok_or_else(|| CoreError::Message("The update does not contain an app bundle".into()))?;
    let backup = parent.join(format!(
        ".{}.previous",
        bundle
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    ));
    let _ = std::fs::remove_dir_all(&backup);
    std::fs::rename(&bundle, &backup).map_err(|error| {
        CoreError::Message(format!("Could not move the old app aside: {error}"))
    })?;
    if let Err(error) = std::fs::rename(&new_bundle, &bundle) {
        let _ = std::fs::rename(&backup, &bundle);
        return Err(CoreError::Message(format!(
            "Could not put the new app in place: {error}"
        )));
    }
    let _ = std::fs::remove_dir_all(&backup);
    Ok(())
}

fn replace_file(source: &Path, target: &Path) -> Result<(), CoreError> {
    let staged = target.with_extension("update");
    std::fs::copy(source, &staged)
        .map_err(|error| CoreError::Message(format!("Could not stage the update: {error}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755));
    }
    std::fs::rename(&staged, target).map_err(|error| {
        let _ = std::fs::remove_file(&staged);
        CoreError::Message(format!("Could not replace the app: {error}"))
    })
}
