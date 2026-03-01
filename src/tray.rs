use std::mem::size_of;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DefWindowProcW, DestroyMenu, DestroyWindow, GetCursorPos, HICON,
    KillTimer, MF_SEPARATOR, MF_STRING, PostQuitMessage, SetForegroundWindow, SetTimer,
    TPM_RIGHTBUTTON, TrackPopupMenu, WM_COMMAND, WM_DESTROY, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER,
    WM_USER, WM_WTSSESSION_CHANGE,
};
use windows::core::{PCWSTR, w};

use crate::error::{AppError, AppResult};
use crate::hook::flush_all_remapped_down;
use crate::log;
use crate::state::{
    active_icon, clear_modifier_flags, current_tray_icon, inactive_icon, is_remapping_enabled,
    taskbar_created_msg, toggle_remapping_state,
};

pub const WM_TRAY_ICON: u32 = WM_USER + 1;
const TRAY_ICON_ID: u32 = 1;
const IDM_TOGGLE: usize = 1001;
const IDM_QUIT: usize = 1002;
const TRAY_RESTORE_TIMER_ID: usize = 0xD0;
const TRAY_RETRY_DELAYS_MS: [u32; 3] = [0, 100, 250];
const WTS_CONSOLE_CONNECT_EVENT: u32 = 0x1;
const WTS_REMOTE_CONNECT_EVENT: u32 = 0x3;
const WTS_SESSION_LOCK_EVENT: u32 = 0x7;
const WTS_SESSION_UNLOCK_EVENT: u32 = 0x8;

static TRAY_RESTORE_ATTEMPT: AtomicU32 = AtomicU32::new(0);

fn restore_delay_for_attempt(attempt_index: usize) -> Option<u32> {
    TRAY_RETRY_DELAYS_MS.get(attempt_index).copied()
}

fn set_tip(buf: &mut [u16], text: &str) {
    let mut index = 0;
    let max = buf.len().saturating_sub(1);
    for unit in text.encode_utf16().take(max) {
        buf[index] = unit;
        index += 1;
    }
    buf[index] = 0;
}

unsafe fn make_tray_data(hwnd: HWND, icon: HICON) -> NOTIFYICONDATAW {
    // `cbSize` must match the concrete NOTIFYICONDATAW struct version.
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_ICON,
        hIcon: icon,
        ..Default::default()
    };
    set_tip(&mut data.szTip, "DvoraQ");
    data
}

/// # Safety
///
/// `hwnd` must refer to a valid window owned by this process for tray callbacks.
pub(crate) unsafe fn add_tray_icon(hwnd: HWND, icon: HICON) -> AppResult<()> {
    let data = unsafe { make_tray_data(hwnd, icon) };
    let added = unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
    if !added.as_bool() {
        let error_code = unsafe { GetLastError().0 };
        log::internal(&format!("add_tray_icon failed: GetLastError={error_code}"));
        return Err(AppError::win32_code("failed to add tray icon", error_code));
    }

    Ok(())
}

/// # Safety
///
/// `hwnd` must refer to the existing tray owner window used during registration.
pub(crate) unsafe fn update_tray_icon(hwnd: HWND, icon: HICON) -> AppResult<()> {
    let data = unsafe { make_tray_data(hwnd, icon) };
    let updated = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    if !updated.as_bool() {
        let error_code = unsafe { GetLastError().0 };
        log::internal(&format!(
            "update_tray_icon failed: GetLastError={error_code}"
        ));
        return Err(AppError::win32_code(
            "failed to update tray icon",
            error_code,
        ));
    }

    Ok(())
}

/// # Safety
///
/// `hwnd` must refer to the tray owner window used during registration.
pub(crate) unsafe fn remove_tray_icon(hwnd: HWND) {
    let mut data = unsafe { make_tray_data(hwnd, HICON(std::ptr::null_mut())) };
    // For delete, hWnd + uID identify the item; icon/message fields are ignored.
    data.uFlags = windows::Win32::UI::Shell::NOTIFY_ICON_DATA_FLAGS(0);
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
}

pub fn toggle_remapping(hwnd: HWND) {
    let now_enabled = toggle_remapping_state();
    let icon = if now_enabled {
        active_icon()
    } else {
        inactive_icon()
    };
    if unsafe { update_tray_icon(hwnd, icon) }.is_err() {
        let _ = toggle_remapping_state();
        log::internal("toggle_remapping reverted due to tray icon update failure");
        return;
    }

    if !now_enabled {
        flush_all_remapped_down();
    }
}

unsafe fn show_context_menu(hwnd: HWND) {
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else {
        return;
    };

    let toggle_label = if is_remapping_enabled() {
        w!("Disable remapping")
    } else {
        w!("Enable remapping")
    };

    unsafe {
        let _ = AppendMenuW(menu, MF_STRING, IDM_TOGGLE, toggle_label);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, IDM_QUIT, w!("Quit"));
    }

    let mut pt = POINT::default();
    let _ = unsafe { GetCursorPos(&mut pt) };
    // Required for reliable dismissal behavior of tray popup menus.
    let _ = unsafe { SetForegroundWindow(hwnd) };
    let _ = unsafe { TrackPopupMenu(menu, TPM_RIGHTBUTTON, pt.x, pt.y, Some(0), hwnd, None) };
    let _ = unsafe { DestroyMenu(menu) };
}

unsafe fn restore_tray_icon(hwnd: HWND) -> bool {
    // Keep this non-blocking because it runs on the UI message-loop thread.
    if unsafe { add_tray_icon(hwnd, current_tray_icon()) }.is_ok() {
        log::internal("tray icon restored with NIM_ADD after TaskbarCreated");
        return true;
    }

    if unsafe { update_tray_icon(hwnd, current_tray_icon()) }.is_ok() {
        log::internal("tray icon restored with NIM_MODIFY after TaskbarCreated");
        true
    } else {
        log::internal("tray icon restore failed after TaskbarCreated");
        false
    }
}

unsafe fn schedule_restore_attempt(hwnd: HWND) {
    let attempt_index = TRAY_RESTORE_ATTEMPT.load(Ordering::Relaxed) as usize;
    let Some(delay_ms) = restore_delay_for_attempt(attempt_index) else {
        log::internal("tray icon restore exhausted retry attempts");
        return;
    };

    if delay_ms == 0 {
        unsafe { run_restore_attempt(hwnd) };
        return;
    }

    let timer_id = unsafe { SetTimer(Some(hwnd), TRAY_RESTORE_TIMER_ID, delay_ms, None) };
    if timer_id == 0 {
        log::internal("failed to schedule tray restore timer");
    }
}

unsafe fn run_restore_attempt(hwnd: HWND) {
    let attempt_index = TRAY_RESTORE_ATTEMPT.load(Ordering::Relaxed) as usize;
    if unsafe { restore_tray_icon(hwnd) } {
        TRAY_RESTORE_ATTEMPT.store(0, Ordering::Relaxed);
        let _ = unsafe { KillTimer(Some(hwnd), TRAY_RESTORE_TIMER_ID) };
        return;
    }

    TRAY_RESTORE_ATTEMPT.store((attempt_index + 1) as u32, Ordering::Relaxed);
    unsafe { schedule_restore_attempt(hwnd) };
}

unsafe fn begin_restore_cycle(hwnd: HWND) {
    let _ = unsafe { KillTimer(Some(hwnd), TRAY_RESTORE_TIMER_ID) };
    TRAY_RESTORE_ATTEMPT.store(0, Ordering::Relaxed);
    unsafe { schedule_restore_attempt(hwnd) };
}

fn should_flush_after_session_change(event: u32) -> bool {
    event == WTS_SESSION_LOCK_EVENT
}

fn should_clear_after_session_change(event: u32) -> bool {
    event == WTS_SESSION_LOCK_EVENT
        || event == WTS_SESSION_UNLOCK_EVENT
        || event == WTS_CONSOLE_CONNECT_EVENT
        || event == WTS_REMOTE_CONNECT_EVENT
}

fn session_event_name(event: u32) -> &'static str {
    match event {
        WTS_SESSION_LOCK_EVENT => "WTS_SESSION_LOCK",
        WTS_SESSION_UNLOCK_EVENT => "WTS_SESSION_UNLOCK",
        WTS_CONSOLE_CONNECT_EVENT => "WTS_CONSOLE_CONNECT",
        WTS_REMOTE_CONNECT_EVENT => "WTS_REMOTE_CONNECT",
        _ => "OTHER",
    }
}

pub(crate) unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    let taskbar_created = taskbar_created_msg();
    if taskbar_created != 0 && msg == taskbar_created {
        // Explorer restart drops tray icons; re-register when taskbar returns.
        log::internal("received TaskbarCreated; attempting tray icon restore");
        unsafe { begin_restore_cycle(hwnd) };
        return LRESULT(0);
    }

    match msg {
        WM_TRAY_ICON => match l.0 as u32 {
            WM_LBUTTONUP => {
                toggle_remapping(hwnd);
            }
            WM_RBUTTONUP => {
                unsafe { show_context_menu(hwnd) };
            }
            _ => {}
        },
        WM_COMMAND => {
            let command_id = w.0 & 0xffff;
            match command_id {
                IDM_TOGGLE => toggle_remapping(hwnd),
                IDM_QUIT => {
                    let _ = unsafe { DestroyWindow(hwnd) };
                }
                _ => {}
            }
        }
        WM_TIMER => {
            if w.0 == TRAY_RESTORE_TIMER_ID {
                let _ = unsafe { KillTimer(Some(hwnd), TRAY_RESTORE_TIMER_ID) };
                unsafe { run_restore_attempt(hwnd) };
            }
        }
        WM_WTSSESSION_CHANGE => {
            let event = w.0 as u32;
            if should_flush_after_session_change(event) {
                flush_all_remapped_down();
                log::internal(&format!(
                    "session change: {} -> flushed remapped key state",
                    session_event_name(event)
                ));
            }
            if should_clear_after_session_change(event) {
                clear_modifier_flags();
                log::internal(&format!(
                    "session change: {} -> cleared modifier flags",
                    session_event_name(event)
                ));
            }
        }
        WM_DESTROY => {
            let _ = unsafe { KillTimer(Some(hwnd), TRAY_RESTORE_TIMER_ID) };
            unsafe { remove_tray_icon(hwnd) };
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::{
        WTS_CONSOLE_CONNECT_EVENT, WTS_REMOTE_CONNECT_EVENT, WTS_SESSION_LOCK_EVENT,
        WTS_SESSION_UNLOCK_EVENT, restore_delay_for_attempt, session_event_name,
        should_clear_after_session_change, should_flush_after_session_change,
    };

    #[test]
    fn restore_delay_sequence_matches_expected_backoff() {
        assert_eq!(restore_delay_for_attempt(0), Some(0));
        assert_eq!(restore_delay_for_attempt(1), Some(100));
        assert_eq!(restore_delay_for_attempt(2), Some(250));
    }

    #[test]
    fn restore_delay_is_none_after_last_attempt() {
        assert_eq!(restore_delay_for_attempt(3), None);
        assert_eq!(restore_delay_for_attempt(100), None);
    }

    #[test]
    fn clear_after_unlock_and_connect_events() {
        assert!(should_clear_after_session_change(WTS_SESSION_LOCK_EVENT));
        assert!(should_clear_after_session_change(WTS_SESSION_UNLOCK_EVENT));
        assert!(should_clear_after_session_change(WTS_CONSOLE_CONNECT_EVENT));
        assert!(should_clear_after_session_change(WTS_REMOTE_CONNECT_EVENT));
        assert!(!should_clear_after_session_change(0xFFFF_FFFF));
    }

    #[test]
    fn flush_only_on_lock_event() {
        assert!(should_flush_after_session_change(WTS_SESSION_LOCK_EVENT));
        assert!(!should_flush_after_session_change(WTS_SESSION_UNLOCK_EVENT));
        assert!(!should_flush_after_session_change(
            WTS_CONSOLE_CONNECT_EVENT
        ));
        assert!(!should_flush_after_session_change(WTS_REMOTE_CONNECT_EVENT));
        assert!(!should_flush_after_session_change(0xFFFF_FFFF));
    }

    #[test]
    fn session_event_names_are_stable() {
        assert_eq!(
            session_event_name(WTS_SESSION_LOCK_EVENT),
            "WTS_SESSION_LOCK"
        );
        assert_eq!(
            session_event_name(WTS_SESSION_UNLOCK_EVENT),
            "WTS_SESSION_UNLOCK"
        );
        assert_eq!(
            session_event_name(WTS_CONSOLE_CONNECT_EVENT),
            "WTS_CONSOLE_CONNECT"
        );
        assert_eq!(
            session_event_name(WTS_REMOTE_CONNECT_EVENT),
            "WTS_REMOTE_CONNECT"
        );
        assert_eq!(session_event_name(123456), "OTHER");
    }
}
