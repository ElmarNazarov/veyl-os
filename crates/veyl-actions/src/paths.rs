use crate::{ActionError, Result};
use std::path::PathBuf;

/// Every place the actions read or write.
#[derive(Debug, Clone)]
pub struct Paths {
    pub home: PathBuf,
    /// `~/.local/share`
    pub data_home: PathBuf,
    /// New projects are created here.
    pub projects: PathBuf,
    pub runtime_dir: PathBuf,
    /// Folders with desktop entries that do not belong to the user, best first.
    pub system_applications: Vec<PathBuf>,
    /// `$WAYLAND_DISPLAY`. If unset, the first socket in `runtime_dir` is used.
    pub wayland_display: Option<String>,
    /// `$DISPLAY`
    pub x_display: Option<String>,
}

impl Paths {
    pub fn new(home: impl Into<PathBuf>, runtime_dir: impl Into<PathBuf>) -> Self {
        let home = home.into();
        Self {
            data_home: home.join(".local/share"),
            projects: home.join("Projects"),
            home,
            runtime_dir: runtime_dir.into(),
            system_applications: [
                "/var/lib/flatpak/exports/share/applications",
                "/usr/local/share/applications",
                "/usr/share/applications",
            ]
            .map(PathBuf::from)
            .to_vec(),
            wayland_display: None,
            x_display: None,
        }
    }

    pub fn from_env() -> Result<Self> {
        let dir = |key: &str| {
            std::env::var_os(key)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        let missing = |key: &str| ActionError::invalid(format!("{key} is not set"));
        let mut paths = Self::new(
            dir("HOME").ok_or_else(|| missing("HOME"))?,
            dir("XDG_RUNTIME_DIR").ok_or_else(|| missing("XDG_RUNTIME_DIR"))?,
        );
        if let Some(data_home) = dir("XDG_DATA_HOME") {
            paths.data_home = data_home;
        }
        paths.wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
        paths.x_display = std::env::var("DISPLAY").ok();
        Ok(paths)
    }

    pub fn applications(&self) -> PathBuf {
        self.data_home.join("applications")
    }

    pub fn flatpak(&self) -> PathBuf {
        self.data_home.join("flatpak")
    }

    pub fn windows(&self) -> PathBuf {
        self.data_home.join("veyl/windows")
    }
}
