//! Desktop self-update bridge.
//!
//! The network/download/transactional file-swap implementation lives in the
//! shipped `update.ps1` (Windows PowerShell 5.1 is present on every supported
//! Windows 10/11 machine, so updating needs no extra runtime or crate).
//! This module only locates and launches that audited script beside the running
//! desktop executable and parses its single JSON result.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

fn powershell() -> Command {
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: never flash a console
    }
    cmd
}

fn script_beside(exe_dir: &Path) -> Result<PathBuf, String> {
    let script = exe_dir.join("update.ps1");
    if script.is_file() {
        Ok(script)
    } else {
        Err("未找到同目录的 update.ps1；自动更新仅随安装版/发布包提供".to_string())
    }
}

fn parse_result(stdout: &[u8], stderr: &[u8]) -> Result<Value, String> {
    let text = String::from_utf8_lossy(stdout);
    let line = text.lines().rev().find(|l| l.trim_start().starts_with('{'));
    let value: Value = line
        .and_then(|l| serde_json::from_str(l.trim()).ok())
        .ok_or_else(|| {
            let detail = String::from_utf8_lossy(stderr);
            let detail = detail.trim();
            if detail.is_empty() {
                format!("更新脚本没有返回有效结果：{}", text.trim().chars().take(300).collect::<String>())
            } else {
                format!("更新脚本执行失败：{}", detail.chars().take(300).collect::<String>())
            }
        })?;
    if value.get("ok").and_then(Value::as_bool) == Some(false) {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("更新失败（未提供原因）")
            .to_string());
    }
    Ok(value)
}

/// Ask the updater to read the latest release (does not download or write files).
pub fn check_for_update() -> Result<Value, String> {
    let exe_dir = std::env::current_exe()
        .map_err(|e| format!("无法定位当前程序：{e}"))?
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "无法定位程序目录".to_string())?;
    let script = script_beside(&exe_dir)?;
    let output = powershell()
        .arg("-File").arg(&script)
        .args(["-Mode", "check", "-InstallDir"]).arg(&exe_dir)
        .output()
        .map_err(|e| format!("无法启动更新检查：{e}"))?;
    if !output.status.success() {
        return Err(parse_result(&output.stdout, &output.stderr)
            .err()
            .unwrap_or_else(|| "更新检查失败".to_string()));
    }
    parse_result(&output.stdout, &output.stderr)
}

/// Start the verified download + staged swap in a detached updater process.
/// The script waits for this process to exit (or ends it after a timeout).
pub fn start_update() -> Result<Value, String> {
    let exe_dir = std::env::current_exe()
        .map_err(|e| format!("无法定位当前程序：{e}"))?
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "无法定位程序目录".to_string())?;
    let script = script_beside(&exe_dir)?;
    let mut cmd = powershell();
    cmd.arg("-File").arg(&script)
        .args(["-Mode", "apply", "-InstallDir"]).arg(&exe_dir)
        .args(["-WaitPid", &std::process::id().to_string()]);
    if cfg!(windows) {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000 | 0x0000_0002); // no window, new process group
    }
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let child = cmd.spawn().map_err(|e| format!("无法启动更新程序：{e}"))?;
    Ok(json!({
        "ok": true, "started": true, "pid": child.id(),
        "message": "更新程序已启动：将下载、校验 SHA-256、替换文件并重启。应用会在安装阶段自动退出。"
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn result_parser_accepts_last_json_line_and_reports_failures() {
        let ok = parse_result(b"progress\n{\"ok\":true,\"available\":true}\n", b"").unwrap();
        assert_eq!(ok["available"], true);
        let err = parse_result(b"{\"ok\":false,\"error\":\"checksum mismatch\"}\n", b"").unwrap_err();
        assert!(err.contains("checksum mismatch"));
        assert!(parse_result(b"", b"boom").unwrap_err().contains("boom"));
    }

    #[test]
    fn missing_script_is_reported_without_panicking() {
        let dir = std::env::temp_dir().join(format!("todosuper-no-update-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(script_beside(&dir).unwrap_err().contains("update.ps1"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
