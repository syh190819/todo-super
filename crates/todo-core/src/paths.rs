//! Data-directory resolution shared by the desktop app and the headless
//! (uTools) backend. The first writable candidate wins, so one non-writable
//! location (locked-down roaming profile, sandboxed launcher, ...) can never
//! stop the app from starting.

use std::path::{Path, PathBuf};

/// Ordered candidates. `TODO_SUPER_DATA_DIR` pins the location when set.
pub fn data_dir_candidates() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut push = |p: PathBuf| {
        if !p.as_os_str().is_empty() && !out.iter().any(|x| x == &p) {
            out.push(p);
        }
    };
    if let Ok(v) = std::env::var("TODO_SUPER_DATA_DIR") {
        if !v.trim().is_empty() {
            push(PathBuf::from(v));
        }
    }
    if let Some(d) = dirs::data_dir() {
        push(d.join("TodoSuper"));
    }
    if let Some(d) = dirs::data_local_dir() {
        push(d.join("TodoSuper"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            push(dir.join("TodoSuperData"));
        }
    }
    push(std::env::temp_dir().join("TodoSuperData"));
    out
}

/// True when `dir` can be created and a file can actually be written in it.
pub fn is_writable_dir(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(format!(".write-probe-{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(mut f) => {
            use std::io::Write;
            let ok = writeln!(f, "ok").is_ok();
            drop(f);
            let _ = std::fs::remove_file(&probe);
            ok
        }
        Err(_) => {
            let _ = std::fs::remove_file(&probe);
            false
        }
    }
}

/// The directory the app would normally use (roaming profile or the env
/// override). Used only for diagnostics.
pub fn primary_data_dir() -> Option<PathBuf> {
    if let Ok(v) = std::env::var("TODO_SUPER_DATA_DIR") {
        if !v.trim().is_empty() {
            return Some(PathBuf::from(v));
        }
    }
    dirs::data_dir().map(|d| d.join("TodoSuper"))
}

/// Resolve a writable data directory, falling back through
/// roaming → local app data → portable (next to the exe) → temp.
pub fn resolve_data_dir() -> Result<PathBuf, String> {
    let cands = data_dir_candidates();
    let mut tried: Vec<String> = Vec::new();
    for c in &cands {
        if is_writable_dir(c) {
            return Ok(c.clone());
        }
        tried.push(c.to_string_lossy().to_string());
    }
    Err(format!(
        "找不到可写的数据目录（已尝试：{}）。请设置环境变量 TODO_SUPER_DATA_DIR 指向一个可写文件夹后重试。",
        tried.join("；")
    ))
}
