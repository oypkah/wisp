//! Resolves the theme preference against the Windows light/dark setting.

use std::ffi::c_void;

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::{PCWSTR, w};

use crate::constants::theme_palette::{DARK_THEME, LIGHT_THEME, ThemeColors};
use crate::settings::user_settings::ThemePreference;

const PERSONALIZE_KEY_PATH: PCWSTR =
    w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
const APPS_USE_LIGHT_THEME_VALUE_NAME: PCWSTR = w!("AppsUseLightTheme");

pub fn is_dark_theme_active(preference: ThemePreference) -> bool {
    match preference {
        ThemePreference::Light => false,
        ThemePreference::Dark => true,
        ThemePreference::System => do_windows_apps_use_dark_theme(),
    }
}

pub fn resolve_theme_colors(preference: ThemePreference) -> &'static ThemeColors {
    if is_dark_theme_active(preference) {
        &DARK_THEME
    } else {
        &LIGHT_THEME
    }
}

/// Windows itself defaults to light when the value is missing.
fn do_windows_apps_use_dark_theme() -> bool {
    let mut uses_light_theme: u32 = 1;
    let mut byte_length = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PERSONALIZE_KEY_PATH,
            APPS_USE_LIGHT_THEME_VALUE_NAME,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut uses_light_theme).cast::<c_void>()),
            Some(&mut byte_length),
        )
    };
    status == ERROR_SUCCESS && uses_light_theme == 0
}
