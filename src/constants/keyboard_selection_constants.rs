//! Keys that select text, and tuning values for reading such a selection.

use std::ops::RangeInclusive;

/// `Page Up`, `Page Down`, `End`, `Home`, and the arrow keys.
pub const NAVIGATION_KEYS: RangeInclusive<u16> = 0x21..=0x28;
/// `A`, together with `Ctrl`.
pub const SELECT_ALL_KEY: u16 = 0x41;

/// A simulated copy has to wait until the keys of the shortcut are released.
pub const SHORTCUT_RELEASE_POLL_INTERVAL_MS: u64 = 15;
pub const SHORTCUT_RELEASE_MAX_ATTEMPTS: usize = 100;
