use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, KBDLLHOOKSTRUCT, KBDLLHOOKSTRUCT_FLAGS, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
    WM_SYSKEYUP,
};

use crate::log;
use crate::remap::{remap, remap_u8};
use crate::state::{
    FLAG_ALT, FLAG_CTRL, FLAG_ENABLED, FLAG_WIN, MOD_MASK, is_remapped_down, set_modifier_flag,
    set_remapped_down, state_flags,
};
use crate::win32::send_synthetic_key_event;

const LLKHF_INJECTED_FLAG: KBDLLHOOKSTRUCT_FLAGS = KBDLLHOOKSTRUCT_FLAGS(0x10);

#[derive(Debug, PartialEq, Eq)]
enum RemapDecision {
    SendMapped,
    ConsumeKeyUp,
    PassThrough,
}

fn modifier_flag_for_vk(vk: u32) -> Option<u8> {
    if vk == VK_LCONTROL.0 as u32 || vk == VK_RCONTROL.0 as u32 || vk == VK_CONTROL.0 as u32 {
        return Some(FLAG_CTRL);
    }
    if vk == VK_LMENU.0 as u32 || vk == VK_RMENU.0 as u32 || vk == VK_MENU.0 as u32 {
        return Some(FLAG_ALT);
    }
    if vk == VK_LWIN.0 as u32 || vk == VK_RWIN.0 as u32 {
        return Some(FLAG_WIN);
    }
    None
}

fn decide_remap_action(
    should_remap_now: bool,
    is_up: bool,
    had_remapped_down: bool,
    send_succeeded: bool,
) -> RemapDecision {
    if should_remap_now && send_succeeded {
        return RemapDecision::SendMapped;
    }

    if is_up && had_remapped_down {
        return RemapDecision::ConsumeKeyUp;
    }

    RemapDecision::PassThrough
}

pub(crate) fn flush_all_remapped_down() {
    // If remapping is toggled off while keys are held, synthesize key-up for
    // any remapped key still tracked as down to avoid stuck-key behavior.
    if crate::state::all_remapped_up() {
        return;
    }

    for source_vk in 0u32..=0xFF {
        if !is_remapped_down(source_vk) {
            continue;
        }

        if let Some(mapped_vk) = remap(source_vk) {
            let _ = send_synthetic_key_event(mapped_vk, true);
        }
        set_remapped_down(source_vk, false);
    }
}

/// # Safety
///
/// This is registered with `SetWindowsHookExW` and must only be called by Windows
/// with valid hook callback parameters.
pub(crate) unsafe extern "system" fn hook_proc(
    code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    // Windows requires forwarding when code < 0.
    if code < 0 {
        return unsafe { CallNextHookEx(None, code, w_param, l_param) };
    }

    let kb = unsafe { &*(l_param.0 as *const KBDLLHOOKSTRUCT) };
    // Events injected via SendInput must not be remapped again.
    let injected = (kb.flags & LLKHF_INJECTED_FLAG) != KBDLLHOOKSTRUCT_FLAGS(0);
    if injected {
        return unsafe { CallNextHookEx(None, code, w_param, l_param) };
    }

    let msg = w_param.0 as u32;
    let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

    // Virtual-key table is byte-sized; ignore out-of-range values defensively.
    if kb.vkCode > 0xFF {
        return unsafe { CallNextHookEx(None, code, w_param, l_param) };
    }

    if is_down || is_up {
        if let Some(modifier_flag) = modifier_flag_for_vk(kb.vkCode) {
            set_modifier_flag(modifier_flag, is_down);
            return unsafe { CallNextHookEx(None, code, w_param, l_param) };
        }
        if kb.vkCode == VK_SHIFT.0 as u32 {
            // Shift intentionally does not suppress remapping; pass through.
            return unsafe { CallNextHookEx(None, code, w_param, l_param) };
        }

        if let Some(new_vk) = remap_u8(kb.vkCode as u8) {
            // Preserve key up/down symmetry across toggles/modifier transitions.
            let had_remapped_down = is_remapped_down(kb.vkCode);
            let state = state_flags();
            // Ctrl/Alt/Win disable remapping for shortcut compatibility.
            // Shift is intentionally excluded so shifted typing still maps.
            let should_remap_now = (state & FLAG_ENABLED) != 0 && (state & MOD_MASK) == 0;
            let new_vk_u32 = new_vk as u32;
            let send_succeeded = should_remap_now && send_synthetic_key_event(new_vk_u32, is_up);

            if should_remap_now && !send_succeeded {
                log::internal(&format!(
                    "SendInput failed for mapped vk={} source={} is_up={}",
                    new_vk_u32, kb.vkCode, is_up
                ));
            }

            match decide_remap_action(should_remap_now, is_up, had_remapped_down, send_succeeded) {
                RemapDecision::SendMapped => {
                    set_remapped_down(kb.vkCode, is_down);
                    return LRESULT(1);
                }
                RemapDecision::ConsumeKeyUp => {
                    // If this key was previously remapped-down, emit mapped key-up even when
                    // remapping is currently suppressed (for example, modifier pressed mid-hold).
                    if !send_synthetic_key_event(new_vk_u32, true) {
                        log::internal(&format!(
                            "SendInput failed for consumed mapped key-up vk={} source={}",
                            new_vk_u32, kb.vkCode
                        ));
                    }
                    set_remapped_down(kb.vkCode, false);
                    return LRESULT(1);
                }
                RemapDecision::PassThrough => {
                    return unsafe { CallNextHookEx(None, code, w_param, l_param) };
                }
            }
        }
    }

    unsafe { CallNextHookEx(None, code, w_param, l_param) }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RWIN,
        VK_SHIFT,
    };

    use super::{RemapDecision, decide_remap_action, modifier_flag_for_vk};
    use crate::state::{FLAG_ALT, FLAG_CTRL, FLAG_WIN};

    #[test]
    fn sends_mapped_when_enabled_and_send_succeeds() {
        let decision = decide_remap_action(true, false, false, true);
        assert_eq!(decision, RemapDecision::SendMapped);
    }

    #[test]
    fn consumes_key_up_for_previous_remap_when_now_disabled() {
        let decision = decide_remap_action(false, true, true, false);
        assert_eq!(decision, RemapDecision::ConsumeKeyUp);
    }

    #[test]
    fn passes_through_when_disabled_and_no_previous_remap() {
        let decision = decide_remap_action(false, false, false, false);
        assert_eq!(decision, RemapDecision::PassThrough);
    }

    #[test]
    fn passes_through_when_send_fails_on_key_down() {
        let decision = decide_remap_action(true, false, false, false);
        assert_eq!(decision, RemapDecision::PassThrough);
    }

    #[test]
    fn modifier_mapping_includes_left_right_and_generic_ctrl_alt_win() {
        assert_eq!(modifier_flag_for_vk(VK_LCONTROL.0 as u32), Some(FLAG_CTRL));
        assert_eq!(modifier_flag_for_vk(VK_RCONTROL.0 as u32), Some(FLAG_CTRL));
        assert_eq!(modifier_flag_for_vk(VK_CONTROL.0 as u32), Some(FLAG_CTRL));

        assert_eq!(modifier_flag_for_vk(VK_LMENU.0 as u32), Some(FLAG_ALT));
        assert_eq!(modifier_flag_for_vk(VK_RMENU.0 as u32), Some(FLAG_ALT));
        assert_eq!(modifier_flag_for_vk(VK_MENU.0 as u32), Some(FLAG_ALT));

        assert_eq!(modifier_flag_for_vk(VK_LWIN.0 as u32), Some(FLAG_WIN));
        assert_eq!(modifier_flag_for_vk(VK_RWIN.0 as u32), Some(FLAG_WIN));
    }

    #[test]
    fn modifier_mapping_excludes_shift_and_non_modifiers() {
        assert_eq!(modifier_flag_for_vk(VK_SHIFT.0 as u32), None);
        assert_eq!(modifier_flag_for_vk(0x41), None);
    }
}
