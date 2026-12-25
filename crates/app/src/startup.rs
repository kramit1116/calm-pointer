//! "Start with Windows": one value under the person's own Run key. No administrator, and gone when unticked.

use crate::win::wide;
use std::ptr::null_mut;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "CalmPointer";

/// What is written there now, if anything.
fn value() -> Option<String> {
    let mut data = [0u16; 1024];
    let mut bytes = size_of_val(&data) as u32;
    // SAFETY: both strings end in zero and the size given is that of the buffer.
    let asked = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN).as_ptr(),
            wide(NAME).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    (asked == 0).then(|| String::from_utf16_lossy(&data).trim_end_matches('\0').to_string())
}

/// What starts this very file.
fn command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(format!("\"{}\" --hidden", exe.display()))
}

pub fn is_on() -> bool {
    value().is_some()
}

/// If the file has been moved since the box was ticked, Windows would start nothing: write where it is now.
pub fn refresh() {
    if value().is_some_and(|written| command().is_some_and(|now| now != written)) {
        set(true);
    }
}

pub fn set(on: bool) {
    let (key, name) = (wide(RUN), wide(NAME));
    // SAFETY: the strings end in zero and the size given is that of the data.
    unsafe {
        if on {
            let Some(command) = command() else { return };
            let data = wide(&command);
            let bytes = (data.len() * 2) as u32;
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, data.as_ptr().cast(), bytes);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
        }
    }
}
