//! Color palette, typography settings, and Segoe Fluent Icon codepoints.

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
    text_on_accent: RgbaColor::new(0x10, 0x2A, 0x2C, 0xFF),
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
    text_on_accent: RgbaColor::new(0xFF, 0xFF, 0xFF, 0xFF),
};
pub const PILL_BORDER_STROKE_WIDTH_DIP: f32 = 1.0;

/// Typography families and sizes.
pub const UI_TEXT_FONT_FAMILY: PCWSTR = w!("Segoe UI Variable Text");
pub const ICON_FONT_FAMILY: PCWSTR = w!("Segoe Fluent Icons");

pub const ACTION_LABEL_FONT_SIZE_DIP: f32 = 12.5;
pub const ACTION_ICON_FONT_SIZE_DIP: f32 = 15.0;
pub const TOOLTIP_FONT_SIZE_DIP: f32 = 12.0;
pub const FONT_WEIGHT_REGULAR: u32 = 400;
pub const FONT_WEIGHT_SEMIBOLD: u32 = 600;

/// Segoe Fluent Icons (shipped natively with Windows 11).
pub const GLYPH_COPY: char = '\u{E8C8}';
pub const GLYPH_WEB_SEARCH: char = '\u{E721}';
pub const GLYPH_OPEN_EXTERNAL: char = '\u{E8A7}';
pub const GLYPH_CALCULATOR: char = '\u{E8EF}';
pub const GLYPH_TEXT_CASE: char = '\u{E8D2}';
pub const GLYPH_CUT: char = '\u{E8C6}';
pub const GLYPH_PASTE: char = '\u{E77F}';
pub const GLYPH_CLEAN_WHITESPACE: char = '\u{E75C}';
pub const GLYPH_COLOR: char = '\u{E790}';
pub const GLYPH_REMOVE: char = '\u{E711}';
pub const GLYPH_ADD: char = '\u{E710}';
pub const GLYPH_CHEVRON_DOWN: char = '\u{E70D}';
pub const GLYPH_APPLICATION: char = '\u{ECAA}';
pub const GLYPH_SETTINGS: char = '\u{E713}';
