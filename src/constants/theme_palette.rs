//! Color palette, typography settings, and Segoe Fluent Icon codepoints.

use std::ops::RangeInclusive;

use windows::core::{PCWSTR, w};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RgbaColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

impl RgbaColor {
    pub const fn new(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self { red, green, blue, alpha }
    }

    /// `#RRGGBB`, without the alpha channel.
    pub fn to_hex_code(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.red, self.green, self.blue)
    }

    pub fn from_hex_code(code: &str) -> Option<Self> {
        let digits = code.strip_prefix('#')?;
        if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let channel = |start: usize| u8::from_str_radix(&digits[start..start + 2], 16).ok();
        Some(Self::new(channel(0)?, channel(2)?, channel(4)?, 0xFF))
    }

    pub fn normalized_channels(self) -> (f32, f32, f32, f32) {
        (
            f32::from(self.red) / 255.0,
            f32::from(self.green) / 255.0,
            f32::from(self.blue) / 255.0,
            f32::from(self.alpha) / 255.0,
        )
    }
}

/// Colors for one appearance; the pill, tooltip, and settings window share it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeColors {
    pub glass_tint: RgbaColor,
    pub border: RgbaColor,
    pub hover_background: RgbaColor,
    pub separator: RgbaColor,
    pub primary_text: RgbaColor,
    pub secondary_text: RgbaColor,
    /// Replaced by the chosen accent. The value below is used only when Windows
    /// does not report its own.
    pub accent: RgbaColor,
    pub swatch_border: RgbaColor,
    pub window_background: RgbaColor,
    pub card_background: RgbaColor,
    pub toggle_off: RgbaColor,
    pub text_on_accent: RgbaColor,
}

pub const DARK_THEME: ThemeColors = ThemeColors {
    glass_tint: RgbaColor::new(0x1B, 0x1C, 0x20, 0xD8),
    border: RgbaColor::new(0xFF, 0xFF, 0xFF, 0x2E),
    hover_background: RgbaColor::new(0xFF, 0xFF, 0xFF, 0x1E),
    separator: RgbaColor::new(0xFF, 0xFF, 0xFF, 0x24),
    primary_text: RgbaColor::new(0xF5, 0xF6, 0xF8, 0xFF),
    secondary_text: RgbaColor::new(0xA9, 0xAB, 0xB3, 0xFF),
    accent: RgbaColor::new(0x5C, 0xE1, 0xE6, 0xFF),
    swatch_border: RgbaColor::new(0xFF, 0xFF, 0xFF, 0x55),
    window_background: RgbaColor::new(0x1F, 0x20, 0x24, 0xFF),
    card_background: RgbaColor::new(0x2A, 0x2B, 0x30, 0xFF),
    toggle_off: RgbaColor::new(0x6B, 0x6D, 0x76, 0xFF),
    text_on_accent: DARK_TEXT_ON_ACCENT,
};

pub const LIGHT_THEME: ThemeColors = ThemeColors {
    glass_tint: RgbaColor::new(0xFB, 0xFB, 0xFC, 0xE4),
    border: RgbaColor::new(0x00, 0x00, 0x00, 0x2E),
    hover_background: RgbaColor::new(0x00, 0x00, 0x00, 0x14),
    separator: RgbaColor::new(0x00, 0x00, 0x00, 0x24),
    primary_text: RgbaColor::new(0x1F, 0x20, 0x24, 0xFF),
    secondary_text: RgbaColor::new(0x5F, 0x61, 0x69, 0xFF),
    accent: RgbaColor::new(0x0B, 0x6E, 0x74, 0xFF),
    swatch_border: RgbaColor::new(0x00, 0x00, 0x00, 0x44),
    window_background: RgbaColor::new(0xF3, 0xF3, 0xF5, 0xFF),
    card_background: RgbaColor::new(0xFF, 0xFF, 0xFF, 0xFF),
    toggle_off: RgbaColor::new(0x8A, 0x8C, 0x94, 0xFF),
    text_on_accent: LIGHT_TEXT_ON_ACCENT,
};

/// Text on top of the accent color, whichever is easier to read.
pub const DARK_TEXT_ON_ACCENT: RgbaColor = RgbaColor::new(0x14, 0x15, 0x18, 0xFF);
pub const LIGHT_TEXT_ON_ACCENT: RgbaColor = RgbaColor::new(0xFF, 0xFF, 0xFF, 0xFF);

pub const ACCENT_YELLOW: RgbaColor = RgbaColor::new(0xFF, 0xD1, 0x66, 0xFF);
pub const ACCENT_TEAL: RgbaColor = RgbaColor::new(0x5C, 0xE1, 0xE6, 0xFF);
pub const ACCENT_BLUE: RgbaColor = RgbaColor::new(0x3B, 0x82, 0xF6, 0xFF);
pub const ACCENT_PURPLE: RgbaColor = RgbaColor::new(0x9B, 0x6D, 0xF2, 0xFF);
pub const ACCENT_PINK: RgbaColor = RgbaColor::new(0xEC, 0x4F, 0x9A, 0xFF);
pub const ACCENT_ORANGE: RgbaColor = RgbaColor::new(0xF5, 0x8A, 0x1F, 0xFF);
pub const ACCENT_GREEN: RgbaColor = RgbaColor::new(0x2F, 0xB3, 0x6A, 0xFF);

/// The dark part of the application icon.
pub const LOGO_BACKGROUND: RgbaColor = RgbaColor::new(0x3B, 0x3E, 0x48, 0xFF);
pub const LOGO_CURSOR: RgbaColor = LIGHT_TEXT_ON_ACCENT;

/// Offered in the settings, starting with the color of the application icon.
pub const ACCENT_PRESETS: [RgbaColor; 7] = [
    ACCENT_YELLOW,
    ACCENT_TEAL,
    ACCENT_BLUE,
    ACCENT_PURPLE,
    ACCENT_PINK,
    ACCENT_ORANGE,
    ACCENT_GREEN,
];

pub const PILL_BORDER_STROKE_WIDTH_DIP: f32 = 1.0;

/// Typography families and sizes.
pub const UI_TEXT_FONT_FAMILY: PCWSTR = w!("Segoe UI Variable Text");
pub const ICON_FONT_FAMILY: PCWSTR = w!("Segoe Fluent Icons");
/// The private use area of Unicode, where icon fonts keep their icons.
pub const ICON_FONT_CHARACTERS: RangeInclusive<char> = '\u{E000}'..='\u{F8FF}';

pub const ACTION_LABEL_FONT_SIZE_DIP: f32 = 12.5;
pub const ACTION_ICON_FONT_SIZE_DIP: f32 = 15.0;
pub const TOOLTIP_FONT_SIZE_DIP: f32 = 12.0;
pub const FONT_WEIGHT_REGULAR: u32 = 400;
pub const FONT_WEIGHT_SEMIBOLD: u32 = 600;

/// Segoe Fluent Icons (shipped natively with Windows 11).
pub const GLYPH_COPY: char = '\u{E8C8}';
pub const GLYPH_WEB_SEARCH: char = '\u{E721}';
pub const GLYPH_ASK_ASSISTANT: char = '\u{E794}';
pub const GLYPH_TRANSLATE: char = '\u{E8C1}';
pub const GLYPH_OPEN_EXTERNAL: char = '\u{E8A7}';
pub const GLYPH_CALCULATOR: char = '\u{E8EF}';
pub const GLYPH_TEXT_CASE: char = '\u{E8D2}';
pub const GLYPH_CUT: char = '\u{E8C6}';
pub const GLYPH_PASTE: char = '\u{E77F}';
pub const GLYPH_CLEAN_WHITESPACE: char = '\u{E75C}';
pub const GLYPH_COLOR: char = '\u{E790}';
pub const GLYPH_REMOVE: char = '\u{E711}';
pub const GLYPH_ADD: char = '\u{E710}';
pub const GLYPH_CHECK_MARK: char = '\u{E73E}';
pub const GLYPH_CHEVRON_DOWN: char = '\u{E70D}';
pub const GLYPH_APPLICATION: char = '\u{ECAA}';
pub const GLYPH_SETTINGS: char = '\u{E713}';
pub const GLYPH_BUTTON_LIST: char = '\u{E8FD}';
pub const GLYPH_INFORMATION: char = '\u{E946}';
pub const GLYPH_EDIT: char = '\u{E70F}';
pub const GLYPH_VIDEO: char = '\u{E714}';
pub const GLYPH_MUSIC: char = '\u{E8D6}';
pub const GLYPH_MAP_PIN: char = '\u{E707}';
pub const GLYPH_MAIL: char = '\u{E715}';
pub const GLYPH_RULER: char = '\u{ECC6}';
pub const GLYPH_CALENDAR: char = '\u{E787}';
pub const GLYPH_CLOCK: char = '\u{E823}';
pub const GLYPH_MONEY: char = '\u{E8C7}';
pub const GLYPH_BANK: char = '\u{E825}';
pub const GLYPH_WARNING: char = '\u{E7BA}';
pub const GLYPH_RESULTS: char = '\u{E945}';
pub const GLYPH_DICTIONARY: char = '\u{E82D}';
pub const GLYPH_SOURCE_CODE: char = '\u{E943}';
pub const GLYPH_PACKAGE: char = '\u{E7B8}';
pub const GLYPH_NEWS: char = '\u{E734}';
pub const GLYPH_FEEDBACK: char = '\u{ED15}';
pub const GLYPH_LOCK: char = '\u{E72E}';
pub const GLYPH_DOCUMENT: char = '\u{E8A5}';
pub const GLYPH_FOLDER: char = '\u{E8B7}';

/// The small landscape in the welcome window, which looks the same in every theme.
pub const PICTURE_SKY: RgbaColor = RgbaColor::new(0xBF, 0xE1, 0xF6, 0xFF);
pub const PICTURE_SUN: RgbaColor = RgbaColor::new(0xFF, 0xD1, 0x66, 0xFF);
pub const PICTURE_MEADOW: RgbaColor = RgbaColor::new(0x7C, 0xBF, 0x8E, 0xFF);
pub const PICTURE_TEXT: RgbaColor = RgbaColor::new(0x1F, 0x2A, 0x37, 0xFF);
