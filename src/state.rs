use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, AtomicU8, AtomicU32, AtomicU64, Ordering};

use windows::Win32::UI::WindowsAndMessaging::HICON;

pub const FLAG_ENABLED: u8 = 0b0000_0001;
pub const FLAG_CTRL: u8 = 0b0000_0010;
pub const FLAG_ALT: u8 = 0b0000_0100;
pub const FLAG_WIN: u8 = 0b0000_1000;
pub const MOD_MASK: u8 = FLAG_CTRL | FLAG_ALT | FLAG_WIN;

// Single-byte bitfield keeps hook-path state checks cheap.
static STATE_FLAGS: AtomicU8 = AtomicU8::new(FLAG_ENABLED);
// 256 VK codes packed into 4 x 64-bit words for O(1) tracked-key checks.
static REMAPPED_DOWN: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

static ICON_ACTIVE: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static ICON_INACTIVE: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);

#[must_use]
pub fn state_flags() -> u8 {
    STATE_FLAGS.load(Ordering::Relaxed)
}

#[must_use]
pub fn is_remapping_enabled() -> bool {
    (state_flags() & FLAG_ENABLED) != 0
}

/// Toggles remapping state.
///
/// Returns `true` when remapping is enabled after the toggle.
pub fn toggle_remapping_state() -> bool {
    let previous = STATE_FLAGS.fetch_xor(FLAG_ENABLED, Ordering::Relaxed);
    (previous & FLAG_ENABLED) == 0
}

pub fn set_modifier_flag(bit: u8, is_down: bool) {
    if is_down {
        let _ = STATE_FLAGS.fetch_or(bit, Ordering::Relaxed);
    } else {
        let _ = STATE_FLAGS.fetch_and(!bit, Ordering::Relaxed);
    }
}

pub fn clear_modifier_flags() {
    let _ = STATE_FLAGS.fetch_and(!MOD_MASK, Ordering::Relaxed);
}

fn remapped_down_index(vk: u32) -> Option<(usize, u64)> {
    if vk > 0xFF {
        return None;
    }
    // 0..=255 -> (word index, bit mask)
    let word_index = (vk as usize) / 64;
    let bit_mask = 1u64 << (vk as usize % 64);
    Some((word_index, bit_mask))
}

pub fn set_remapped_down(vk: u32, is_down: bool) {
    let Some((word_index, bit_mask)) = remapped_down_index(vk) else {
        return;
    };

    if is_down {
        let _ = REMAPPED_DOWN[word_index].fetch_or(bit_mask, Ordering::Relaxed);
    } else {
        let _ = REMAPPED_DOWN[word_index].fetch_and(!bit_mask, Ordering::Relaxed);
    }
}

#[must_use]
pub fn is_remapped_down(vk: u32) -> bool {
    let Some((word_index, bit_mask)) = remapped_down_index(vk) else {
        return false;
    };

    (REMAPPED_DOWN[word_index].load(Ordering::Relaxed) & bit_mask) != 0
}

#[must_use]
pub fn all_remapped_up() -> bool {
    REMAPPED_DOWN
        .iter()
        .all(|word| word.load(Ordering::Relaxed) == 0)
}

pub fn set_active_icon(icon: HICON) {
    ICON_ACTIVE.store(icon.0, Ordering::Relaxed);
}

pub fn set_inactive_icon(icon: HICON) {
    ICON_INACTIVE.store(icon.0, Ordering::Relaxed);
}

#[must_use]
pub fn active_icon() -> HICON {
    HICON(ICON_ACTIVE.load(Ordering::Relaxed))
}

#[must_use]
pub fn inactive_icon() -> HICON {
    HICON(ICON_INACTIVE.load(Ordering::Relaxed))
}

#[must_use]
pub fn current_tray_icon() -> HICON {
    if is_remapping_enabled() {
        active_icon()
    } else {
        inactive_icon()
    }
}

pub fn set_taskbar_created_msg(msg: u32) {
    TASKBAR_CREATED_MSG.store(msg, Ordering::Relaxed);
}

#[must_use]
pub fn taskbar_created_msg() -> u32 {
    TASKBAR_CREATED_MSG.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::{FLAG_ALT, FLAG_CTRL, FLAG_ENABLED, FLAG_WIN, MOD_MASK};

    fn clear_modifiers_in_flags(flags: u8) -> u8 {
        flags & !MOD_MASK
    }

    #[test]
    fn clear_modifiers_preserves_enabled_bit() {
        let flags = FLAG_ENABLED | FLAG_CTRL | FLAG_ALT | FLAG_WIN;
        let cleared = clear_modifiers_in_flags(flags);
        assert_eq!(cleared & FLAG_ENABLED, FLAG_ENABLED);
    }

    #[test]
    fn clear_modifiers_removes_all_modifier_bits() {
        let flags = FLAG_CTRL | FLAG_ALT | FLAG_WIN;
        let cleared = clear_modifiers_in_flags(flags);
        assert_eq!(cleared, 0);
    }
}
