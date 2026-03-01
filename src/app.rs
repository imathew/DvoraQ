use windows::Win32::Foundation::GetLastError;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, TranslateMessage,
};

use crate::error::{AppError, AppResult};
use crate::hook::{flush_all_remapped_down, hook_proc};
use crate::log;
use crate::state::{set_active_icon, set_inactive_icon, set_taskbar_created_msg};
use crate::tray::{add_tray_icon, wnd_proc};
use crate::win32::{
    HandleGuard, HookGuard, IconGuard, SessionNotificationGuard, TrayIconGuard,
    acquire_single_instance_mutex, create_icon_active, create_icon_inactive, create_message_window,
    install_keyboard_hook, module_instance, register_session_notification,
    register_taskbar_created_message, register_window_class,
};

pub fn run() -> AppResult<()> {
    // Hold a single-instance mutex for the entire process lifetime.
    let single_instance_mutex = acquire_single_instance_mutex()?;
    let _mutex_guard = HandleGuard(single_instance_mutex);

    // Load immutable process resources.
    let instance = module_instance()?;

    let active = create_icon_active(instance)?;
    let inactive = create_icon_inactive(instance)?;
    set_active_icon(active);
    set_inactive_icon(inactive);
    let _active_icon_guard = IconGuard(active);
    let _inactive_icon_guard = IconGuard(inactive);

    let taskbar_created = register_taskbar_created_message()?;
    set_taskbar_created_msg(taskbar_created);

    // Install the message-only window and keyboard hook.
    register_window_class(instance, wnd_proc)?;
    let hwnd = create_message_window(instance)?;
    let _session_notification_guard = match register_session_notification(hwnd) {
        Ok(()) => Some(SessionNotificationGuard(hwnd)),
        Err(error) => {
            log::internal(&format!(
                "session notification registration failed; continuing without it: {error:?}"
            ));
            None
        }
    };

    let hook = install_keyboard_hook(instance, hook_proc)?;
    let _hook_guard = HookGuard(hook);

    // Register tray icon once the window is available.
    let mut tray_guard = TrayIconGuard::new(hwnd);
    unsafe { add_tray_icon(hwnd, active)? };
    tray_guard.mark_installed();

    // Standard Win32 message loop.
    let mut msg = MSG::default();
    loop {
        let message_result = unsafe { GetMessageW(&mut msg, None, 0, 0).0 };
        if message_result == -1 {
            // If the loop fails, ensure no remapped key remains logically held down.
            flush_all_remapped_down();
            let error_code = unsafe { GetLastError().0 };
            log::internal(&format!(
                "message loop failed with GetLastError={error_code}"
            ));
            return Err(AppError::win32_code("message loop failed", error_code));
        }
        if message_result == 0 {
            break;
        }

        let _ = unsafe { TranslateMessage(&msg) };
        unsafe { DispatchMessageW(&msg) };
    }

    // Normal shutdown path: release any tracked synthetic keydown state.
    flush_all_remapped_down();
    tray_guard.disarm();

    Ok(())
}
