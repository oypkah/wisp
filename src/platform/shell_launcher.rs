//! Opens web pages, applications, and File Explorer through the Windows shell.

use windows::Win32::UI::Shell::{
    ASSOCF_IS_PROTOCOL, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR};

use crate::constants::action_constants::{FILE_EXPLORER_EXECUTABLE, SCHEME_END, SHELL_VERB_OPEN};

pub fn open_url(url: &str) {
    let wide_url = HSTRING::from(url);
    launch(PCWSTR(wide_url.as_ptr()), PCWSTR::null());
}

/// Asks Windows for the name of the application, because the scheme alone can
/// stay registered after its application has been removed.
pub fn is_application_installed_for(url: &str) -> bool {
    let Some((scheme, _)) = url.split_once(SCHEME_END) else {
        return false;
    };
    let mut name_length = 0;
    let result = unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            ASSOCSTR_FRIENDLYAPPNAME,
            &HSTRING::from(scheme),
            PCWSTR::null(),
            None,
            &mut name_length,
        )
    };
    result.is_ok() && name_length > 0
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_knows_which_schemes_have_an_application() {
        assert!(is_application_installed_for("https://example.com"));
        assert!(!is_application_installed_for("wisp-unknown-scheme:text"));
        assert!(!is_application_installed_for("no scheme"));
    }
}
