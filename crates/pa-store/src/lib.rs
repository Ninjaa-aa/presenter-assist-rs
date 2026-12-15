//! The files Presenter Assist keeps: its config and, on Wayland, the saved
//! screen choice (the portal's restore token). Both are private to the user
//! (mode 600 on Unix) and written atomically.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use pa_core::RawConfig;

const APP_DIR: &str = "presenter-assist";
/// The Electron version's folder, named after its product name.
const ELECTRON_DIR: &str = "Presenter Assist";
const CONFIG_FILE: &str = "config.json";
const TOKEN_FILE: &str = "restore-token";
const CAPTURE_LOCK_FILE: &str = "capture.lock";

/// The app's folder and the files in it.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
    legacy_config: Option<PathBuf>,
}

/// The config as read, with problems to show on the card.
#[derive(Debug)]
pub struct LoadedConfig {
    pub raw: RawConfig,
    pub notes: Vec<String>,
    pub path: PathBuf,
}

impl Store {
    /// The store in the platform's config folder.
    pub fn open() -> io::Result<Self> {
        let base = config_base().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "no config folder: HOME (or APPDATA) is not set",
            )
        })?;
        Ok(Self::at(
            base.join(APP_DIR),
            Some(base.join(ELECTRON_DIR).join(CONFIG_FILE)),
        ))
    }

    /// A store in `dir`; `legacy_config` is the Electron config to import once.
    pub fn at(dir: PathBuf, legacy_config: Option<PathBuf>) -> Self {
        Self { dir, legacy_config }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn config_path(&self) -> PathBuf {
        self.dir.join(CONFIG_FILE)
    }

    /// Reads the config, creating it on first run (importing the Electron
    /// version's config if there is one) and making it private. A broken file
    /// gives defaults and a note; it is never overwritten.
    pub fn load_config(&self) -> LoadedConfig {
        let path = self.config_path();
        let mut notes = Vec::new();
        if let Err(e) = self.ensure_config(&path, &mut notes) {
            notes.push(format!("Config problem ({}): {e}", path.display()));
        }
        let raw = match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
                notes.push(format!(
                    "Config problem ({}): {e}. Using defaults.",
                    path.display()
                ));
                RawConfig::default()
            }),
            Err(e) => {
                notes.push(format!(
                    "Config problem ({}): {e}. Using defaults.",
                    path.display()
                ));
                RawConfig::default()
            }
        };
        LoadedConfig { raw, notes, path }
    }

    fn ensure_config(&self, path: &Path, notes: &mut Vec<String>) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        make_private(&self.dir, true)?;
        if path.exists() {
            return make_private(path, false);
        }
        let imported = self.legacy_config.as_deref().and_then(|legacy| {
            let raw: RawConfig = serde_json::from_str(&fs::read_to_string(legacy).ok()?).ok()?;
            notes.push(format!(
                "Imported the settings of the Electron version from {}.",
                legacy.display()
            ));
            Some(raw)
        });
        let text = serde_json::to_string_pretty(&imported.unwrap_or_else(RawConfig::template))
            .map_err(io::Error::other)?;
        write_private(path, text.as_bytes())
    }

    /// The saved screen choice, if any.
    pub fn restore_token(&self) -> Option<String> {
        let token = fs::read_to_string(self.dir.join(TOKEN_FILE)).ok()?;
        Some(token.trim().to_owned()).filter(|t| !t.is_empty())
    }

    pub fn save_restore_token(&self, token: &str) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        write_private(&self.dir.join(TOKEN_FILE), token.as_bytes())
    }

    /// Holds an exclusive lock so only one capture runs at a time, across
    /// processes. The lock is released when the returned file is dropped.
    pub fn lock_capture(&self) -> io::Result<File> {
        fs::create_dir_all(&self.dir)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join(CAPTURE_LOCK_FILE))?;
        file.lock()?;
        Ok(file)
    }
}

/// The platform's per-user config folder.
fn config_base() -> Option<PathBuf> {
    let env = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if cfg!(windows) {
        env("APPDATA")
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        env("XDG_CONFIG_HOME").or_else(|| env("HOME").map(|home| home.join(".config")))
    }
}

/// Writes `bytes` to `path` through a private temporary file and a rename,
/// so a crash leaves either the old file or the new one.
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&tmp)?;
    make_private(&tmp, false)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp, path)
}

#[cfg(unix)]
fn make_private(path: &Path, is_dir: bool) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if is_dir { 0o700 } else { 0o600 };
    if fs::metadata(path)?.permissions().mode() & 0o777 != mode {
        fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn make_private(_path: &Path, _is_dir: bool) -> io::Result<()> {
    // On Windows the profile folder is already private to the user.
    Ok(())
}
