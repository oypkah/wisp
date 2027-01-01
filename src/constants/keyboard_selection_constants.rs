//! Keys that select or replace text, and tuning values for reading such a selection.

use std::ops::RangeInclusive;

/// `Page Up`, `Page Down`, `End`, `Home`, and the arrow keys.
pub const NAVIGATION_KEYS: RangeInclusive<u16> = 0x21..=0x28;
/// `A`, together with `Ctrl`.
pub const SELECT_ALL_KEY: u16 = 0x41;
/// `C`, `V`, and `X`, together with `Ctrl`.
pub const CLIPBOARD_LETTER_KEYS: [u16; 3] = [0x43, 0x56, 0x58];
pub const BACKSPACE_KEY: u16 = 0x08;
pub const TAB_KEY: u16 = 0x09;
pub const ESCAPE_KEY: u16 = 0x1B;
pub const INSERT_KEY: u16 = 0x2D;
pub const DELETE_KEY: u16 = 0x2E;

/// A simulated copy has to wait until the keys of the shortcut are released.
pub const SHORTCUT_RELEASE_POLL_INTERVAL_MS: u64 = 15;
pub const SHORTCUT_RELEASE_MAX_ATTEMPTS: usize = 100;
