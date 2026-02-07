use winapi::shared::minwindef::FILETIME;
use winapi::um::minwinbase::SYSTEMTIME;
use winapi::um::sysinfoapi::GetLocalTime;
use winapi::um::winuser::{
    MB_ICONEXCLAMATION,
    MessageBeep,
};

/// Can't implement [`PartialEq`] without making a local wrapper type
/// and using that exclusively D:
pub const fn filetime_eq(a: FILETIME, b: FILETIME) -> bool {
    a.dwLowDateTime == b.dwLowDateTime && a.dwHighDateTime == b.dwHighDateTime
}

/// Play a system beep sound.
pub fn beep() {
    unsafe {
        MessageBeep(MB_ICONEXCLAMATION);
    }
}

/// Get the current local time as `HH:MM:SS.mmm`.
pub fn timestamp() -> String {
    unsafe {
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&raw mut st);
        format!(
            "{:02}:{:02}:{:02}.{:03}",
            st.wHour, st.wMinute, st.wSecond, st.wMilliseconds
        )
    }
}
