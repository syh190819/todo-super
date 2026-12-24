//! Windows native toast notifications for TodoSuper.
//!
//! TodoSuper is an unpackaged Win32 desktop app. Windows will only show WinRT
//! toasts for such an app when:
//!   1. the process has an explicit AppUserModelID (set in `main`), and
//!   2. a Start Menu shortcut is registered with the same AppUserModelID.
//!
//! The installer/updater writes PKEY_AppUserModel_ID onto the shortcut; this
//! module owns the runtime side and maps every failure to a stable reason code
//! that can be written to the log and shown by the "test notification" button.

use windows::core::HSTRING;
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{NotificationSetting, ToastNotification, ToastNotificationManager};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

pub const APP_USER_MODEL_ID: &str = "TodoSuper.Desktop";

/// Maximum characters kept for each toast text field (WinRT limits are 200).
const MAX_TITLE_CHARS: usize = 100;
const MAX_BODY_CHARS: usize = 200;

#[derive(Debug, Clone)]
pub struct NotifyResult {
    pub ok: bool,
    /// Stable machine-readable code: `SHOWN` on success or `TOAST_*` on failure.
    pub code: String,
    /// Human-readable explanation (may change; never parse it).
    pub message: String,
}

impl NotifyResult {
    fn success() -> Self {
        Self {
            ok: true,
            code: "SHOWN".to_string(),
            message: "Windows accepted the notification.".to_string(),
        }
    }

    fn failure(code: &str, message: impl Into<String>) -> Self {
        Self {
            ok: false,
            code: code.to_string(),
            message: message.into(),
        }
    }

    /// Compact form used in reminder log lines: `TOAST_SHOW_FAILED_0x80004005`.
    pub fn log_reason(&self) -> String {
        if self.ok {
            self.code.clone()
        } else {
            format!("{} ({})", self.code, self.message)
        }
    }
}

fn truncate_chars(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

/// Escape text for an XML text node and drop control characters that make
/// `XmlDocument.LoadXml` reject the whole payload.
fn xml_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 16);
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' => out.push('\t'),
            '\n' => out.push('\n'),
            '\r' => out.push('\r'),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Build the toast XML separately so escaping can be unit tested without WinRT.
pub fn build_toast_xml(title: &str, body: &str) -> String {
    let title = xml_escape(&truncate_chars(title, MAX_TITLE_CHARS));
    let body = xml_escape(&truncate_chars(body, MAX_BODY_CHARS));
    format!(
        "<toast duration=\"long\"><visual><binding template=\"ToastText02\"><text>{title}</text><text>{body}</text></binding></visual></toast>"
    )
}

fn setting_failure(setting: NotificationSetting) -> NotifyResult {
    match setting {
        NotificationSetting::DisabledForApplication => NotifyResult::failure(
            "TOAST_DISABLED_FOR_APP",
            "Notifications are disabled for TodoSuper in Windows settings (or the app registration is missing).",
        ),
        NotificationSetting::DisabledForUser => NotifyResult::failure(
            "TOAST_DISABLED_FOR_USER",
            "Notifications are turned off for this Windows user.",
        ),
        NotificationSetting::DisabledByGroupPolicy => NotifyResult::failure(
            "TOAST_DISABLED_BY_POLICY",
            "Notifications are blocked by Windows group policy.",
        ),
        NotificationSetting::DisabledByManifest => NotifyResult::failure(
            "TOAST_DISABLED_BY_MANIFEST",
            "Notifications are blocked by the application manifest.",
        ),
        other => NotifyResult::failure(
            "TOAST_DISABLED_UNKNOWN",
            format!("Windows reports notifications are disabled (setting code {}).", other.0),
        ),
    }
}

fn hr_hex(err: &windows::core::Error) -> String {
    format!("0x{:08X}", err.code().0 as u32)
}

/// WinRT toast activation is not available to processes below medium
/// integrity.  Builds published inside an integrity-labelled (for example
/// low-integrity sandbox) directory inherit that label, and Windows launches
/// them at low integrity even when the shortcut is started from Explorer.
///
/// The raw integrity RID is kept separate from the Win32 query so the
/// threshold is unit-testable without changing the test process token.
#[cfg(windows)]
fn integrity_rid_is_low(rid: u32) -> bool {
    rid < 0x2000 // SECURITY_MANDATORY_MEDIUM_RID
}

#[cfg(windows)]
fn current_integrity_rid() -> Option<u32> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{
        GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenIntegrityLevel,
        TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut needed = 0u32;
        GetTokenInformation(
            token,
            TokenIntegrityLevel,
            std::ptr::null_mut(),
            0,
            &mut needed,
        );
        if needed == 0 {
            CloseHandle(token);
            return None;
        }
        let mut buffer = vec![0u8; needed as usize];
        let ok = GetTokenInformation(
            token,
            TokenIntegrityLevel,
            buffer.as_mut_ptr() as *mut core::ffi::c_void,
            needed,
            &mut needed,
        );
        CloseHandle(token);
        if ok == 0 {
            return None;
        }
        let label = &*(buffer.as_ptr() as *const TOKEN_MANDATORY_LABEL);
        let count = *GetSidSubAuthorityCount(label.Label.Sid);
        if count == 0 {
            return None;
        }
        Some(*GetSidSubAuthority(label.Label.Sid, u32::from(count) - 1))
    }
}

#[cfg(windows)]
fn process_is_low_integrity() -> bool {
    current_integrity_rid().map(integrity_rid_is_low).unwrap_or(false)
}

#[cfg(not(windows))]
fn process_is_low_integrity() -> bool {
    false
}

/// Show one native Windows toast using TodoSuper's registered AppUserModelID.
///
/// This function is synchronous for the WinRT `Show` call; all failure paths
/// return a `NotifyResult` instead of panicking. It never touches SQLite.
pub fn send_toast(title: &str, body: &str) -> NotifyResult {
    if process_is_low_integrity() {
        return NotifyResult::failure(
            "TOAST_LOW_INTEGRITY",
            "TodoSuper is running at low integrity, so Windows blocks native toast notifications. Launch the installed/Start Menu copy instead of the low-integrity build folder.",
        );
    }
    unsafe {
        if let Err(err) = RoInitialize(RO_INIT_MULTITHREADED) {
            return NotifyResult::failure(
                "TOAST_RO_INIT_FAILED",
                format!("WinRT initialization failed ({})", hr_hex(&err)),
            );
        }

        let aumid = HSTRING::from(APP_USER_MODEL_ID);
        let notifier = match ToastNotificationManager::CreateToastNotifierWithId(&aumid) {
            Ok(notifier) => notifier,
            Err(err) => {
                return NotifyResult::failure(
                    "TOAST_CREATE_NOTIFIER_FAILED",
                    format!(
                        "Could not create the Windows toast notifier ({})",
                        hr_hex(&err)
                    ),
                )
            }
        };

        match notifier.Setting() {
            Ok(setting) if setting == NotificationSetting::Enabled => {}
            Ok(setting) => return setting_failure(setting),
            // WinRT can briefly return ELEMENT_NOT_FOUND while the shortcut
            // registration is not cached yet.  The Setting getter is only a
            // fast path for a clearer error; Show remains the authority on
            // whether Windows accepted the notification.
            Err(_) => {}
        }

        let xml = build_toast_xml(title, body);
        let doc = match XmlDocument::new() {
            Ok(doc) => doc,
            Err(err) => {
                return NotifyResult::failure(
                    "TOAST_XML_CREATE_FAILED",
                    format!("Could not create the toast XML document ({})", hr_hex(&err)),
                )
            }
        };
        if let Err(err) = doc.LoadXml(&HSTRING::from(xml)) {
            return NotifyResult::failure(
                "TOAST_XML_INVALID",
                format!("Could not parse the toast XML ({})", hr_hex(&err)),
            );
        }
        let toast = match ToastNotification::CreateToastNotification(&doc) {
            Ok(toast) => toast,
            Err(err) => {
                return NotifyResult::failure(
                    "TOAST_CREATE_FAILED",
                    format!("Could not construct the toast notification ({})", hr_hex(&err)),
                )
            }
        };

        match notifier.Show(&toast) {
            Ok(()) => NotifyResult::success(),
            Err(err) => NotifyResult::failure(
                &format!("TOAST_SHOW_FAILED_{}", hr_hex(&err)),
                format!("Windows refused to show the toast ({})", hr_hex(&err)),
            ),
        }
    }
}

/// Used by the "Test notification" button in Settings.
pub fn send_test_notification() -> NotifyResult {
    send_toast(
        "TodoSuper 测试通知",
        "如果你看到这条通知，说明 TodoSuper 的 Windows 提醒通道正常。",
    )
}

/// Format a reminder body from a task deadline.
pub fn reminder_body(due: Option<&str>, due_time: Option<&str>) -> String {
    match (due.filter(|s| !s.is_empty()), due_time.filter(|s| !s.is_empty())) {
        (Some(date), Some(time)) => format!("截止时间：{date} {time}"),
        (Some(date), None) => format!("截止日期：{date}"),
        (None, Some(time)) => format!("截止时间：{time}"),
        (None, None) => "任务已到提醒时间".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_escapes_user_text_and_keeps_layout() {
        let xml = build_toast_xml("a & b < c > d \"q\" 's'", "line1\nline2\tend");
        assert!(xml.contains("a &amp; b &lt; c &gt; d &quot;q&quot; &apos;s&apos;"));
        assert!(xml.contains("line1\nline2\tend"));
        assert!(!xml.contains("<text>a & b"));
    }

    #[test]
    fn xml_drops_control_characters_that_break_parser() {
        let xml = build_toast_xml("bad\u{0001}\u{0008}title", "body\u{000B}");
        assert!(xml.contains("<text>badtitle</text>"));
        assert!(!xml.contains('\u{0001}'));
        assert!(!xml.contains('\u{000B}'));
    }

    #[test]
    fn xml_truncates_long_fields() {
        let title = "题".repeat(300);
        let body = "b".repeat(500);
        let xml = build_toast_xml(&title, &body);
        assert_eq!(xml.matches('题').count(), MAX_TITLE_CHARS);
        assert!(xml.contains(&"b".repeat(MAX_BODY_CHARS)));
        assert!(!xml.contains(&"b".repeat(MAX_BODY_CHARS + 1)));
    }

    #[test]
    fn reminder_body_formats_deadline() {
        assert_eq!(reminder_body(Some("2026-12-24"), Some("15:07")), "截止时间：2026-12-24 15:07");
        assert_eq!(reminder_body(Some("2026-12-24"), None), "截止日期：2026-12-24");
        assert_eq!(reminder_body(None, Some("15:07")), "截止时间：15:07");
        assert_eq!(reminder_body(None, None), "任务已到提醒时间");
    }

    #[test]
    fn low_integrity_threshold_is_medium_rid() {
        assert!(integrity_rid_is_low(0x0000));
        assert!(integrity_rid_is_low(0x1000));
        assert!(!integrity_rid_is_low(0x2000));
        assert!(!integrity_rid_is_low(0x3000));
        assert!(!integrity_rid_is_low(0x4000));
    }
}
