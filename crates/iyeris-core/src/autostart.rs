//! Start IYERIS when the user logs in (v3 used `tauri-plugin-autostart` with `--minimized`).
//!
//! - macOS: a LaunchAgent plist at `~/Library/LaunchAgents/run.rosie.iyeris.plist`, the same
//!   label and file the Tauri plugin wrote, so a v3 entry is recognised and replaced.
//! - Linux: an XDG autostart entry at `~/.config/autostart/iyeris.desktop`.
//! - Windows: the `IYERIS` value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
//!
//! # Failure modes
//!
//! 1. The entry launches a stale or relative executable path: the entry always holds the
//!    absolute path of the running executable, quoted where the format needs it.
//! 2. Login opens a full window instead of starting minimized: every entry passes `--minimized`.
//! 3. Disabling leaves the entry behind, or enabling twice writes two entries: the file or value
//!    name is fixed, enabling overwrites it and disabling removes it (missing is not an error).
//! 4. A v3 entry with another executable path reports "enabled" but launches v3: status compares
//!    the recorded program with the current executable and reports `stale`.
//! 5. Writing fails half way and leaves a corrupt entry: files are written to a temporary file
//!    in the same directory and renamed into place.
//! 6. Paths with spaces or XML/desktop-entry special characters break the entry: values are
//!    escaped for plist XML and quoted for desktop-entry `Exec`.

use std::path::{Path, PathBuf};

use crate::error::CoreError;

/// The launch argument that starts IYERIS hidden to the tray or minimized.
pub const MINIMIZED_ARG: &str = "--minimized";
/// LaunchAgent label and file stem used by v3's autostart plugin.
pub const LAUNCH_AGENT_LABEL: &str = "run.rosie.iyeris";
/// Windows Run value name and XDG desktop entry stem.
pub const ENTRY_NAME: &str = "IYERIS";

/// Whether login start is on, and whether the entry points at this executable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutostartStatus {
    Disabled,
    Enabled,
    /// An entry exists but launches another executable (for example v3).
    Stale,
}

/// Where per-user autostart entries live. `home` is the user's home directory; fixtures pass an
/// isolated one.
pub fn entry_path(home: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        home.join("Library/LaunchAgents")
            .join(format!("{LAUNCH_AGENT_LABEL}.plist"))
    } else {
        home.join(".config/autostart").join("iyeris.desktop")
    }
}

/// Turns login start on or off for `executable`.
pub fn set_autostart(home: &Path, executable: &Path, enabled: bool) -> Result<(), CoreError> {
    #[cfg(target_os = "windows")]
    {
        let _ = home;
        return windows_set(executable, enabled);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let path = entry_path(home);
        if !enabled {
            return match std::fs::remove_file(&path) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(source) => Err(CoreError::Io {
                    path: Some(path),
                    source,
                }),
            };
        }
        let contents = if cfg!(target_os = "macos") {
            launch_agent_plist(executable)
        } else {
            desktop_entry(executable)
        };
        write_atomically(&path, &contents)
    }
}

/// Reports whether login start is on for `executable`.
pub fn get_autostart(home: &Path, executable: &Path) -> AutostartStatus {
    #[cfg(target_os = "windows")]
    {
        let _ = home;
        return windows_get(executable);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let Ok(contents) = std::fs::read_to_string(entry_path(home)) else {
            return AutostartStatus::Disabled;
        };
        let expected = if cfg!(target_os = "macos") {
            format!(
                "<string>{}</string>",
                xml_escape(&executable.to_string_lossy())
            )
        } else {
            format!("Exec={}", desktop_exec(executable))
        };
        if contents.contains(&expected) {
            AutostartStatus::Enabled
        } else {
            AutostartStatus::Stale
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn launch_agent_plist(executable: &Path) -> String {
    let program = xml_escape(&executable.to_string_lossy());
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{LAUNCH_AGENT_LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{program}</string>
    <string>{MINIMIZED_ARG}</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
</dict>
</plist>
"#
    )
}

#[cfg(not(target_os = "windows"))]
fn desktop_entry(executable: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nVersion=1.0\nName={ENTRY_NAME}\nComment=Start IYERIS at login\nExec={}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        desktop_exec(executable)
    )
}

/// The `Exec` value: the quoted executable plus `--minimized` (desktop-entry quoting rules).
#[cfg(not(target_os = "windows"))]
fn desktop_exec(executable: &Path) -> String {
    let path = executable.to_string_lossy();
    let mut quoted = String::with_capacity(path.len() + 2);
    quoted.push('"');
    for character in path.chars() {
        if matches!(character, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(character);
    }
    quoted.push('"');
    format!("{quoted} {MINIMIZED_ARG}")
}

#[cfg(not(target_os = "windows"))]
fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(not(target_os = "windows"))]
fn write_atomically(path: &Path, contents: &str) -> Result<(), CoreError> {
    let io = |source| CoreError::Io {
        path: Some(path.to_path_buf()),
        source,
    };
    let parent = path
        .parent()
        .ok_or_else(|| CoreError::InvalidPath("Autostart entry has no parent folder".into()))?;
    std::fs::create_dir_all(parent).map_err(io)?;
    let temp = parent.join(format!(
        ".{}.tmp-{}",
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        std::process::id()
    ));
    std::fs::write(&temp, contents).map_err(io)?;
    std::fs::rename(&temp, path).map_err(|source| {
        let _ = std::fs::remove_file(&temp);
        io(source)
    })
}

#[cfg(target_os = "windows")]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(target_os = "windows")]
fn windows_command(executable: &Path) -> String {
    format!("\"{}\" {MINIMIZED_ARG}", executable.to_string_lossy())
}

#[cfg(target_os = "windows")]
fn windows_set(executable: &Path, enabled: bool) -> Result<(), CoreError> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let message = |error: std::io::Error| CoreError::Message(format!("Autostart: {error}"));
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(RUN_KEY)
        .map_err(message)?;
    if enabled {
        key.set_value(ENTRY_NAME, &windows_command(executable))
            .map_err(message)
    } else {
        match key.delete_value(ENTRY_NAME) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(message(error)),
        }
    }
}

#[cfg(target_os = "windows")]
fn windows_get(executable: &Path) -> AutostartStatus {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY) else {
        return AutostartStatus::Disabled;
    };
    match key.get_value::<String, _>(ENTRY_NAME) {
        Ok(value) if value == windows_command(executable) => AutostartStatus::Enabled,
        Ok(_) => AutostartStatus::Stale,
        Err(_) => AutostartStatus::Disabled,
    }
}
