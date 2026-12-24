//! TodoSuper desktop shell (tao + wry on Windows).
//!
//! One process hosts:
//! - the todo-core HTTP API + embedded Web UI (tiny_http, 127.0.0.1 random port)
//! - the main window (WebView2)
//! - a floating always-on-top sticky note window (WebView2, transparent)
//! - a system-tray icon + context menu, global hotkeys and native toast reminders
//!
//! The UI itself is the shared `apps/ui` bundle, embedded at compile time and
//! materialised into `<data_dir>/ui` so the HTTP server can serve it.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::c_void;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;
use tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Icon, Window, WindowBuilder};
use todo_core::api::{self, Api};
use todo_core::Store;
use wry::{WebContext, WebView, WebViewBuilder};

use windows_sys::Win32::Foundation as fnd;
use windows_sys::Win32::Graphics::Dwm as dwm;
use windows_sys::Win32::Graphics::Gdi as gdi;
use windows_sys::Win32::System::LibraryLoader as ll;
use windows_sys::Win32::System::Registry as reg;
use windows_sys::Win32::System::Threading as th;
use windows_sys::Win32::UI::HiDpi as hidpi;
use windows_sys::Win32::UI::Input::KeyboardAndMouse as kbm;
use windows_sys::Win32::UI::Shell as sh;
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

mod notify;

const UI_INDEX: &str = include_str!("../../ui/index.html");
const UI_APP: &str = include_str!("../../ui/app.js");
const UI_LAYOUT: &str = include_str!("../../ui/layout.js");
const UI_CSS: &str = include_str!("../../ui/style.css");
const UI_STICKY: &str = include_str!("../../ui/sticky.html");
/// Numeric resource id of the icon group embedded by `build.rs` (1 ICON ...).
const APP_ICON_RESOURCE_ID: u16 = 1;

const TRAY_CB: u32 = wm::WM_APP + 1;
// Posted by packaging/deploy-runtime.ps1 before replacing a running install.
// The tray menu's Quit path owns cleanup (sticky state, icon, desktop.json).
const TRAY_GRACEFUL_QUIT: u32 = wm::WM_APP + 2;
const TRAY_TIMER_ID: usize = 1;
const TRAY_RETRY_TIMER_ID: usize = 2;
const TRAY_RETRY_MS: u32 = 3000;
/// Message broadcast by Explorer when the taskbar (re)starts; the tray icon
/// must be re-added after explorer.exe restarts or logs in late.
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
/// True while the tray icon is actually registered (it can be refused in a
/// low-integrity / locked-down launch context). Closing the main window then
/// quits instead of hiding, so the app can never become an invisible zombie.
static TRAY_OK: AtomicBool = AtomicBool::new(false);
const HOTKEY_QUICK_ADD: i32 = 1;
const HOTKEY_FOCUS: i32 = 2;
const HOTKEY_STICKY: i32 = 3;

#[derive(Debug, Clone)]
enum UserEvent {
    ShowMain { quick_add: bool },
    ShowFocus,
    ToggleSticky,
    HideSticky,
    RefreshUi,
    IpcMain(String),
    IpcSticky(String),
    Quit,
}

struct TrayState {
    proxy: EventLoopProxy<UserEvent>,
    store: Arc<Store>,
    exe: PathBuf,
    log_path: PathBuf,
    hicon: wm::HICON,
    hwnd: fnd::HWND,
    tray_visible: bool,
    /// A notification failed for the current reminder batch and we already
    /// surfaced the main window once, so a persistently disabled notifier does
    /// not steal focus every 15 seconds.
    reminder_fallback_open: bool,
    /// Per-task retry/backoff state, memory-only: `reminded=0` in SQLite keeps
    /// a failed reminder pending across restarts.
    reminder_retry: ReminderRetry,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn colorref(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

/// Native window chrome (caption bar + 1px frame border) follows the app theme.
/// Uses DWM immersive dark mode on Win10 and caption/border/text colors on Win11.
fn apply_window_theme(hwnd: fnd::HWND, dark: bool) {
    unsafe {
        let flag: i32 = if dark { 1 } else { 0 };
        let pflag = &flag as *const i32 as *const c_void;
        dwm::DwmSetWindowAttribute(hwnd, dwm::DWMWA_USE_IMMERSIVE_DARK_MODE as u32, pflag, 4);
        dwm::DwmSetWindowAttribute(hwnd, 19, pflag, 4); // pre-20H1 attribute id

        let (caption, border, text) = if dark {
            (colorref(28, 31, 36), colorref(46, 51, 59), colorref(230, 232, 235))
        } else {
            (colorref(245, 246, 248), colorref(227, 230, 235), colorref(29, 33, 41))
        };
        for (attr, color) in [
            (dwm::DWMWA_CAPTION_COLOR, caption),
            (dwm::DWMWA_BORDER_COLOR, border),
            (dwm::DWMWA_TEXT_COLOR, text),
        ] {
            let v = color;
            dwm::DwmSetWindowAttribute(
                hwnd,
                attr as u32,
                &v as *const u32 as *const c_void,
                4,
            );
        }
        wm::SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            wm::SWP_NOMOVE
                | wm::SWP_NOSIZE
                | wm::SWP_NOZORDER
                | wm::SWP_NOACTIVATE
                | wm::SWP_FRAMECHANGED,
        );
    }
}

fn fixed_utf16<const N: usize>(s: &str) -> [u16; N] {
    let mut out = [0u16; N];
    for (i, c) in s.encode_utf16().take(N.saturating_sub(1)).enumerate() {
        out[i] = c;
    }
    out
}

fn log_line(path: &Path, msg: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let now = chrono::Local::now().format("%H:%M:%S");
        let _ = writeln!(f, "[{now}] {msg}");
    }
}

fn fatal(msg: &str) {
    unsafe {
        let t = wide("TodoSuper");
        let m = wide(msg);
        wm::MessageBoxW(
            std::ptr::null_mut(),
            m.as_ptr(),
            t.as_ptr(),
            wm::MB_OK | wm::MB_ICONERROR | wm::MB_TOPMOST,
        );
    }
}

fn persist_sticky(store: &Store, pos: Option<(i32, i32)>) {
    if let Some((x, y)) = pos {
        let _ = store.set_meta("sticky_pos", &format!("{x},{y}"));
    }
}

fn show_main(w: &Window) {
    w.set_visible(true);
    if w.is_minimized() {
        w.set_minimized(false);
    }
    w.set_focus();
}

// ---------------------------------------------------------------- tray (Win32)

/// Load one frame of the icon embedded in this executable. The tray icon must
/// come from the same resource as the exe/taskbar icon: loading a temporary
/// file used to fail for explicit sizes and silently fell back to the generic
/// Windows application icon.
unsafe fn load_embedded_icon(size: i32) -> wm::HICON {
    let hinst = ll::GetModuleHandleW(std::ptr::null());
    let mut flags = 0u32;
    if size == 0 {
        flags |= wm::LR_DEFAULTSIZE;
    }
    wm::LoadImageW(
        hinst,
        APP_ICON_RESOURCE_ID as usize as *const u16,
        wm::IMAGE_ICON,
        size,
        size,
        flags,
    ) as wm::HICON
}

unsafe fn add_tray(hwnd: fnd::HWND, hicon: wm::HICON) -> bool {
    let mut nid: sh::NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<sh::NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = sh::NIF_MESSAGE | sh::NIF_ICON | sh::NIF_TIP;
    nid.uCallbackMessage = TRAY_CB;
    nid.hIcon = hicon;
    nid.szTip = fixed_utf16::<128>("TodoSuper");
    let ok = sh::Shell_NotifyIconW(sh::NIM_ADD, &nid) != 0;
    if ok {
        // Opt into modern (version 4) behaviour; harmless if unsupported.
        nid.Anonymous.uVersion = 4;
        sh::Shell_NotifyIconW(sh::NIM_SETVERSION, &nid);
    }
    ok
}

unsafe fn remove_tray(hwnd: fnd::HWND) {
    let mut nid: sh::NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<sh::NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    sh::Shell_NotifyIconW(sh::NIM_DELETE, &nid);
}

/// Retry budget for a reminder whose toast Windows refused. The first failure
/// is followed by 15s, 30s, 60s and 120s waits (at most five `Show` calls).
/// After that the task stays `reminded=0` in SQLite and is skipped for the
/// rest of this process; a later app start gets a fresh budget. This avoids
/// hammering Windows / spamming toasts while never dropping the reminder.
const REMINDER_MAX_ATTEMPTS: u32 = 5;
const REMINDER_BACKOFF_SECS: [u64; 4] = [15, 30, 60, 120];

#[derive(Debug, Default)]
struct ReminderRetry {
    attempts: HashMap<String, u32>,
    next_try: HashMap<String, Instant>,
    exhausted: HashSet<String>,
}

impl ReminderRetry {
    fn ready(&self, id: &str, now: Instant) -> bool {
        if self.exhausted.contains(id) {
            return false;
        }
        self.next_try.get(id).map(|at| now >= *at).unwrap_or(true)
    }

    fn on_accepted(&mut self, id: &str) {
        self.attempts.remove(id);
        self.next_try.remove(id);
        self.exhausted.remove(id);
    }

    /// Record one failed delivery. Returns `(attempts, retry_in_seconds, exhausted)`.
    fn on_failure(&mut self, id: &str, now: Instant) -> (u32, Option<u64>, bool) {
        let attempts = self.attempts.entry(id.to_string()).or_insert(0);
        *attempts = attempts.saturating_add(1);
        let attempts = *attempts;
        if attempts >= REMINDER_MAX_ATTEMPTS {
            self.next_try.remove(id);
            self.exhausted.insert(id.to_string());
            return (attempts, None, true);
        }
        let delay = REMINDER_BACKOFF_SECS[((attempts - 1) as usize).min(REMINDER_BACKOFF_SECS.len() - 1)];
        self.next_try.insert(id.to_string(), now + Duration::from_secs(delay));
        (attempts, Some(delay), false)
    }
}

#[derive(Debug)]
struct ReminderFailure {
    id: String,
    code: String,
    attempts: u32,
    retry_in: Option<u64>,
    exhausted: bool,
}

#[derive(Debug, Default)]
struct ReminderReport {
    /// Rows returned by `due_reminders(0)` (including backed-off / exhausted ones).
    due: usize,
    /// Attempts actually made in this tick.
    attempted: usize,
    /// Toast accepted and `reminded=1` persisted.
    accepted: usize,
    /// Toast refused in this tick.
    failed: usize,
    /// Skipped because of retry backoff or an exhausted retry budget.
    skipped: usize,
    /// Storage failures (reading due tasks or marking reminded).
    errors: usize,
    delivered_ids: Vec<String>,
    failures: Vec<ReminderFailure>,
}

/// Deliver due reminders through `notify`, marking a task reminded only after
/// Windows accepted the toast. `Err(reason)` and storage errors leave the task
/// pending; failed deliveries follow the bounded backoff in `ReminderRetry`.
fn deliver_due_reminders<F>(store: &Store, retry: &mut ReminderRetry, mut notify: F) -> ReminderReport
where
    F: FnMut(&todo_core::Task) -> Result<(), String>,
{
    let mut report = ReminderReport::default();
    let tasks = match store.due_reminders(0) {
        Ok(tasks) => tasks,
        Err(_) => {
            report.errors += 1;
            return report;
        }
    };
    report.due = tasks.len();
    let now = Instant::now();
    for t in tasks {
        if !retry.ready(&t.id, now) {
            report.skipped += 1;
            continue;
        }
        report.attempted += 1;
        let failure = match notify(&t) {
            Ok(()) => match store.mark_reminded(&t.id) {
                Ok(()) => {
                    retry.on_accepted(&t.id);
                    report.accepted += 1;
                    report.delivered_ids.push(t.id.clone());
                    None
                }
                Err(err) => {
                    report.errors += 1;
                    Some(("MARK_REMINDED_FAILED", format!("{err:?}")))
                }
            },
            Err(code) => {
                report.failed += 1;
                Some(("NOTIFY_FAILED", code))
            }
        };
        if let Some((kind, code)) = failure {
            let (attempts, retry_in, exhausted) = retry.on_failure(&t.id, now);
            report.failures.push(ReminderFailure {
                id: t.id.clone(),
                code: if kind == "MARK_REMINDED_FAILED" {
                    format!("{kind}: {code}")
                } else {
                    code
                },
                attempts,
                retry_in,
                exhausted,
            });
        }
    }
    report
}

fn autostart_enabled() -> bool {
    unsafe {
        let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let mut hkey: reg::HKEY = std::ptr::null_mut();
        if reg::RegOpenKeyExW(
            reg::HKEY_CURRENT_USER,
            sub.as_ptr(),
            0,
            reg::KEY_QUERY_VALUE,
            &mut hkey,
        ) != fnd::ERROR_SUCCESS
        {
            return false;
        }
        let name = wide("TodoSuper");
        let mut ty: u32 = 0;
        let mut buf = [0u16; 1024];
        let mut sz = (buf.len() * 2) as u32;
        let r = reg::RegQueryValueExW(
            hkey,
            name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            buf.as_mut_ptr() as *mut u8,
            &mut sz,
        );
        reg::RegCloseKey(hkey);
        r == fnd::ERROR_SUCCESS
    }
}

fn set_autostart(enable: bool, exe: &Path) -> bool {
    unsafe {
        let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let mut hkey: reg::HKEY = std::ptr::null_mut();
        if reg::RegOpenKeyExW(
            reg::HKEY_CURRENT_USER,
            sub.as_ptr(),
            0,
            reg::KEY_SET_VALUE,
            &mut hkey,
        ) != fnd::ERROR_SUCCESS
        {
            return false;
        }
        let name = wide("TodoSuper");
        let ok = if enable {
            let val = wide(&format!("\"{}\" --hidden", exe.display()));
            reg::RegSetValueExW(
                hkey,
                name.as_ptr(),
                0,
                reg::REG_SZ,
                val.as_ptr() as *const u8,
                (val.len() * 2) as u32,
            ) == fnd::ERROR_SUCCESS
        } else {
            let r = reg::RegDeleteValueW(hkey, name.as_ptr());
            r == fnd::ERROR_SUCCESS || r == 2
        };
        reg::RegCloseKey(hkey);
        ok
    }
}

unsafe fn show_tray_menu(hwnd: fnd::HWND, st: &TrayState) {
    let menu = wm::CreatePopupMenu();
    let add = |id: usize, text: &str, flags: u32| {
        let s = wide(text);
        wm::AppendMenuW(menu, flags, id, s.as_ptr());
    };
    add(1, "打开 TodoSuper", wm::MF_STRING);
    add(2, "快速新建任务", wm::MF_STRING);
    add(3, "番茄钟", wm::MF_STRING);
    add(4, "显示/隐藏便签", wm::MF_STRING);
    wm::AppendMenuW(menu, wm::MF_SEPARATOR, 0, std::ptr::null());
    let auto = autostart_enabled();
    add(
        5,
        "开机自启",
        wm::MF_STRING | if auto { wm::MF_CHECKED } else { 0 },
    );
    wm::AppendMenuW(menu, wm::MF_SEPARATOR, 0, std::ptr::null());
    add(6, "退出 TodoSuper", wm::MF_STRING);
    let mut pt = fnd::POINT { x: 0, y: 0 };
    wm::GetCursorPos(&mut pt);
    wm::SetForegroundWindow(hwnd);
    let cmd = wm::TrackPopupMenu(
        menu,
        wm::TPM_RETURNCMD | wm::TPM_RIGHTBUTTON | wm::TPM_BOTTOMALIGN,
        pt.x,
        pt.y,
        0,
        hwnd,
        std::ptr::null(),
    );
    wm::PostMessageW(hwnd, wm::WM_NULL, 0, 0);
    wm::DestroyMenu(menu);
    match cmd as u32 {
        1 => {
            let _ = st.proxy.send_event(UserEvent::ShowMain { quick_add: false });
        }
        2 => {
            let _ = st.proxy.send_event(UserEvent::ShowMain { quick_add: true });
        }
        3 => {
            let _ = st.proxy.send_event(UserEvent::ShowFocus);
        }
        4 => {
            let _ = st.proxy.send_event(UserEvent::ToggleSticky);
        }
        5 => {
            set_autostart(!auto, &st.exe);
        }
        6 => {
            let _ = st.proxy.send_event(UserEvent::Quit);
        }
        _ => {}
    }
}

unsafe extern "system" fn tray_proc(
    hwnd: fnd::HWND,
    msg: u32,
    wparam: fnd::WPARAM,
    lparam: fnd::LPARAM,
) -> fnd::LRESULT {
    match msg {
        wm::WM_CREATE => {
            let cs = &*(lparam as *const wm::CREATESTRUCTW);
            let sp = cs.lpCreateParams as isize;
            wm::SetWindowLongPtrW(hwnd, wm::GWLP_USERDATA, sp);
            (*(sp as *mut TrayState)).hwnd = hwnd;
            0
        }
        m if m == TRAY_CB => {
            let sp = wm::GetWindowLongPtrW(hwnd, wm::GWLP_USERDATA) as *const TrayState;
            if sp.is_null() {
                return 0;
            }
            let st = &*sp;
            let ev = (lparam & 0xFFFF) as u32;
            if ev == wm::WM_RBUTTONUP || ev == wm::WM_CONTEXTMENU {
                show_tray_menu(hwnd, st);
            } else if ev == wm::WM_LBUTTONUP || ev == wm::WM_LBUTTONDBLCLK {
                let _ = st.proxy.send_event(UserEvent::ShowMain { quick_add: false });
            }
            0
        }
        wm::WM_HOTKEY => {
            let sp = wm::GetWindowLongPtrW(hwnd, wm::GWLP_USERDATA) as *const TrayState;
            if !sp.is_null() {
                let st = &*sp;
                match wparam as i32 {
                    HOTKEY_QUICK_ADD => {
                        let _ = st.proxy.send_event(UserEvent::ShowMain { quick_add: true });
                    }
                    HOTKEY_FOCUS => {
                        let _ = st.proxy.send_event(UserEvent::ShowFocus);
                    }
                    HOTKEY_STICKY => {
                        let _ = st.proxy.send_event(UserEvent::ToggleSticky);
                    }
                    _ => {}
                }
            }
            0
        }
        wm::WM_TIMER => {
            if wparam == TRAY_RETRY_TIMER_ID {
                // Explorer may not be ready yet right after logon; keep trying
                // until the icon has really been added.
                let sp = wm::GetWindowLongPtrW(hwnd, wm::GWLP_USERDATA) as *mut TrayState;
                if !sp.is_null() {
                    let st = &mut *sp;
                    if !st.tray_visible {
                        st.tray_visible = add_tray(hwnd, st.hicon);
                        TRAY_OK.store(st.tray_visible, Ordering::SeqCst);
                    }
                }
            } else if wparam == TRAY_TIMER_ID {
                let sp = wm::GetWindowLongPtrW(hwnd, wm::GWLP_USERDATA) as *mut TrayState;
                if !sp.is_null() {
                    let st = &mut *sp;
                    let report = deliver_due_reminders(
                        st.store.as_ref(),
                        &mut st.reminder_retry,
                        |t| {
                            let body = notify::reminder_body(
                                t.due.as_deref(),
                                t.due_time.as_deref(),
                            );
                            let result = notify::send_toast(&t.title, &body);
                            if result.ok {
                                Ok(())
                            } else {
                                Err(result.log_reason())
                            }
                        },
                    );
                    if report.failed == 0 && report.errors == 0 {
                        st.reminder_fallback_open = false;
                    }
                    if report.accepted > 0 || report.failed > 0 || report.errors > 0 {
                        log_line(
                            &st.log_path,
                            &format!(
                                "reminder: due={} attempted={} accepted={} failed={} skipped={} errors={} ids={}",
                                report.due,
                                report.attempted,
                                report.accepted,
                                report.failed,
                                report.skipped,
                                report.errors,
                                report.delivered_ids.join(",")
                            ),
                        );
                        for failure in &report.failures {
                            let action = if failure.exhausted {
                                "gave_up_until_restart".to_string()
                            } else {
                                format!("retry_in={}s", failure.retry_in.unwrap_or(0))
                            };
                            log_line(
                                &st.log_path,
                                &format!(
                                    "reminder: id={} error={} attempts={} action={}",
                                    failure.id, failure.code, failure.attempts, action
                                ),
                            );
                        }
                    }
                    if report.accepted > 0 {
                        let _ = st.proxy.send_event(UserEvent::RefreshUi);
                        // Without a tray icon, surface the reminder by showing the window.
                        if !TRAY_OK.load(Ordering::SeqCst) {
                            let _ = st.proxy.send_event(UserEvent::ShowMain { quick_add: false });
                        }
                    }
                    if (report.failed > 0 || report.errors > 0) && !st.reminder_fallback_open {
                        // Never drop a reminder because Windows refused the toast:
                        // show the due list once, and keep the task pending for
                        // the bounded retry schedule (and a fresh budget after restart).
                        st.reminder_fallback_open = true;
                        let _ = st.proxy.send_event(UserEvent::RefreshUi);
                        let _ = st.proxy.send_event(UserEvent::ShowMain { quick_add: false });
                    }
                }
            }
            0
        }
        m if m == TRAY_GRACEFUL_QUIT => {
            let sp = wm::GetWindowLongPtrW(hwnd, wm::GWLP_USERDATA) as *const TrayState;
            if !sp.is_null() {
                let _ = (*sp).proxy.send_event(UserEvent::Quit);
            }
            0
        }
        wm::WM_CLOSE => {
            remove_tray(hwnd);
            wm::DestroyWindow(hwnd);
            0
        }
        wm::WM_DESTROY => {
            wm::PostQuitMessage(0);
            0
        }
        _ => {
            let tb = TASKBAR_CREATED.load(Ordering::Relaxed);
            if tb != 0 && msg == tb {
                // Taskbar restarted: re-register the icon.
                let sp = wm::GetWindowLongPtrW(hwnd, wm::GWLP_USERDATA) as *mut TrayState;
                if !sp.is_null() {
                    let st = &mut *sp;
                    st.tray_visible = add_tray(hwnd, st.hicon);
                    TRAY_OK.store(st.tray_visible, Ordering::SeqCst);
                    if !st.tray_visible {
                        wm::SetTimer(hwnd, TRAY_RETRY_TIMER_ID, TRAY_RETRY_MS, None);
                    }
                }
                return 0;
            }
            wm::DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}

fn tray_thread(
    store: Arc<Store>,
    proxy: EventLoopProxy<UserEvent>,
    exe: PathBuf,
    tray_hwnd: Arc<AtomicIsize>,
    log_path: PathBuf,
) {
    unsafe {
        let hinst = ll::GetModuleHandleW(std::ptr::null());
        let cls = wide("TodoSuperTrayWnd");
        let wc = wm::WNDCLASSEXW {
            cbSize: std::mem::size_of::<wm::WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(tray_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        wm::RegisterClassExW(&wc);

        let tray_size = wm::GetSystemMetrics(wm::SM_CXSMICON).max(16);
        let hicon = load_embedded_icon(tray_size);
        let state = Box::new(TrayState {
            proxy,
            store,
            exe,
            log_path: log_path.clone(),
            hicon,
            hwnd: std::ptr::null_mut(),
            tray_visible: false,
            reminder_fallback_open: false,
            reminder_retry: ReminderRetry::default(),
        });
        let state_ptr = Box::into_raw(state);
        TASKBAR_CREATED.store(
            wm::RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            Ordering::Relaxed,
        );
        let title = wide("TodoSuperTray");
        let hwnd = wm::CreateWindowExW(
            0,
            cls.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            state_ptr as *const c_void,
        );
        if hwnd.is_null() {
            return;
        }
        (*state_ptr).hwnd = hwnd;
        tray_hwnd.store(hwnd as isize, Ordering::SeqCst);
        (*state_ptr).tray_visible = add_tray(hwnd, hicon);
        TRAY_OK.store((*state_ptr).tray_visible, Ordering::SeqCst);
        log_line(
            &log_path,
            &format!(
                "tray: hwnd=0x{:x} hicon=0x{:x} source=embedded size={} added={} lasterr={}",
                hwnd as usize,
                hicon as usize,
                tray_size,
                (*state_ptr).tray_visible,
                fnd::GetLastError()
            ),
        );
        // Retry until the icon sticks (also covers a late-starting Explorer).
        wm::SetTimer(hwnd, TRAY_RETRY_TIMER_ID, TRAY_RETRY_MS, None);
        wm::SetTimer(hwnd, TRAY_TIMER_ID, 15000, None);
        kbm::RegisterHotKey(
            hwnd,
            HOTKEY_QUICK_ADD,
            kbm::MOD_CONTROL | kbm::MOD_ALT | kbm::MOD_NOREPEAT,
            0x54, // T
        );
        kbm::RegisterHotKey(
            hwnd,
            HOTKEY_FOCUS,
            kbm::MOD_CONTROL | kbm::MOD_ALT | kbm::MOD_NOREPEAT,
            0x50, // P
        );
        kbm::RegisterHotKey(
            hwnd,
            HOTKEY_STICKY,
            kbm::MOD_CONTROL | kbm::MOD_ALT | kbm::MOD_NOREPEAT,
            0x53, // S
        );

        let mut msg: wm::MSG = std::mem::zeroed();
        while wm::GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            wm::TranslateMessage(&msg);
            wm::DispatchMessageW(&msg);
        }
    }
}

// ---------------------------------------------------------------- main

fn main() {
    unsafe {
        hidpi::SetProcessDpiAwarenessContext(hidpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    // Pick the first writable data directory: roaming profile, local profile,
    // next to the exe (portable), or temp. A locked-down roaming profile must
    // never prevent the app from starting.
    let dir = match todo_core::paths::resolve_data_dir() {
        Ok(d) => d,
        Err(e) => {
            fatal(&format!("TodoSuper 无法启动：{e}"));
            return;
        }
    };
    let log_path = dir.join("desktop.log");
    log_line(&log_path, "--- TodoSuper desktop starting ---");
    let aumid_wide = wide(notify::APP_USER_MODEL_ID);
    let aumid_hr = unsafe { sh::SetCurrentProcessExplicitAppUserModelID(aumid_wide.as_ptr()) };
    log_line(
        &log_path,
        &format!(
            "notify: aumid={} set_hr=0x{:08X}",
            notify::APP_USER_MODEL_ID, aumid_hr as u32
        ),
    );
    if let Some(primary) = todo_core::paths::primary_data_dir() {
        if primary != dir {
            log_line(
                &log_path,
                &format!(
                    "primary data dir {} is not writable; using {}",
                    primary.display(),
                    dir.display()
                ),
            );
        }
    }

    // single instance: bring the existing window forward and exit.
    // TODO_SUPER_INSTANCE_ID is a diagnostics-only override so an isolated
    // verification build can run next to the user's installed TodoSuper.
    unsafe {
        let isolated_instance = std::env::var("TODO_SUPER_INSTANCE_ID")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        let mutex_name = match isolated_instance {
            Some(id) => format!("Local\\TodoSuperDesktop-{id}"),
            None => "Local\\TodoSuperDesktop".to_string(),
        };
        let mutex = wide(&mutex_name);
        let m = th::CreateMutexW(std::ptr::null(), 0, mutex.as_ptr());
        if !m.is_null() && fnd::GetLastError() == fnd::ERROR_ALREADY_EXISTS {
            let title = wide("TodoSuper");
            let hwnd = wm::FindWindowW(std::ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                wm::ShowWindow(hwnd, wm::SW_RESTORE);
                wm::SetForegroundWindow(hwnd);
            }
            return;
        }
    }

    // materialise the embedded UI
    let ui_dir = dir.join("ui");
    let _ = std::fs::create_dir_all(&ui_dir);
    let _ = std::fs::write(ui_dir.join("index.html"), UI_INDEX);
    let _ = std::fs::write(ui_dir.join("app.js"), UI_APP);
    let _ = std::fs::write(ui_dir.join("layout.js"), UI_LAYOUT);
    let _ = std::fs::write(ui_dir.join("style.css"), UI_CSS);
    let _ = std::fs::write(ui_dir.join("sticky.html"), UI_STICKY);

    let store = match Store::open(dir.join("todos.db")) {
        Ok(s) => Arc::new(s),
        Err(e) => {
            log_line(&log_path, &format!("store open failed: {e}"));
            fatal(&format!("打开数据库失败：{e}"));
            return;
        }
    };

    let token = match store.get_meta("api_token").ok().flatten() {
        Some(t) if !t.is_empty() => t,
        _ => {
            let t = uuid::Uuid::new_v4().simple().to_string();
            let _ = store.set_meta("api_token", &t);
            t
        }
    };

    let initial_dark = store
        .get_meta("theme")
        .ok()
        .flatten()
        .map(|v| v == "dark")
        .unwrap_or(false);

    // daily consistent backup, keep the 7 newest
    {
        let today = todo_core::store::today_string();
        let last = store.get_meta("last_backup").ok().flatten().unwrap_or_default();
        if last != today {
            let bdir = dir.join("backups");
            let _ = std::fs::create_dir_all(&bdir);
            let file = bdir.join(format!("todos-{today}.db"));
            if store.backup_to(&file).is_ok() {
                let _ = store.set_meta("last_backup", &today);
            }
            if let Ok(rd) = std::fs::read_dir(&bdir) {
                let mut files: Vec<PathBuf> = rd
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| p.extension().map(|x| x == "db").unwrap_or(false))
                    .collect();
                files.sort();
                while files.len() > 7 {
                    let old = files.remove(0);
                    let _ = std::fs::remove_file(old);
                }
            }
        }
    }

    // HTTP API + static UI
    let api = Arc::new(Api {
        store: store.clone(),
        token: Some(token.clone()),
    });
    let server = match tiny_http::Server::http("127.0.0.1:0") {
        Ok(s) => s,
        Err(e) => {
            log_line(&log_path, &format!("server bind failed: {e}"));
            fatal(&format!("无法启动本地服务：{e}"));
            return;
        }
    };
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(0);
    let api_srv = api.clone();
    let ui_dir_srv = ui_dir.clone();
    let log_srv = log_path.clone();
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let path_only = req.url().split('?').next().unwrap_or("");
            let line = format!("req {} {}", req.method().as_str(), path_only);
            log_line(&log_srv, &line);
            if path_only == "/api/notify/test" {
                handle_notify_test(&api_srv, req, &log_srv);
                continue;
            }
            let _ = api::handle(&api_srv, req, Some(&ui_dir_srv));
        }
    });

    let base = format!("http://127.0.0.1:{port}");
    let url_main = format!("{base}/?token={token}");
    let url_sticky = format!("{base}/sticky.html?token={token}");
    let _ = std::fs::write(
        dir.join("desktop.json"),
        serde_json::json!({
            "port": port,
            "token": token,
            "pid": std::process::id(),
            "url": url_main,
            "sticky_url": url_sticky,
            "data_dir": dir.to_string_lossy(),
        })
        .to_string(),
    );
    log_line(&log_path, &format!("http on 127.0.0.1:{port}"));

    // event loop
    let mut event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let hidden = std::env::args().any(|a| a == "--hidden");
    let (mon_pos, mon_size, scale) = match event_loop.primary_monitor() {
        Some(m) => (m.position(), m.size(), m.scale_factor()),
        None => (
            PhysicalPosition::new(0, 0),
            PhysicalSize::new(1920, 1080),
            1.0,
        ),
    };

    let mw = (1180.0 * scale) as i32;
    let mh = (760.0 * scale) as i32;
    let main_x = mon_pos.x + ((mon_size.width as i32 - mw) / 2).max(0);
    let main_y = mon_pos.y + ((mon_size.height as i32 - mh) / 2).max(0);
    let icon = match Icon::from_resource(APP_ICON_RESOURCE_ID, None) {
        Ok(i) => Some(i),
        Err(e) => {
            log_line(&log_path, &format!("main window icon resource failed: {e:?}"));
            None
        }
    };
    let main_window = match WindowBuilder::new()
        .with_title("TodoSuper")
        .with_inner_size(LogicalSize::new(1180.0, 760.0))
        .with_min_inner_size(LogicalSize::new(980.0, 640.0))
        .with_position(PhysicalPosition::new(main_x, main_y))
        .with_visible(!hidden)
        .with_window_icon(icon.clone())
        // tao's `with_window_icon` only sets ICON_SMALL; the taskbar uses
        // ICON_BIG, so both must be supplied explicitly.
        .with_taskbar_icon(icon.clone())
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(e) => {
            log_line(&log_path, &format!("main window failed: {e}"));
            fatal(&format!("创建主窗口失败：{e}"));
            return;
        }
    };

    let main_hwnd = main_window.hwnd() as fnd::HWND;
    apply_window_theme(main_hwnd, initial_dark);

    let (sx, sy) = store
        .get_meta("sticky_pos")
        .ok()
        .flatten()
        .and_then(|s| {
            let mut it = s.split(',');
            let x = it.next()?.trim().parse::<i32>().ok()?;
            let y = it.next()?.trim().parse::<i32>().ok()?;
            Some((x, y))
        })
        .unwrap_or_else(|| {
            let w = (340.0 * scale) as i32;
            let h = (460.0 * scale) as i32;
            (
                mon_pos.x + mon_size.width as i32 - w - (24.0 * scale) as i32,
                mon_pos.y + mon_size.height as i32 - h - (70.0 * scale) as i32,
            )
        });
    let sticky_window = match WindowBuilder::new()
        .with_title("TodoSuper 便签")
        .with_inner_size(LogicalSize::new(340.0, 460.0))
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_always_on_top(true)
        .with_skip_taskbar(true)
        .with_undecorated_shadow(false)
        .with_visible(false)
        .with_position(PhysicalPosition::new(sx, sy))
        .build(&event_loop)
    {
        Ok(w) => Arc::new(w),
        Err(e) => {
            log_line(&log_path, &format!("sticky window failed: {e}"));
            fatal(&format!("创建便签窗口失败：{e}"));
            return;
        }
    };

    log_line(&log_path, "creating web context");
    let mut ctx = WebContext::new(Some(dir.join("webview")));
    log_line(&log_path, "web context created");

    let proxy_main = proxy.clone();
    let log_wv = log_path.clone();
    let init_script = r#"
        window.__DESKTOP__ = true;
        window.addEventListener('error', function (e) {
            try { window.ipc && window.ipc.postMessage(JSON.stringify({ type: 'js-error', message: String(e.message || e.error) })); } catch (_) {}
        });
        window.addEventListener('load', function () {
            try { window.ipc && window.ipc.postMessage(JSON.stringify({ type: 'main-ready', href: location.href })); } catch (_) {}
        });
    "#;
    log_line(&log_path, "building main webview");
    let main_webview = match WebViewBuilder::with_web_context(&mut ctx)
        .with_url(&url_main)
        .with_background_color(if initial_dark {
            (20, 22, 26, 255)
        } else {
            (245, 246, 248, 255)
        })
        .with_initialization_script(init_script)
        .with_ipc_handler(move |req: wry::http::Request<String>| {
            log_line(&log_wv, &format!("ipc main: {}", req.body()));
            let _ = proxy_main.send_event(UserEvent::IpcMain(req.body().clone()));
        })
        .build(&main_window)
    {
        Ok(w) => w,
        Err(e) => {
            log_line(&log_path, &format!("main webview failed: {e}"));
            fatal(&format!(
                "WebView2 初始化失败（请确认已安装 Microsoft Edge WebView2 Runtime）：{e}"
            ));
            return;
        }
    };
    log_line(&log_path, "main webview built");

    let sticky_for_ipc = sticky_window.clone();
    let proxy_sticky = proxy.clone();
    let sticky_webview = match WebViewBuilder::with_web_context(&mut ctx)
        .with_url(&url_sticky)
        .with_transparent(true)
        .with_ipc_handler(move |req: wry::http::Request<String>| {
            let body = req.body().clone();
            if let Ok(v) = serde_json::from_str::<Value>(&body) {
                if v.get("type").and_then(|x| x.as_str()) == Some("drag") {
                    let _ = sticky_for_ipc.drag_window();
                    return;
                }
            }
            let _ = proxy_sticky.send_event(UserEvent::IpcSticky(body));
        })
        .build(&*sticky_window)
    {
        Ok(w) => w,
        Err(e) => {
            log_line(&log_path, &format!("sticky webview failed: {e}"));
            fatal(&format!("便签 WebView2 初始化失败：{e}"));
            return;
        }
    };

    // tray + hotkeys + reminders on a worker thread
    let tray_hwnd = Arc::new(AtomicIsize::new(0));
    {
        let store_t = store.clone();
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("todo-super.exe"));
        let tray_hwnd_t = tray_hwnd.clone();
        let log_tray = log_path.clone();
        std::thread::spawn(move || {
            tray_thread(store_t, proxy, exe, tray_hwnd_t, log_tray)
        });
    }

    let main_id = main_window.id();
    let sticky_id = sticky_window.id();
    let store_loop = store.clone();
    let tray_hwnd_loop = tray_hwnd.clone();
    let dir_loop = dir.clone();
    let mut sticky_visible = false;
    let mut sticky_pos: Option<(i32, i32)> = Some((sx, sy));

    event_loop.run(move |event, _elwt, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                window_id, event, ..
            } => match event {
                WindowEvent::CloseRequested => {
                    if window_id == main_id {
                        if TRAY_OK.load(Ordering::SeqCst) {
                            main_window.set_visible(false);
                        } else {
                            // No tray icon (e.g. low-integrity sandbox launch): closing
                            // must really quit, otherwise the app becomes unreachable.
                            std::process::exit(0);
                        }
                    } else if window_id == sticky_id {
                        sticky_window.set_visible(false);
                        sticky_visible = false;
                        persist_sticky(&store_loop, sticky_pos);
                    }
                }
                WindowEvent::Moved(pos) => {
                    if window_id == sticky_id {
                        sticky_pos = Some((pos.x, pos.y));
                    }
                }
                _ => {}
            },
            Event::UserEvent(ev) => match ev {
                UserEvent::ShowMain { quick_add } => {
                    show_main(&main_window);
                    if quick_add {
                        let _ = main_webview.evaluate_script(
                            "window.dispatchEvent(new CustomEvent('ts:quick-add'))",
                        );
                    }
                }
                UserEvent::ShowFocus => {
                    show_main(&main_window);
                    let _ = main_webview.evaluate_script(
                        "window.dispatchEvent(new CustomEvent('ts:goto',{detail:'focus'}))",
                    );
                }
                UserEvent::ToggleSticky => {
                    let target = !sticky_visible;
                    sticky_visible = target;
                    sticky_window.set_visible(target);
                    if target {
                        sticky_window.set_always_on_top(true);
                        let _ = sticky_webview
                            .evaluate_script("window.__reload && window.__reload()");
                    } else {
                        persist_sticky(&store_loop, sticky_pos);
                    }
                }
                UserEvent::HideSticky => {
                    sticky_visible = false;
                    sticky_window.set_visible(false);
                    persist_sticky(&store_loop, sticky_pos);
                }
                UserEvent::RefreshUi => {
                    let _ = main_webview.evaluate_script(
                        "window.dispatchEvent(new CustomEvent('ts:refresh'))",
                    );
                    if sticky_visible {
                        let _ = sticky_webview
                            .evaluate_script("window.__reload && window.__reload()");
                    }
                }
                UserEvent::IpcMain(body) => {
                    if let Ok(v) = serde_json::from_str::<Value>(&body) {
                        match v.get("type").and_then(|x| x.as_str()) {
                            Some("toggle-sticky") => {
                                let target = !sticky_visible;
                                sticky_visible = target;
                                sticky_window.set_visible(target);
                                if target {
                                    sticky_window.set_always_on_top(true);
                                    let _ = sticky_webview
                                        .evaluate_script("window.__reload && window.__reload()");
                                } else {
                                    persist_sticky(&store_loop, sticky_pos);
                                }
                            }
                            Some("theme") => {
                                let dark = v.get("theme").and_then(|x| x.as_str()) == Some("dark");
                                apply_window_theme(main_hwnd, dark);
                            }
                            Some("open-main") => show_main(&main_window),
                            _ => {}
                        }
                    }
                }
                UserEvent::IpcSticky(body) => {
                    if let Ok(v) = serde_json::from_str::<Value>(&body) {
                        match v.get("type").and_then(|x| x.as_str()) {
                            Some("open-main") => show_main(&main_window),
                            Some("close-sticky") => {
                                sticky_visible = false;
                                sticky_window.set_visible(false);
                                persist_sticky(&store_loop, sticky_pos);
                            }
                            _ => {}
                        }
                    }
                }
                UserEvent::Quit => {
                    persist_sticky(&store_loop, sticky_pos);
                    let h = tray_hwnd_loop.load(Ordering::SeqCst);
                    if h != 0 {
                        unsafe {
                            let hwnd = h as fnd::HWND;
                            remove_tray(hwnd);
                            wm::PostMessageW(hwnd, wm::WM_CLOSE, 0, 0);
                        }
                    }
                    let _ = std::fs::remove_file(dir_loop.join("desktop.json"));
                    log_line(&log_path, "quit requested");
                    *control_flow = ControlFlow::ExitWithCode(0);
                }
            },
            _ => {}
        }
    });
}

fn respond_notify_json(req: tiny_http::Request, status: u16, body: Value) {
    let response = tiny_http::Response::from_string(body.to_string())
        .with_status_code(status)
        .with_header(
            tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json; charset=utf-8"[..])
                .expect("valid header"),
        )
        .with_header(
            tiny_http::Header::from_bytes(&b"Cache-Control"[..], &b"no-store"[..])
                .expect("valid header"),
        );
    let _ = req.respond(response);
}

/// Desktop-only endpoint used by the "Test notification" button. It is
/// intercepted before `todo_core::api` so it is not exposed by the headless
/// server or the stdio/HTTP MCP tools.
fn handle_notify_test(api: &Api, req: tiny_http::Request, log_path: &Path) {
    if req.method().as_str() != "POST" {
        log_line(log_path, "notify-test: rejected method");
        respond_notify_json(
            req,
            405,
            serde_json::json!({
                "ok": false,
                "code": "METHOD_NOT_ALLOWED",
                "message": "Use POST /api/notify/test"
            }),
        );
        return;
    }
    let provided = req
        .headers()
        .iter()
        .find(|h| h.field.equiv("x-todo-token"))
        .map(|h| h.value.as_str().to_string());
    let authorized = match api.token.as_deref() {
        Some(expected) => provided.as_deref() == Some(expected),
        None => true,
    };
    if !authorized {
        log_line(log_path, "notify-test: unauthorized");
        respond_notify_json(
            req,
            401,
            serde_json::json!({
                "ok": false,
                "code": "UNAUTHORIZED",
                "message": "Missing or invalid local API token"
            }),
        );
        return;
    }

    let result = notify::send_test_notification();
    log_line(
        log_path,
        &format!(
            "notify-test: ok={} code={} message={}",
            result.ok, result.code, result.message
        ),
    );
    respond_notify_json(
        req,
        200,
        serde_json::json!({
            "ok": result.ok,
            "code": result.code,
            "message": result.message
        }),
    );
}

#[cfg(test)]
mod embedded_icon_tests {
    use super::*;

    #[test]
    fn every_embedded_icon_frame_loads() {
        // These are the explicit sizes Explorer/taskbar/tray can request from
        // the PE icon group. A missing frame would make Windows fall back to
        // a generic icon or scale a blurry one.
        for size in [16, 20, 24, 32, 40, 48, 64, 128, 256] {
            unsafe {
                let h = load_embedded_icon(size);
                assert!(!h.is_null(), "embedded icon frame {size}px failed to load");
                wm::DestroyIcon(h);
            }
        }
        unsafe {
            let h = load_embedded_icon(0);
            assert!(!h.is_null(), "embedded default icon failed to load");
            wm::DestroyIcon(h);
        }
    }
}

#[cfg(test)]
mod reminder_tests {
    use super::*;
    use chrono::{Duration as ChronoDuration, Local};
    use todo_core::Task;

    fn temp_store() -> (Store, PathBuf) {
        let path = std::env::temp_dir().join(format!("todosuper-reminder-{}.db", uuid::Uuid::new_v4()));
        (Store::open(&path).expect("open temp store"), path)
    }

    fn task(id: &str, due_in_minutes: i64, remind_before: i64) -> Task {
        let at = Local::now() + ChronoDuration::minutes(due_in_minutes);
        Task {
            id: id.into(),
            title: format!("reminder {id}"),
            notes: String::new(),
            due: Some(at.format("%Y-%m-%d").to_string()),
            due_time: Some(at.format("%H:%M").to_string()),
            priority: 0,
            importance: 0,
            urgency: 0,
            status: "open".into(),
            project_id: None,
            tags: Vec::new(),
            repeat: None,
            estimate_min: None,
            order_key: 0.0,
            created_at: String::new(),
            updated_at: String::new(),
            completed_at: None,
            remind_before: Some(remind_before),
            reminded: false,
        }
    }

    #[test]
    fn refused_toast_backs_off_then_delivers_without_loss() {
        let (store, path) = temp_store();
        store.create_task(task("t1", 5, 10)).unwrap();

        let mut retry = ReminderRetry::default();
        let mut attempts = 0;
        let refused = deliver_due_reminders(&store, &mut retry, |t| {
            attempts += 1;
            assert_eq!(t.id, "t1");
            Err("TOAST_SHOW_FAILED_0x80004005 (test refusal)".to_string())
        });
        assert_eq!(attempts, 1);
        assert_eq!(
            (refused.due, refused.attempted, refused.accepted, refused.failed, refused.skipped),
            (1, 1, 0, 1, 0)
        );
        assert_eq!(refused.failures.len(), 1);
        assert_eq!(refused.failures[0].code, "TOAST_SHOW_FAILED_0x80004005 (test refusal)");
        assert_eq!(refused.failures[0].attempts, 1);
        assert_eq!(refused.failures[0].retry_in, Some(15));
        assert!(!refused.failures[0].exhausted);
        assert!(!store.get_task("t1").unwrap().reminded, "refused toast must stay pending");

        // The next timer tick is still inside the 15s backoff: it must not call
        // Windows again and must not mark the task.
        let backed_off = deliver_due_reminders(&store, &mut retry, |_| -> Result<(), String> {
            panic!("task retried before backoff elapsed")
        });
        assert_eq!(
            (backed_off.due, backed_off.attempted, backed_off.accepted, backed_off.failed, backed_off.skipped),
            (1, 0, 0, 0, 1)
        );
        assert!(!store.get_task("t1").unwrap().reminded);

        // Simulate the backoff elapsing.
        retry.next_try.insert("t1".into(), Instant::now() - Duration::from_secs(1));

        let accepted = deliver_due_reminders(&store, &mut retry, |_| Ok(()));
        assert_eq!(
            (accepted.due, accepted.attempted, accepted.accepted, accepted.failed, accepted.skipped),
            (1, 1, 1, 0, 0)
        );
        assert_eq!(accepted.delivered_ids, vec!["t1".to_string()]);
        assert!(store.get_task("t1").unwrap().reminded);
        assert!(retry.attempts.is_empty());
        assert!(!retry.exhausted.contains("t1"));

        let again = deliver_due_reminders(&store, &mut retry, |_| -> Result<(), String> {
            panic!("already reminded task notified twice")
        });
        assert_eq!(again.due, 0);
        drop(store);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn only_due_open_tasks_notify_and_mark_after_acceptance() {
        let (store, path) = temp_store();
        store.create_task(task("due", 5, 10)).unwrap();
        store.create_task(task("future", 60, 0)).unwrap();
        store.create_task(task("done", 5, 10)).unwrap();
        store.complete_task("done").unwrap();

        let mut retry = ReminderRetry::default();
        let mut seen = Vec::new();
        let report = deliver_due_reminders(&store, &mut retry, |t| {
            assert!(!store.get_task(&t.id).unwrap().reminded, "must not mark before Shell accepts");
            seen.push(t.id.clone());
            Ok(())
        });
        assert_eq!(seen, vec!["due".to_string()]);
        assert_eq!(
            (report.due, report.attempted, report.accepted, report.failed, report.errors),
            (1, 1, 1, 0, 0)
        );
        assert!(store.get_task("due").unwrap().reminded);
        assert!(!store.get_task("future").unwrap().reminded);
        assert!(!store.get_task("done").unwrap().reminded);
        drop(store);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn repeated_failures_are_bounded_and_remain_pending_for_restart() {
        let (store, path) = temp_store();
        store.create_task(task("t1", 5, 10)).unwrap();
        let mut retry = ReminderRetry::default();

        for attempt in 1..=REMINDER_MAX_ATTEMPTS {
            retry.next_try.insert("t1".into(), Instant::now() - Duration::from_secs(1));
            let report = deliver_due_reminders(&store, &mut retry, |_| {
                Err("TOAST_DISABLED_FOR_USER (test)".to_string())
            });
            assert_eq!(report.attempted, 1, "attempt {attempt}");
            assert_eq!(report.accepted, 0);
            assert_eq!(report.failed, 1);
            assert_eq!(report.failures[0].attempts, attempt);
            assert!(!store.get_task("t1").unwrap().reminded);
            if attempt == REMINDER_MAX_ATTEMPTS {
                assert!(report.failures[0].exhausted);
                assert_eq!(report.failures[0].retry_in, None);
            } else {
                assert!(!report.failures[0].exhausted);
                assert!(report.failures[0].retry_in.is_some());
            }
        }
        assert!(retry.exhausted.contains("t1"));

        // Further ticks in this process skip the task: no toast spam.
        let skipped = deliver_due_reminders(&store, &mut retry, |_| -> Result<(), String> {
            panic!("exhausted reminder must not be retried until restart")
        });
        assert_eq!((skipped.due, skipped.attempted, skipped.skipped), (1, 0, 1));
        assert!(!store.get_task("t1").unwrap().reminded);

        // A fresh process starts with a fresh budget; storage kept reminded=0.
        let mut restarted = ReminderRetry::default();
        let recovered = deliver_due_reminders(&store, &mut restarted, |_| Ok(()));
        assert_eq!((recovered.accepted, recovered.failed), (1, 0));
        assert!(store.get_task("t1").unwrap().reminded);
        drop(store);
        let _ = std::fs::remove_file(path);
    }
}
