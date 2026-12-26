//! Where settings and downloaded data live.

use std::path::PathBuf;

/// Points all files somewhere else. Used by tests.
pub const HOME_VAR: &str = "PADVOID_HOME";

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn base(windows: &str, xdg: &str, fallback: &str) -> Option<PathBuf> {
    if cfg!(windows) {
        Some(var(windows)?.join("PadVoid"))
    } else {
        Some(var(xdg).or_else(|| Some(var("HOME")?.join(fallback)))?.join("padvoid"))
    }
}

pub fn config() -> Option<PathBuf> {
    var(HOME_VAR).or_else(|| base("APPDATA", "XDG_CONFIG_HOME", ".config"))
}

pub fn cache() -> Option<PathBuf> {
    var(HOME_VAR).or_else(|| base("LOCALAPPDATA", "XDG_CACHE_HOME", ".cache")).map(|p| p.join("cache"))
}

/// Replaces a file in one step, so that a reader never sees half of it.
pub fn write(path: &PathBuf, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}
