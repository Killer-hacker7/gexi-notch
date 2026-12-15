use serde::Serialize;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use windows::core::{w, BOOL, PCWSTR, PWSTR};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetDC, GetMonitorInfoW, GetPixel, ReleaseDC, BITMAPINFOHEADER, HDC,
    HMONITOR, MONITORINFOEXW,
};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::NetworkManagement::WiFi::{
    wlan_interface_state_connected, WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory,
    WlanOpenHandle, WLAN_INTERFACE_INFO_LIST,
};
use windows::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
    CRED_TYPE_GENERIC,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, EnumClipboardFormats,
    GetClipboardData, GetClipboardFormatNameW, GetClipboardOwner, OpenClipboard,
    RemoveClipboardFormatListener, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_SZ,
};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, ShellExecuteW, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClassNameW, GetCursorPos,
    GetForegroundWindow, GetMessageW, GetWindowLongPtrW, GetWindowLongW, GetWindowRect,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, PostQuitMessage,
    RegisterClassW, SetWindowLongPtrW, SetWindowLongW, SetWindowPos, TranslateMessage,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MOVESIZEEND, GWLP_USERDATA, GWL_EXSTYLE, HWND_MESSAGE,
    MSG, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_SHOWNORMAL, WINEVENT_OUTOFCONTEXT, WM_APP,
    WM_CLIPBOARDUPDATE, WM_DESTROY, WM_DISPLAYCHANGE, WM_POWERBROADCAST, WNDCLASSW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

const MONITORINFOF_PRIMARY_FLAG: u32 = 1;
const WM_FOREGROUND_CHANGED: u32 = WM_APP + 1;
static WATCHER_HWND: AtomicIsize = AtomicIsize::new(0);

/// Physical geometry and DPI scale of a connected Windows monitor.
#[derive(Debug, Clone, Serialize)]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
    pub is_primary: bool,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub scale: f64,
}

/// Applies `WS_EX_NOACTIVATE` and `WS_EX_TOOLWINDOW` to the notch window so
/// hovering or showing it never steals focus from the active application and
/// it stays absent from the taskbar and Alt+Tab.
pub fn configure_notch_window(hwnd_raw: isize) -> anyhow::Result<()> {
    let hwnd = HWND(hwnd_raw as *mut std::ffi::c_void);
    // SAFETY: `hwnd` is obtained directly from a live Tauri `WebviewWindow` on the
    // main UI thread, and we only read/update its extended window style flags.
    unsafe {
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let new_style = ex_style | (WS_EX_NOACTIVATE.0 as i32) | (WS_EX_TOOLWINDOW.0 as i32);
        SetWindowLongW(hwnd, GWL_EXSTYLE, new_style);
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        )?;
    }
    Ok(())
}

/// Toggles `WS_EX_NOACTIVATE` so the notch can accept keyboard focus when
/// explicitly requested (e.g. via hotkey or clicking an input) and return to
/// non-activating mode when collapsed.
pub fn set_notch_no_activate(hwnd_raw: isize, no_activate: bool) -> anyhow::Result<()> {
    let hwnd = HWND(hwnd_raw as *mut std::ffi::c_void);
    // SAFETY: `hwnd` is a valid Tauri `WebviewWindow` handle; mutating
    // `WS_EX_NOACTIVATE` and calling `SetWindowPos` with `SWP_FRAMECHANGED` is
    // standard Win32 window-style management.
    unsafe {
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let flag = WS_EX_NOACTIVATE.0 as i32;
        let new_style = if no_activate {
            ex_style | flag
        } else {
            ex_style & !flag
        };
        if new_style != ex_style {
            SetWindowLongW(hwnd, GWL_EXSTYLE, new_style);
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            )?;
        }
    }
    Ok(())
}

/// Enumerates all active monitors with their physical bounds and DPI scale.
pub fn list_monitors() -> Vec<MonitorInfo> {
    let mut monitors: Vec<MonitorInfo> = Vec::new();
    let ptr = (&mut monitors as *mut Vec<MonitorInfo>) as isize;
    // SAFETY: `EnumDisplayMonitors` invokes `enum_monitor_proc` synchronously on
    // this thread with `ptr` pointing to `monitors`, which outlives the call.
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(enum_monitor_proc), LPARAM(ptr));
    }
    for (idx, m) in monitors.iter_mut().enumerate() {
        let suffix = if m.is_primary { " (Primary)" } else { "" };
        m.name = format!(
            "Display {} · {}x{} @ {}%{}",
            idx + 1,
            m.width,
            m.height,
            (m.scale * 100.0).round() as i32,
            suffix
        );
    }
    monitors
}

/// Resolves the preferred monitor by `id`, falling back to the primary monitor
/// (e.g. when an external monitor is unplugged).
pub fn resolve_monitor(preferred_id: Option<&str>) -> MonitorInfo {
    let monitors = list_monitors();
    if let Some(id) = preferred_id {
        if let Some(found) = monitors.iter().find(|m| m.id == id) {
            return found.clone();
        }
    }
    if let Some(primary) = monitors.iter().find(|m| m.is_primary) {
        return primary.clone();
    }
    monitors.into_iter().next().unwrap_or(MonitorInfo {
        id: "primary".to_string(),
        name: "Display 1 (Primary)".to_string(),
        is_primary: true,
        left: 0,
        top: 0,
        width: 1920,
        height: 1080,
        scale: 1.0,
    })
}

unsafe extern "system" fn enum_monitor_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    // SAFETY: `lparam` was passed from `list_monitors` as a valid `&mut Vec<MonitorInfo>`.
    let monitors = unsafe { &mut *(lparam.0 as *mut Vec<MonitorInfo>) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;

    // SAFETY: `info.monitorInfo.cbSize` is initialized to the exact struct size.
    if unsafe { GetMonitorInfoW(hmonitor, &mut info.monitorInfo as *mut _ as *mut _) }.as_bool() {
        let r = info.monitorInfo.rcMonitor;
        let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY_FLAG) != 0;
        let len = info
            .szDevice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(info.szDevice.len());
        let id = String::from_utf16_lossy(&info.szDevice[..len]);

        let mut dpi_x: u32 = 96;
        let mut dpi_y: u32 = 96;
        // SAFETY: `hmonitor` is a valid monitor handle provided by `EnumDisplayMonitors`.
        let scale = unsafe {
            if GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok()
                && dpi_x > 0
            {
                f64::from(dpi_x) / 96.0
            } else {
                1.0
            }
        };

        monitors.push(MonitorInfo {
            id,
            name: String::new(),
            is_primary,
            left: r.left,
            top: r.top,
            width: r.right - r.left,
            height: r.bottom - r.top,
            scale,
        });
    }
    BOOL(1)
}

/// Returns `true` if a full-screen application (exclusive D3D, presentation mode,
/// or a borderless window covering `target_monitor`) is currently in the foreground.
pub fn is_foreground_fullscreen(notch_hwnd_raw: isize, target_monitor: &MonitorInfo) -> bool {
    // SAFETY: `SHQueryUserNotificationState` takes a valid out-pointer to `QUERY_USER_NOTIFICATION_STATE`.
    if let Ok(state) = unsafe { SHQueryUserNotificationState() } {
        if state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE {
            return true;
        }
    }

    // SAFETY: Win32 foreground window inspection APIs on a live `HWND`.
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || (fg.0 as isize) == notch_hwnd_raw {
            return false;
        }
        if !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return false;
        }

        let mut class_buf = [0u16; 64];
        let len = GetClassNameW(fg, &mut class_buf);
        if len > 0 {
            let class_name = String::from_utf16_lossy(&class_buf[..len as usize]);
            if matches!(
                class_name.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return false;
            }
        }

        let mut rect = RECT::default();
        if GetWindowRect(fg, &mut rect).is_ok() {
            return rect.left <= target_monitor.left
                && rect.top <= target_monitor.top
                && rect.right >= target_monitor.left + target_monitor.width
                && rect.bottom >= target_monitor.top + target_monitor.height;
        }
    }

    false
}

/// Hidden message-only window and WinEvent hook that listens for `WM_DISPLAYCHANGE`,
/// `WM_POWERBROADCAST` (resume), and foreground window changes without polling.
pub struct DisplayEventWatcher {
    hwnd: Arc<AtomicIsize>,
    thread: Option<JoinHandle<()>>,
}

struct WatcherCallbacks {
    on_display_or_resume: Arc<dyn Fn() + Send + Sync>,
    on_foreground_change: Arc<dyn Fn() + Send + Sync>,
}

impl DisplayEventWatcher {
    pub fn start<F1, F2>(on_display_or_resume: F1, on_foreground_change: F2) -> Self
    where
        F1: Fn() + Send + Sync + 'static,
        F2: Fn() + Send + Sync + 'static,
    {
        let hwnd_store = Arc::new(AtomicIsize::new(0));
        let hwnd_thread = Arc::clone(&hwnd_store);
        let callbacks = WatcherCallbacks {
            on_display_or_resume: Arc::new(on_display_or_resume),
            on_foreground_change: Arc::new(on_foreground_change),
        };

        let thread = std::thread::spawn(move || {
            let class_name = w!("GexiDisplayWatcher");
            // SAFETY: `GetModuleHandleW(None)` returns the current executable module handle.
            let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };

            let wc = WNDCLASSW {
                lpfnWndProc: Some(display_wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: class_name,
                ..Default::default()
            };

            // SAFETY: `wc` is stack-allocated with static class name string and valid wndproc.
            unsafe {
                let _ = RegisterClassW(&wc);
            }

            let cb_box = Box::new(callbacks);
            let cb_ptr = Box::into_raw(cb_box) as isize;

            // SAFETY: Creates a hidden `HWND_MESSAGE` window for OS broadcast messages;
            // `cb_ptr` is freed on `WM_DESTROY`.
            let hwnd = unsafe {
                CreateWindowExW(
                    Default::default(),
                    class_name,
                    w!("GexiDisplayWatcher"),
                    Default::default(),
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    Some(hinstance.into()),
                    None,
                )
            };

            let Ok(hwnd) = hwnd else {
                // SAFETY: `cb_ptr` was created with `Box::into_raw` and window creation failed.
                unsafe {
                    drop(Box::from_raw(cb_ptr as *mut WatcherCallbacks));
                }
                return;
            };

            // SAFETY: Associates `cb_ptr` with `hwnd` before entering the message loop.
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, cb_ptr);
            }
            hwnd_thread.store(hwnd.0 as isize, Ordering::SeqCst);
            WATCHER_HWND.store(hwnd.0 as isize, Ordering::SeqCst);

            // SAFETY: Out-of-context WinEvent hooks on this message-loop thread; unhooked below.
            let hook_fg = unsafe {
                SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            };
            // SAFETY: Out-of-context WinEvent hook for window move/resize end.
            let hook_move = unsafe {
                SetWinEventHook(
                    EVENT_SYSTEM_MOVESIZEEND,
                    EVENT_SYSTEM_MOVESIZEEND,
                    None,
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            };

            let mut msg = MSG::default();
            // SAFETY: Standard Win32 `GetMessageW` loop for this thread's message-only window.
            unsafe {
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if !hook_fg.0.is_null() {
                    let _ = UnhookWinEvent(hook_fg);
                }
                if !hook_move.0.is_null() {
                    let _ = UnhookWinEvent(hook_move);
                }
            }
            WATCHER_HWND.store(0, Ordering::SeqCst);
        });

        Self {
            hwnd: hwnd_store,
            thread: Some(thread),
        }
    }
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _dwms_event_time: u32,
) {
    let raw = WATCHER_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        let target = HWND(raw as *mut std::ffi::c_void);
        // SAFETY: `WATCHER_HWND` is non-zero only while the watcher `HWND` is alive.
        unsafe {
            let _ = PostMessageW(Some(target), WM_FOREGROUND_CHANGED, WPARAM(0), LPARAM(0));
        }
    }
}

impl Drop for DisplayEventWatcher {
    fn drop(&mut self) {
        let raw = self.hwnd.swap(0, Ordering::SeqCst);
        if raw != 0 {
            let hwnd = HWND(raw as *mut std::ffi::c_void);
            // SAFETY: Posts `WM_DESTROY` / `WM_QUIT` to the watcher thread's valid `hwnd`.
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_DESTROY, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

unsafe extern "system" fn display_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_DISPLAYCHANGE => {
            // SAFETY: `GWLP_USERDATA` holds `Box<WatcherCallbacks>` until `WM_DESTROY`.
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
            if ptr != 0 {
                let cbs = unsafe { &*(ptr as *const WatcherCallbacks) };
                (cbs.on_display_or_resume)();
            }
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            let code = wparam.0 as u32;
            if code == PBT_APMRESUMEAUTOMATIC || code == PBT_APMRESUMESUSPEND {
                // SAFETY: `GWLP_USERDATA` holds `Box<WatcherCallbacks>` until `WM_DESTROY`.
                let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
                if ptr != 0 {
                    let cbs = unsafe { &*(ptr as *const WatcherCallbacks) };
                    (cbs.on_display_or_resume)();
                }
            }
            LRESULT(1)
        }
        WM_FOREGROUND_CHANGED => {
            // SAFETY: `GWLP_USERDATA` holds `Box<WatcherCallbacks>` until `WM_DESTROY`.
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
            if ptr != 0 {
                let cbs = unsafe { &*(ptr as *const WatcherCallbacks) };
                (cbs.on_foreground_change)();
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: Reclaims the boxed callbacks once on window destruction and exits the loop.
            let ptr = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            if ptr != 0 {
                unsafe {
                    drop(Box::from_raw(ptr as *mut WatcherCallbacks));
                }
            }
            unsafe {
                let _ = DestroyWindow(hwnd);
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        // SAFETY: Delegates unhandled messages to `DefWindowProcW`.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

const CF_DIB_FMT: u32 = 8;
const CF_UNICODETEXT_FMT: u32 = 13;

/// Captured clipboard payload ready for policy filtering and storage.
pub enum ClipboardPayload {
    Text(String),
    PngImage(Vec<u8>),
}

pub struct ClipboardCapture {
    pub source_exe: String,
    pub format_names: Vec<String>,
    pub can_include_in_history: Option<u32>,
    pub payload: ClipboardPayload,
}

/// Hidden message-only window using `AddClipboardFormatListener` (zero polling).
pub struct ClipboardWatcher {
    hwnd: Arc<AtomicIsize>,
    thread: Option<JoinHandle<()>>,
}

impl ClipboardWatcher {
    pub fn start<F>(on_capture: F) -> Self
    where
        F: Fn(ClipboardCapture) + Send + Sync + 'static,
    {
        let hwnd_store = Arc::new(AtomicIsize::new(0));
        let hwnd_thread = Arc::clone(&hwnd_store);
        let callback: Arc<dyn Fn(ClipboardCapture) + Send + Sync> = Arc::new(on_capture);

        let thread = std::thread::spawn(move || {
            let class_name = w!("GexiClipboardWatcher");
            // SAFETY: `GetModuleHandleW(None)` returns the current executable module handle.
            let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };

            let wc = WNDCLASSW {
                lpfnWndProc: Some(clipboard_wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: class_name,
                ..Default::default()
            };

            // SAFETY: `wc` is stack-allocated with static class name and valid wndproc.
            unsafe {
                let _ = RegisterClassW(&wc);
            }

            let cb_box = Box::new(callback);
            let cb_ptr = Box::into_raw(cb_box) as isize;

            // SAFETY: Creates a hidden `HWND_MESSAGE` window; `cb_ptr` is freed on `WM_DESTROY`.
            let hwnd = unsafe {
                CreateWindowExW(
                    Default::default(),
                    class_name,
                    w!("GexiClipboardWatcher"),
                    Default::default(),
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    Some(hinstance.into()),
                    None,
                )
            };

            let Ok(hwnd) = hwnd else {
                // SAFETY: `cb_ptr` was created with `Box::into_raw` and window creation failed.
                unsafe {
                    drop(Box::from_raw(
                        cb_ptr as *mut Arc<dyn Fn(ClipboardCapture) + Send + Sync>,
                    ));
                }
                return;
            };

            // SAFETY: Associates `cb_ptr` with `hwnd` and registers clipboard format listener.
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, cb_ptr);
                let _ = AddClipboardFormatListener(hwnd);
            }
            hwnd_thread.store(hwnd.0 as isize, Ordering::SeqCst);

            let mut msg = MSG::default();
            // SAFETY: Standard Win32 `GetMessageW` loop for this thread's message-only window.
            unsafe {
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let _ = RemoveClipboardFormatListener(hwnd);
            }
        });

        Self {
            hwnd: hwnd_store,
            thread: Some(thread),
        }
    }
}

impl Drop for ClipboardWatcher {
    fn drop(&mut self) {
        let raw = self.hwnd.swap(0, Ordering::SeqCst);
        if raw != 0 {
            let hwnd = HWND(raw as *mut std::ffi::c_void);
            // SAFETY: Posts `WM_DESTROY` to the watcher thread's valid `hwnd`.
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_DESTROY, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

unsafe extern "system" fn clipboard_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLIPBOARDUPDATE => {
            if let Some(capture) = read_clipboard(hwnd) {
                // SAFETY: `GWLP_USERDATA` holds `Box<Arc<dyn Fn(ClipboardCapture)>>` until `WM_DESTROY`.
                let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
                if ptr != 0 {
                    let cb =
                        unsafe { &*(ptr as *const Arc<dyn Fn(ClipboardCapture) + Send + Sync>) };
                    cb(capture);
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: Reclaims the boxed callback once on window destruction and exits the loop.
            let ptr = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            if ptr != 0 {
                unsafe {
                    drop(Box::from_raw(
                        ptr as *mut Arc<dyn Fn(ClipboardCapture) + Send + Sync>,
                    ));
                }
            }
            unsafe {
                let _ = DestroyWindow(hwnd);
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        // SAFETY: Delegates unhandled messages to `DefWindowProcW`.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn clipboard_owner_exe_name() -> String {
    // SAFETY: Queries the clipboard owner (or foreground fallback) process executable name.
    unsafe {
        let owner = GetClipboardOwner().ok().filter(|h| !h.0.is_null());
        let hwnd = owner.unwrap_or_else(|| GetForegroundWindow());
        if hwnd.0.is_null() {
            return String::new();
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return String::new();
        }
        let Ok(proc_handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            proc_handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(proc_handle);
        if !ok || len == 0 {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        full.rsplit('\\').next().unwrap_or("").to_string()
    }
}

fn read_clipboard(hwnd: HWND) -> Option<ClipboardCapture> {
    let source_exe = clipboard_owner_exe_name();

    // SAFETY: Opens the system clipboard scoped to this function and always closes it.
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return None;
        }

        let mut format_names = Vec::new();
        let mut can_include_in_history: Option<u32> = None;
        let mut has_unicode = false;
        let mut has_dib = false;

        let mut fmt = EnumClipboardFormats(0);
        while fmt != 0 {
            if fmt == CF_UNICODETEXT_FMT {
                has_unicode = true;
            } else if fmt == CF_DIB_FMT {
                has_dib = true;
            } else if fmt >= 0xC000 {
                let mut name_buf = [0u16; 128];
                let n = GetClipboardFormatNameW(fmt, &mut name_buf);
                if n > 0 {
                    let name = String::from_utf16_lossy(&name_buf[..n as usize]);
                    if name.eq_ignore_ascii_case("CanIncludeInClipboardHistory") {
                        if let Ok(handle) = GetClipboardData(fmt) {
                            let hglobal = HGLOBAL(handle.0);
                            let ptr = GlobalLock(hglobal);
                            if !ptr.is_null() && GlobalSize(hglobal) >= 4 {
                                can_include_in_history = Some(*(ptr as *const u32));
                            }
                            if !ptr.is_null() {
                                let _ = GlobalUnlock(hglobal);
                            }
                        }
                    }
                    format_names.push(name);
                }
            }
            fmt = EnumClipboardFormats(fmt);
        }

        let payload = if has_unicode {
            read_unicode_text()
        } else if has_dib {
            read_dib_as_png()
        } else {
            None
        };

        let _ = CloseClipboard();

        payload.map(|p| ClipboardCapture {
            source_exe,
            format_names,
            can_include_in_history,
            payload: p,
        })
    }
}

unsafe fn read_unicode_text() -> Option<ClipboardPayload> {
    // SAFETY: Caller holds the open clipboard; we lock `HGLOBAL` and read UTF-16 up to NUL.
    unsafe {
        let handle = GetClipboardData(CF_UNICODETEXT_FMT).ok()?;
        let hglobal = HGLOBAL(handle.0);
        let ptr = GlobalLock(hglobal) as *const u16;
        if ptr.is_null() {
            return None;
        }
        let max_units = GlobalSize(hglobal) / 2;
        let slice = std::slice::from_raw_parts(ptr, max_units);
        let len = slice.iter().position(|&c| c == 0).unwrap_or(max_units);
        let text = String::from_utf16_lossy(&slice[..len]);
        let _ = GlobalUnlock(hglobal);
        if text.trim().is_empty() {
            None
        } else {
            Some(ClipboardPayload::Text(text))
        }
    }
}

unsafe fn read_dib_as_png() -> Option<ClipboardPayload> {
    // SAFETY: Caller holds the open clipboard; validates `BITMAPINFOHEADER` bounds before reading pixels.
    unsafe {
        let handle = GetClipboardData(CF_DIB_FMT).ok()?;
        let hglobal = HGLOBAL(handle.0);
        let size = GlobalSize(hglobal);
        if size < std::mem::size_of::<BITMAPINFOHEADER>() {
            return None;
        }
        let ptr = GlobalLock(hglobal) as *const u8;
        if ptr.is_null() {
            return None;
        }
        let data = std::slice::from_raw_parts(ptr, size);
        let result = encode_dib_to_png(data);
        let _ = GlobalUnlock(hglobal);
        result
    }
}

fn encode_dib_to_png(dib: &[u8]) -> Option<ClipboardPayload> {
    if dib.len() < std::mem::size_of::<BITMAPINFOHEADER>() {
        return None;
    }
    // SAFETY: Length checked above; `read_unaligned` safely reads header bytes.
    let header: BITMAPINFOHEADER =
        unsafe { std::ptr::read_unaligned(dib.as_ptr() as *const BITMAPINFOHEADER) };

    let header_size = header.biSize as usize;
    if header_size < std::mem::size_of::<BITMAPINFOHEADER>() || header_size > dib.len() {
        return None;
    }
    let width = header.biWidth;
    let height_raw = header.biHeight;
    if width <= 0 || height_raw == 0 || width > 8192 || height_raw.abs() > 8192 {
        return None;
    }
    let height = height_raw.unsigned_abs();
    let width_u = width as u32;
    let top_down = height_raw < 0;
    let bpp = header.biBitCount;
    if bpp != 24 && bpp != 32 {
        return None;
    }
    let mask_bytes = if header.biCompression == 3 { 12 } else { 0 };
    let pixel_offset = header_size + mask_bytes;
    if pixel_offset > dib.len() {
        return None;
    }

    let bytes_per_pixel = (bpp / 8) as usize;
    let stride = (width as usize * bytes_per_pixel).div_ceil(4) * 4;
    let needed = stride.checked_mul(height as usize)?;
    if pixel_offset + needed > dib.len() {
        return None;
    }
    let pixels = &dib[pixel_offset..pixel_offset + needed];

    let mut rgba = vec![0u8; (width_u as usize) * (height as usize) * 4];
    for y in 0..(height as usize) {
        let src_y = if top_down {
            y
        } else {
            (height as usize) - 1 - y
        };
        let row = &pixels[src_y * stride..src_y * stride + (width as usize) * bytes_per_pixel];
        for x in 0..(width as usize) {
            let s = x * bytes_per_pixel;
            let d = (y * (width as usize) + x) * 4;
            rgba[d] = row[s + 2];
            rgba[d + 1] = row[s + 1];
            rgba[d + 2] = row[s];
            rgba[d + 3] = if bytes_per_pixel == 4 {
                let a = row[s + 3];
                if a == 0 {
                    255
                } else {
                    a
                }
            } else {
                255
            };
        }
    }

    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width_u, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&rgba).ok()?;
    }
    Some(ClipboardPayload::PngImage(out))
}

/// Copies UTF-8 text to the Windows clipboard.
pub fn write_clipboard_text(text: &str) -> anyhow::Result<()> {
    let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = utf16.len() * 2;
    // SAFETY: Allocates movable `HGLOBAL`, copies UTF-16 bytes, and transfers ownership to `SetClipboardData`.
    unsafe {
        OpenClipboard(None)?;
        let _ = EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len)?;
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = CloseClipboard();
            anyhow::bail!("GlobalLock failed");
        }
        std::ptr::copy_nonoverlapping(utf16.as_ptr(), ptr, utf16.len());
        let _ = GlobalUnlock(hmem);
        if SetClipboardData(CF_UNICODETEXT_FMT, Some(HANDLE(hmem.0))).is_err() {
            let _ = CloseClipboard();
            anyhow::bail!("SetClipboardData failed");
        }
        let _ = CloseClipboard();
    }
    Ok(())
}

/// Opens an `http://` or `https://` URL in the user's default browser.
pub fn open_url_in_browser(url: &str) -> anyhow::Result<()> {
    let trimmed = url.trim();
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        anyhow::bail!("Only http and https URLs are allowed");
    }
    let wide: Vec<u16> = trimmed.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` is a NUL-terminated UTF-16 string valid for the duration of `ShellExecuteW`.
    let res = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        anyhow::bail!("Failed to open URL in default browser");
    }
    Ok(())
}

/// Opens an existing directory in Windows Explorer.
pub fn open_folder_in_explorer(path: &std::path::Path) -> anyhow::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    if !path.is_dir() {
        anyhow::bail!("Directory does not exist");
    }
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is a NUL-terminated UTF-16 string valid for the duration of `ShellExecuteW`.
    let res = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        anyhow::bail!("Failed to open folder");
    }
    Ok(())
}

/// Hardware status snapshot (battery, Wi-Fi, volume).
#[derive(Debug, Clone, Serialize)]
pub struct HardwareStatus {
    pub battery_percent: Option<u8>,
    pub charging: bool,
    pub wifi_connected: bool,
    pub volume_percent: Option<u8>,
    pub muted: bool,
}

pub fn read_hardware_status() -> HardwareStatus {
    let (battery_percent, charging) = read_battery_status();
    let wifi_connected = read_wifi_connected();
    let (volume_percent, muted) = read_volume_status();
    HardwareStatus {
        battery_percent,
        charging,
        wifi_connected,
        volume_percent,
        muted,
    }
}

fn read_battery_status() -> (Option<u8>, bool) {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a stack-allocated `SYSTEM_POWER_STATUS` out-parameter.
    if unsafe { GetSystemPowerStatus(&mut status) }.is_ok() {
        let pct = if status.BatteryLifePercent == 255 {
            None
        } else {
            Some(status.BatteryLifePercent)
        };
        let charging = status.ACLineStatus == 1;
        (pct, charging)
    } else {
        (None, false)
    }
}

fn read_wifi_connected() -> bool {
    let mut negotiated = 0u32;
    let mut handle = HANDLE::default();
    // SAFETY: `WlanOpenHandle` and `WlanEnumInterfaces` allocate/free via Win32 WLAN APIs.
    unsafe {
        if WlanOpenHandle(2, None, &mut negotiated, &mut handle) != 0 {
            return false;
        }
        let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        let connected =
            if WlanEnumInterfaces(handle, None, &mut list_ptr) == 0 && !list_ptr.is_null() {
                let count = (*list_ptr).dwNumberOfItems as usize;
                let items = std::slice::from_raw_parts((*list_ptr).InterfaceInfo.as_ptr(), count);
                let any_conn = items
                    .iter()
                    .any(|info| info.isState == wlan_interface_state_connected);
                WlanFreeMemory(list_ptr as *const _);
                any_conn
            } else {
                false
            };
        let _ = WlanCloseHandle(handle, None);
        connected
    }
}

fn read_volume_status() -> (Option<u8>, bool) {
    // SAFETY: Initializes COM on this thread (if not already), queries default audio endpoint, and cleans up.
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let should_uninit = hr.is_ok();
        let result = (|| -> windows::core::Result<(u8, bool)> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            let scalar = endpoint.GetMasterVolumeLevelScalar()?;
            let muted = endpoint.GetMute()?.as_bool();
            Ok(((scalar * 100.0).round().clamp(0.0, 100.0) as u8, muted))
        })();
        if should_uninit {
            CoUninitialize();
        }
        match result {
            Ok((pct, muted)) => (Some(pct), muted),
            Err(_) => (None, false),
        }
    }
}

pub fn set_system_volume(percent: u8) -> anyhow::Result<()> {
    let scalar = (percent.min(100) as f32) / 100.0;
    // SAFETY: Initializes COM on this thread (if not already), sets default audio endpoint volume, and cleans up.
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let should_uninit = hr.is_ok();
        let result = (|| -> windows::core::Result<()> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            endpoint.SetMasterVolumeLevelScalar(scalar, std::ptr::null())?;
            Ok(())
        })();
        if should_uninit {
            CoUninitialize();
        }
        result.map_err(|e| anyhow::anyhow!("Failed to set volume: {e}"))
    }
}

/// Returns the executable name of the foreground window (e.g. `code.exe`), if any.
pub fn foreground_app_name() -> Option<String> {
    // SAFETY: Queries foreground window and its owning process image name.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let proc_handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            proc_handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(proc_handle);
        if !ok || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        full.rsplit('\\')
            .next()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
    }
}

/// Returns seconds elapsed since the last keyboard or mouse input.
pub fn user_idle_seconds() -> u64 {
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `info.cbSize` is set to the exact size of `LASTINPUTINFO`.
    unsafe {
        if GetLastInputInfo(&mut info).as_bool() {
            let now_ms = GetTickCount();
            let elapsed_ms = now_ms.wrapping_sub(info.dwTime);
            u64::from(elapsed_ms / 1000)
        } else {
            0
        }
    }
}

/// Returns the local date formatted as `YYYY-MM-DD`.
pub fn local_date_ymd() -> String {
    // SAFETY: `GetLocalTime` fills a stack-allocated `SYSTEMTIME`.
    let st = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
pub struct MediaTrackInfo {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub has_session: bool,
    pub position_secs: Option<u64>,
    pub duration_secs: Option<u64>,
    pub volume_percent: Option<u8>,
}

pub fn read_media_session() -> MediaTrackInfo {
    let (volume_percent, _) = read_volume_status();
    let result = (|| -> windows::core::Result<MediaTrackInfo> {
        let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;
        let session = mgr.GetCurrentSession()?;
        let props = session.TryGetMediaPropertiesAsync()?.get()?;
        let title = props.Title()?.to_string_lossy();
        let artist = props.Artist()?.to_string_lossy();
        let playback = session.GetPlaybackInfo()?;
        let status = playback.PlaybackStatus()?;
        let playing = status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        let (position_secs, duration_secs) = match session.GetTimelineProperties() {
            Ok(tl) => {
                let pos = tl
                    .Position()
                    .ok()
                    .map(|t| (t.Duration.max(0) / 10_000_000) as u64);
                let dur = tl
                    .EndTime()
                    .ok()
                    .map(|t| (t.Duration.max(0) / 10_000_000) as u64)
                    .filter(|&d| d > 0);
                (pos, dur)
            }
            Err(_) => (None, None),
        };
        Ok(MediaTrackInfo {
            title,
            artist,
            playing,
            has_session: true,
            position_secs,
            duration_secs,
            volume_percent,
        })
    })();
    match result {
        Ok(info) => info,
        Err(_) => MediaTrackInfo {
            volume_percent,
            ..Default::default()
        },
    }
}

pub fn control_media_session(action: &str) -> anyhow::Result<()> {
    if let Some(rest) = action.strip_prefix("volume:") {
        let pct: u8 = rest
            .trim()
            .parse()
            .map_err(|_| anyhow::anyhow!("Invalid volume value"))?;
        return set_system_volume(pct);
    }
    let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;
    let session = mgr.GetCurrentSession()?;
    if let Some(rest) = action.strip_prefix("seek:") {
        let secs: i64 = rest
            .trim()
            .parse()
            .map_err(|_| anyhow::anyhow!("Invalid seek position"))?;
        let ticks = secs.max(0).saturating_mul(10_000_000);
        let _ = session.TryChangePlaybackPositionAsync(ticks)?.get()?;
        return Ok(());
    }
    match action {
        "play_pause" => {
            let _ = session.TryTogglePlayPauseAsync()?.get()?;
        }
        "next" => {
            let _ = session.TrySkipNextAsync()?.get()?;
        }
        "previous" => {
            let _ = session.TrySkipPreviousAsync()?.get()?;
        }
        _ => anyhow::bail!("Unknown media action: {action}"),
    }
    Ok(())
}

/// Saves a secret string in Windows Credential Manager (never logged or written to JSON).
pub fn save_credential(target: &str, secret: &str) -> anyhow::Result<()> {
    let mut target_utf16: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    let mut blob = secret.as_bytes().to_vec();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target_utf16.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: `cred` points to live UTF-16 target and byte slice for the duration of `CredWriteW`.
    unsafe {
        CredWriteW(&cred, 0)?;
    }
    Ok(())
}

/// Reads a secret string from Windows Credential Manager.
pub fn read_credential(target: &str) -> Option<String> {
    let target_utf16: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    let mut cred_ptr: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: `CredReadW` allocates `*mut CREDENTIALW` freed via `CredFree` below.
    unsafe {
        if CredReadW(
            PCWSTR(target_utf16.as_ptr()),
            CRED_TYPE_GENERIC,
            Some(0),
            &mut cred_ptr,
        )
        .is_err()
            || cred_ptr.is_null()
        {
            return None;
        }
        let cred = &*cred_ptr;
        let out = if !cred.CredentialBlob.is_null() && cred.CredentialBlobSize > 0 {
            let bytes =
                std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize);
            String::from_utf8(bytes.to_vec()).ok()
        } else {
            None
        };
        CredFree(cred_ptr as *const _);
        out
    }
}

/// Deletes a secret from Windows Credential Manager.
pub fn delete_credential(target: &str) -> anyhow::Result<()> {
    let target_utf16: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `target_utf16` is a valid NUL-terminated UTF-16 string.
    unsafe {
        let _ = CredDeleteW(PCWSTR(target_utf16.as_ptr()), CRED_TYPE_GENERIC, Some(0));
    }
    Ok(())
}

/// Returns the current cursor `(x, y)` in physical screen coordinates.
pub fn cursor_pos() -> Option<(i32, i32)> {
    let mut pt = POINT::default();
    // SAFETY: `pt` is a stack-allocated `POINT` out-parameter.
    if unsafe { GetCursorPos(&mut pt) }.is_ok() {
        Some((pt.x, pt.y))
    } else {
        None
    }
}

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("Gexi");

pub fn is_autostart_enabled() -> bool {
    let mut hkey = HKEY::default();
    // SAFETY: Queries `HKCU\...\Run\Gexi` without modifying registry state.
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, Some(0), KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let exists = RegQueryValueExW(hkey, RUN_VALUE, None, None, None, None).is_ok();
        let _ = RegCloseKey(hkey);
        exists
    }
}

pub fn set_autostart_enabled(enabled: bool) -> anyhow::Result<()> {
    let mut hkey = HKEY::default();
    // SAFETY: Opens `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` for writing `Gexi` entry.
    unsafe {
        RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, Some(0), KEY_WRITE, &mut hkey).ok()?;
        let res = if enabled {
            let exe = std::env::current_exe()?;
            let quoted = format!("\"{}\"", exe.to_string_lossy());
            let utf16: Vec<u16> = quoted.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = std::slice::from_raw_parts(utf16.as_ptr() as *const u8, utf16.len() * 2);
            RegSetValueExW(hkey, RUN_VALUE, Some(0), REG_SZ, Some(bytes)).ok()
        } else {
            let _ = RegDeleteValueW(hkey, RUN_VALUE);
            Ok(())
        };
        let _ = RegCloseKey(hkey);
        res?;
    }
    Ok(())
}

/// Samples a few screen pixels just below the notch area to determine whether
/// the underlying desktop or active app background is light (`true`) or dark (`false`).
pub fn sample_backdrop_is_light(monitor: &MonitorInfo) -> bool {
    let sample_y = monitor.top + (46.0 * monitor.scale).round() as i32;
    let xs = [
        monitor.left + monitor.width / 2 - 80,
        monitor.left + monitor.width / 2,
        monitor.left + monitor.width / 2 + 80,
    ];
    // SAFETY: Acquires the screen DC, reads 3 pixels with `GetPixel`, and releases the DC.
    unsafe {
        let hdc = GetDC(None);
        if hdc.is_invalid() {
            return false;
        }
        let mut total_lum = 0.0f64;
        let mut count = 0u32;
        for x in xs {
            let color = GetPixel(hdc, x, sample_y);
            if color.0 != u32::MAX {
                let r = f64::from(color.0 & 0xFF);
                let g = f64::from((color.0 >> 8) & 0xFF);
                let b = f64::from((color.0 >> 16) & 0xFF);
                total_lum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
                count += 1;
            }
        }
        let _ = ReleaseDC(None, hdc);
        if count == 0 {
            false
        } else {
            (total_lum / f64::from(count)) > 145.0
        }
    }
}

/// Reads the Windows system timezone key and maps it to a sensible default city.
pub fn detect_desktop_city() -> Option<String> {
    let subkey: Vec<u16> = "SYSTEM\\CurrentControlSet\\Control\\TimeZoneInformation\0"
        .encode_utf16()
        .collect();
    let value_name: Vec<u16> = "TimeZoneKeyName\0".encode_utf16().collect();
    let mut hkey = HKEY::default();
    // SAFETY: `subkey` is NUL-terminated UTF-16; `hkey` receives an open registry handle.
    let open_ok = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
    }
    .is_ok();
    if !open_ok {
        return None;
    }

    let mut buf = [0u16; 128];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: `buf` is a stack-allocated UTF-16 buffer of `bytes` bytes; `hkey` is closed immediately after.
    let q_ok = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(value_name.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut bytes),
        )
    }
    .is_ok();
    // SAFETY: `hkey` was opened by `RegOpenKeyExW`.
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if !q_ok || bytes < 2 {
        return None;
    }
    let len = (bytes as usize / 2).min(buf.len());
    let tz = String::from_utf16_lossy(&buf[..len])
        .trim_end_matches('\0')
        .to_string();

    let city = match tz.as_str() {
        "India Standard Time" => "New Delhi",
        "GMT Standard Time" => "London",
        "W. Europe Standard Time" | "Central Europe Standard Time" => "Berlin",
        "Romance Standard Time" => "Paris",
        "Eastern Standard Time" | "US Eastern Standard Time" => "New York",
        "Central Standard Time" => "Chicago",
        "Mountain Standard Time" => "Denver",
        "Pacific Standard Time" => "Los Angeles",
        "Tokyo Standard Time" => "Tokyo",
        "Singapore Standard Time" => "Singapore",
        "China Standard Time" => "Shanghai",
        "AUS Eastern Standard Time" => "Sydney",
        "Arabian Standard Time" => "Dubai",
        _ => return None,
    };
    Some(city.to_string())
}
