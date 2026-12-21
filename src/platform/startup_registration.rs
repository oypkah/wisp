//! "Start with Windows" through the current user's `Run` registry key.
//! The registry is the only place this choice is stored.

use std::ffi::c_void;

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::{PCWSTR, w};

const RUN_KEY_PATH: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const RUN_VALUE_NAME: PCWSTR = w!("Wisp");
const MAXIMUM_COMMAND_UTF16_LENGTH: usize = 1024;

/// `false` as well when the entry points at another copy of Wisp.
pub fn starts_with_windows() -> bool {
    let mut buffer = [0u16; MAXIMUM_COMMAND_UTF16_LENGTH];
    let mut byte_length = size_of_val(&buffer) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY_PATH,
            RUN_VALUE_NAME,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast::<c_void>()),
            Some(&mut byte_length),
        )
    };
    if status != ERROR_SUCCESS {
        return false;
    }
    let length = buffer.iter().position(|&unit| unit == 0).unwrap_or(0);
    startup_command()
        .is_some_and(|command| String::from_utf16_lossy(&buffer[..length]) == command)
}

pub fn set_starts_with_windows(is_enabled: bool) {
    unsafe {
        if !is_enabled {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY_PATH, RUN_VALUE_NAME);
        } else if let Some(command) = startup_command() {
            let wide_command: Vec<u16> =
                command.encode_utf16().chain(std::iter::once(0)).collect();
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY_PATH,
                RUN_VALUE_NAME,
                REG_SZ.0,
                Some(wide_command.as_ptr().cast::<c_void>()),
                size_of_val(wide_command.as_slice()) as u32,
            );
        }
    }
}

fn startup_command() -> Option<String> {
    let executable = std::env::current_exe().ok()?;
    Some(format!("\"{}\"", executable.display()))
}
