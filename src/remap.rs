// number row
const VK_MINUS: u32 = 0xBD;
const VK_EQUALS: u32 = 0xBB;

// top letter row
const VK_Q: u32 = 0x51;
const VK_W: u32 = 0x57;
const VK_E: u32 = 0x45;
const VK_R: u32 = 0x52;
const VK_T: u32 = 0x54;
const VK_Y: u32 = 0x59;
const VK_U: u32 = 0x55;
const VK_I: u32 = 0x49;
const VK_O: u32 = 0x4F;
const VK_P: u32 = 0x50;
const VK_BRACKETLEFT: u32 = 0xDB;
const VK_BRACKETRIGHT: u32 = 0xDD;

// middle letter row
const VK_S: u32 = 0x53;
const VK_D: u32 = 0x44;
const VK_F: u32 = 0x46;
const VK_G: u32 = 0x47;
const VK_H: u32 = 0x48;
const VK_J: u32 = 0x4A;
const VK_K: u32 = 0x4B;
const VK_L: u32 = 0x4C;
const VK_SEMICOLON: u32 = 0xBA;
const VK_APOSTROPHE: u32 = 0xDE;

// bottom letter row
const VK_Z: u32 = 0x5A;
const VK_X: u32 = 0x58;
const VK_C: u32 = 0x43;
const VK_V: u32 = 0x56;
const VK_B: u32 = 0x42;
const VK_N: u32 = 0x4E;
const VK_COMMA: u32 = 0xBC;
const VK_PERIOD: u32 = 0xBE;
const VK_SLASH: u32 = 0xBF;

const NO_MAP: u8 = 0;

const fn build_remap_table() -> [u8; 256] {
    let mut map = [NO_MAP; 256];

    // number row
    map[VK_MINUS as usize] = VK_BRACKETLEFT as u8;
    map[VK_EQUALS as usize] = VK_BRACKETRIGHT as u8;

    // top letter row
    map[VK_Q as usize] = VK_APOSTROPHE as u8;
    map[VK_W as usize] = VK_COMMA as u8;
    map[VK_E as usize] = VK_PERIOD as u8;
    map[VK_R as usize] = VK_P as u8;
    map[VK_T as usize] = VK_Y as u8;
    map[VK_Y as usize] = VK_F as u8;
    map[VK_U as usize] = VK_G as u8;
    map[VK_I as usize] = VK_C as u8;
    map[VK_O as usize] = VK_R as u8;
    map[VK_P as usize] = VK_L as u8;
    map[VK_BRACKETLEFT as usize] = VK_SLASH as u8;
    map[VK_BRACKETRIGHT as usize] = VK_EQUALS as u8;

    // middle letter row
    map[VK_S as usize] = VK_O as u8;
    map[VK_D as usize] = VK_E as u8;
    map[VK_F as usize] = VK_U as u8;
    map[VK_G as usize] = VK_I as u8;
    map[VK_H as usize] = VK_D as u8;
    map[VK_J as usize] = VK_H as u8;
    map[VK_K as usize] = VK_T as u8;
    map[VK_L as usize] = VK_N as u8;
    map[VK_SEMICOLON as usize] = VK_S as u8;
    map[VK_APOSTROPHE as usize] = VK_MINUS as u8;

    // bottom letter row
    map[VK_Z as usize] = VK_SEMICOLON as u8;
    map[VK_X as usize] = VK_Q as u8;
    map[VK_C as usize] = VK_J as u8;
    map[VK_V as usize] = VK_K as u8;
    map[VK_B as usize] = VK_X as u8;
    map[VK_N as usize] = VK_B as u8;
    map[VK_COMMA as usize] = VK_W as u8;
    map[VK_PERIOD as usize] = VK_V as u8;
    map[VK_SLASH as usize] = VK_Z as u8;

    map
}

pub const REMAP_TABLE: [u8; 256] = build_remap_table();

#[must_use]
pub fn remap(vk: u32) -> Option<u32> {
    if vk > 0xFF {
        return None;
    }

    remap_u8(vk as u8).map(u32::from)
}

#[must_use]
pub fn remap_u8(vk: u8) -> Option<u8> {
    let mapped = REMAP_TABLE[vk as usize];
    (mapped != NO_MAP).then_some(mapped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remap_known_pairs_are_correct() {
        assert_eq!(remap(VK_Q), Some(VK_APOSTROPHE));
        assert_eq!(remap(VK_D), Some(VK_E));
        assert_eq!(remap(VK_Z), Some(VK_SEMICOLON));
        assert_eq!(remap(VK_MINUS), Some(VK_BRACKETLEFT));
    }

    #[test]
    fn remap_unmapped_and_out_of_range_are_none() {
        assert_eq!(remap(0x31), None);
        assert_eq!(remap(0x100), None);
    }

    #[test]
    fn remap_table_has_expected_cardinality() {
        let mapped = REMAP_TABLE.iter().filter(|vk| **vk != NO_MAP).count();
        assert_eq!(mapped, 33);
    }

    #[test]
    fn remap_table_outputs_are_injective() {
        let mut seen = [false; 256];

        for mapped in REMAP_TABLE.iter().copied().filter(|vk| *vk != NO_MAP) {
            let slot = &mut seen[mapped as usize];
            assert!(!*slot, "duplicate mapped output vk={mapped}");
            *slot = true;
        }
    }
}
