//! Resolves the theme and accent preferences against the Windows settings.

use std::ffi::c_void;

use windows::UI::ViewManagement::{UIColorType, UISettings};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::{PCWSTR, w};

use crate::constants::theme_palette::{
    DARK_TEXT_ON_ACCENT, DARK_THEME, LIGHT_TEXT_ON_ACCENT, LIGHT_THEME, RgbaColor, ThemeColors,
};
use crate::domain::color_contrast::{make_readable_on, more_readable_on};
use crate::settings::user_settings::{AccentPreference, ThemePreference};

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

pub fn resolve_theme_colors(theme: ThemePreference, accent: AccentPreference) -> ThemeColors {
    let is_dark = is_dark_theme_active(theme);
    let base = if is_dark { DARK_THEME } else { LIGHT_THEME };
    let chosen_accent = match accent {
        AccentPreference::System => windows_accent_color(is_dark).unwrap_or(base.accent),
        AccentPreference::Fixed(color) => color,
    };
    let accent = accent_shade_for_theme(chosen_accent, &base);
    ThemeColors {
        accent,
        text_on_accent: more_readable_on(accent, DARK_TEXT_ON_ACCENT, LIGHT_TEXT_ON_ACCENT),
        ..base
    }
}

/// The accent also colors small text, so it must stand out from the background.
pub fn accent_shade_for_theme(accent: RgbaColor, colors: &ThemeColors) -> RgbaColor {
    make_readable_on(accent, &[colors.window_background, colors.card_background])
}

/// The shades Windows itself uses for controls in each theme.
fn windows_accent_color(is_dark: bool) -> Option<RgbaColor> {
    let shade = if is_dark { UIColorType::AccentLight2 } else { UIColorType::AccentDark1 };
    let color = UISettings::new().ok()?.GetColorValue(shade).ok()?;
    Some(RgbaColor::new(color.R, color.G, color.B, 0xFF))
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
