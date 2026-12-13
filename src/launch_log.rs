//! Plain-text launch record in ~/Library/Logs/ACA/ACA.log.
//!
//! A Finder-launched app has no visible stderr. When ACA quits or never shows
//! its window, this file says how far startup got and why, so someone on
//! another Mac can send it instead of guessing.
use std::{io::Write, path::PathBuf};

const LIMIT: u64 = 256 * 1024;

pub fn path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Logs/ACA/ACA.log"))
}

/// Best effort: logging must never stop ACA from opening.
pub fn write(line: &str) {
    let Some(path) = path() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > LIMIT) {
        let _ = std::fs::rename(&path, path.with_extension("log.old"));
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        let _ = writeln!(file, "[{stamp}] {line}");
    }
}

/// Record the launch and route panics to the log as well as stderr.
pub fn start() {
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "unknown".into());
    write(&format!(
        "launch build={} pid={} exe={exe}",
        option_env!("ACA_BUILD_ID").unwrap_or("unpackaged"),
        std::process::id(),
    ));
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write(&format!("panic: {info}"));
        default(info);
    }));
}
