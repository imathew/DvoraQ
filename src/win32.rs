use std::mem::size_of;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT,
    WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyIcon, HHOOK, HICON, HMENU, HWND_MESSAGE, IMAGE_ICON, LR_DEFAULTSIZE,
    LoadImageW, MB_OK, MessageBoxW, RegisterClassW, RegisterWindowMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, WH_KEYBOARD_LL, WNDCLASSW,
};
use windows::core::{PCWSTR, w};

use crate::error::{AppError, AppResult};
use crate::log;

pub struct HandleGuard(pub HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub struct IconGuard(pub HICON);

impl Drop for IconGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

pub struct HookGuard(pub HHOOK);

impl Drop for HookGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWindowsHookEx(self.0);
        }
    }
}

pub struct SessionNotificationGuard(pub HWND);

impl Drop for SessionNotificationGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = WTSUnRegisterSessionNotification(self.0);
        }
    }
}

pub struct TrayIconGuard {
    hwnd: HWND,
    installed: bool,
}

impl TrayIconGuard {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            installed: false,
        }
    }

    pub fn mark_installed(&mut self) {
        self.installed = true;
    }

    pub fn disarm(&mut self) {
        self.installed = false;
    }
}

impl Drop for TrayIconGuard {
    fn drop(&mut self) {
        if self.installed {
            // Best-effort cleanup: tray APIs can fail silently during process teardown.
            unsafe { crate::tray::remove_tray_icon(self.hwnd) };
        }
    }
}

pub fn module_instance() -> AppResult<HINSTANCE> {
    let module = unsafe { GetModuleHandleW(PCWSTR::null()) }
        .map_err(|err| AppError::win32("failed to get module handle", err))?;
    Ok(HINSTANCE(module.0))
}

unsafe fn load_icon_from_resource(instance: HINSTANCE, id: u16) -> AppResult<HICON> {
    // MAKEINTRESOURCEW-style conversion for integer resource IDs.
    let name = PCWSTR(id as usize as *const u16);
    let handle = unsafe { LoadImageW(Some(instance), name, IMAGE_ICON, 0, 0, LR_DEFAULTSIZE) }
        .map_err(|err| AppError::win32("failed to load icon resource", err))?;
    Ok(HICON(handle.0))
}

pub fn create_icon_active(instance: HINSTANCE) -> AppResult<HICON> {
    unsafe { load_icon_from_resource(instance, 2) }
}

pub fn create_icon_inactive(instance: HINSTANCE) -> AppResult<HICON> {
    unsafe { load_icon_from_resource(instance, 3) }
}

pub fn register_window_class(
    instance: HINSTANCE,
    wnd_proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
) -> AppResult<()> {
    let window_class = WNDCLASSW {
        hInstance: instance,
        lpszClassName: w!("DvoraQHiddenWindow"),
        lpfnWndProc: Some(wnd_proc),
        ..Default::default()
    };
    let atom = unsafe { RegisterClassW(&window_class) };
    if atom == 0 {
        let error = windows::core::Error::from_win32();
        log::internal(&format!("register_window_class failed: {error}"));
        return Err(AppError::win32("failed to register window class", error));
    }
    Ok(())
}

pub fn create_message_window(instance: HINSTANCE) -> AppResult<HWND> {
    // Message-only window: no visible UI, only receives tray/menu messages.
    unsafe {
        CreateWindowExW(
            Default::default(),
            w!("DvoraQHiddenWindow"),
            w!("DvoraQ"),
            Default::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            Some(HMENU(std::ptr::null_mut())),
            Some(instance),
            None,
        )
    }
    .map_err(|err| AppError::win32("failed to create message window", err))
}

pub fn register_session_notification(hwnd: HWND) -> AppResult<()> {
    unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) }
        .map_err(|err| AppError::win32("failed to register session notification", err))
}

pub fn register_taskbar_created_message() -> AppResult<u32> {
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    if taskbar_created == 0 {
        let error = windows::core::Error::from_win32();
        log::internal(&format!("register TaskbarCreated message failed: {error}"));
        return Err(AppError::win32(
            "failed to register TaskbarCreated message",
            error,
        ));
    }
    Ok(taskbar_created)
}

pub fn acquire_single_instance_mutex() -> AppResult<HANDLE> {
    let mutex = unsafe { CreateMutexW(None, false, w!("Local\\DvoraQ.Singleton")) }
        .map_err(|err| AppError::win32("failed to create single-instance mutex", err))?;

    let last_error = unsafe { GetLastError() };
    if last_error == ERROR_ALREADY_EXISTS {
        let _ = unsafe { CloseHandle(mutex) };
        log::internal("single-instance mutex already exists");
        return Err(AppError::AlreadyRunning);
    }

    Ok(mutex)
}

pub fn install_keyboard_hook(
    instance: HINSTANCE,
    hook_proc: unsafe extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT,
) -> AppResult<HHOOK> {
    unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), Some(instance), 0) }
        .map_err(|err| AppError::win32("failed to install keyboard hook", err))
}

pub fn send_synthetic_key_event(vk: u32, key_up: bool) -> bool {
    let flags = if key_up {
        KEYEVENTF_KEYUP
    } else {
        KEYBD_EVENT_FLAGS(0)
    };
    // Best-effort scan code: 0 means no mapping available and preserves prior behavior.
    let scan_code = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_VSC) } as u16;

    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk as u16),
                wScan: scan_code,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };

    unsafe { SendInput(&[input], size_of::<INPUT>() as i32) == 1 }
}

pub fn show_error_dialog(message: &str) {
    let mut wide: Vec<u16> = message.encode_utf16().collect();
    wide.push(0);
    unsafe {
        let _ = MessageBoxW(None, PCWSTR(wide.as_ptr()), w!("DvoraQ"), MB_OK);
    }
}
