//! Opens web pages and File Explorer through the Windows shell.

use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR};

use crate::constants::action_constants::{FILE_EXPLORER_EXECUTABLE, SHELL_VERB_OPEN};

pub fn open_url(url: &str) {
    let wide_url = HSTRING::from(url);
    launch(PCWSTR(wide_url.as_ptr()), PCWSTR::null());
}

pub fn open_file_explorer(arguments: &str) {
    let wide_arguments = HSTRING::from(arguments);
    launch(FILE_EXPLORER_EXECUTABLE, PCWSTR(wide_arguments.as_ptr()));
}

fn launch(target: PCWSTR, arguments: PCWSTR) {
    unsafe {
        let _ = ShellExecuteW(None, SHELL_VERB_OPEN, target, arguments, None, SW_SHOWNORMAL);
    }
}