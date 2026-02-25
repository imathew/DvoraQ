#[cfg(feature = "internal-logs")]
use windows::Win32::System::Diagnostics::Debug::OutputDebugStringW;
#[cfg(feature = "internal-logs")]
use windows::core::PCWSTR;

#[cfg(feature = "internal-logs")]
pub fn internal(message: &str) {
    let mut full = String::with_capacity(message.len() + 10);
    full.push_str("[DvoraQ] ");
    full.push_str(message);

    let mut wide: Vec<u16> = full.encode_utf16().collect();
    wide.push(0);
    unsafe {
        OutputDebugStringW(PCWSTR(wide.as_ptr()));
    }
}

#[cfg(not(feature = "internal-logs"))]
#[inline]
pub fn internal(_message: &str) {}
