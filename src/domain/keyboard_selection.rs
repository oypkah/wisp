//! Text selected with the keyboard: when the bar opens for it, and which keys
//! select text.

use crate::constants::keyboard_selection_constants::{NAVIGATION_KEYS, SELECT_ALL_KEY};
use crate::domain::keyboard_shortcut::ShortcutModifiers;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyboardSelectionMode {
    Off,
    /// The user selects text and presses a shortcut.
    #[default]
    Shortcut,
    /// The bar opens by itself, which needs a keyboard hook. The shortcut works too,
    /// for applications that do not tell what is selected.
    Automatic,
}

impl KeyboardSelectionMode {
    pub const ALL: [Self; 3] = [Self::Off, Self::Shortcut, Self::Automatic];

    pub const fn storage_name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Shortcut => "shortcut",
            Self::Automatic => "automatic",
        }
    }

    pub fn from_storage_name(name: &str) -> Self {
        Self::ALL.into_iter().find(|mode| mode.storage_name() == name).unwrap_or_default()
    }
}

/// `Shift` with a key that moves the cursor, or `Ctrl+A`.
pub fn selects_text(virtual_key: u16, held: ShortcutModifiers) -> bool {
    if held.has_windows || held.has_alt {
        return false;
    }
    if held.has_shift {
        NAVIGATION_KEYS.contains(&virtual_key)
    } else {
        held.has_control && virtual_key == SELECT_ALL_KEY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT_ARROW: u16 = 0x25;
    const SHIFT: ShortcutModifiers = ShortcutModifiers {
        has_windows: false,
        has_control: false,
        has_alt: false,
        has_shift: true,
    };
    const CONTROL: ShortcutModifiers =
        ShortcutModifiers { has_control: true, has_shift: false, ..SHIFT };
    const NOTHING: ShortcutModifiers = ShortcutModifiers { has_shift: false, ..SHIFT };

    #[test]
    fn only_keys_that_select_text_count() {
        let whole_words = ShortcutModifiers { has_control: true, ..SHIFT };
        assert!(selects_text(LEFT_ARROW, SHIFT));
        assert!(selects_text(LEFT_ARROW, whole_words));
        assert!(selects_text(SELECT_ALL_KEY, CONTROL));

        assert!(!selects_text(LEFT_ARROW, NOTHING));
        assert!(!selects_text(LEFT_ARROW, CONTROL));
        assert!(!selects_text(SELECT_ALL_KEY, NOTHING));
        assert!(!selects_text(SELECT_ALL_KEY, SHIFT));
        assert!(!selects_text(SELECT_ALL_KEY, whole_words));
        // Moves the window to another monitor.
        assert!(!selects_text(LEFT_ARROW, ShortcutModifiers { has_windows: true, ..SHIFT }));
        assert!(!selects_text(LEFT_ARROW, ShortcutModifiers { has_alt: true, ..SHIFT }));
    }

    #[test]
    fn every_mode_survives_a_round_trip() {
        for mode in KeyboardSelectionMode::ALL {
            assert_eq!(KeyboardSelectionMode::from_storage_name(mode.storage_name()), mode);
        }
    }
}
