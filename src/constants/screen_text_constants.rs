//! Tuning values for reading text from the screen and for its shortcut.

use std::ops::RangeInclusive;

/// Outline of the framed region.
pub const FRAME_WIDTH_PX: i32 = 2;
/// Small text is recognized better when it is enlarged.
pub const ENLARGEMENT_FACTOR: i32 = 2;
/// A few words cut out tightly are often not recognized at all. Windows
/// therefore also sees what surrounds them, and those words are dropped later.
pub const SURROUNDINGS_WIDTH_PX: i32 = 60;
pub const RECOGNIZED_LINE_BREAK: &str = "\r\n";
/// Scripts written without spaces between words.
pub const SPACELESS_SCRIPT_RANGES: [RangeInclusive<char>; 5] = [
    // Punctuation, hiragana, and katakana.
    '\u{3000}'..='\u{30FF}',
    // Chinese characters, their first extension, and compatibility forms.
    '\u{3400}'..='\u{4DBF}',
    '\u{4E00}'..='\u{9FFF}',
    '\u{F900}'..='\u{FAFF}',
    // Full-width forms.
    '\u{FF00}'..='\u{FFEF}',
];

/// A single modifier would take over common shortcuts such as `Ctrl+C`.
pub const MINIMUM_SHORTCUT_MODIFIER_COUNT: usize = 2;
/// Windows uses the characters themselves as the codes of these keys.
pub const DIGIT_KEYS: RangeInclusive<u16> = 0x30..=0x39;
pub const LETTER_KEYS: RangeInclusive<u16> = 0x41..=0x5A;
/// `F1` to `F12`.
pub const FUNCTION_KEYS: RangeInclusive<u16> = 0x70..=0x7B;
/// Not used by any keyboard.
pub const UNASSIGNED_VIRTUAL_KEY: u16 = 0xFF;
