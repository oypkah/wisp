//! Whether a key that is pressed while text is selected in a text field means that
//! the text has to be copied.

use crate::constants::keyboard_selection_constants::{
    BACKSPACE_KEY, CLIPBOARD_LETTER_KEYS, DELETE_KEY, ESCAPE_KEY, INSERT_KEY, TAB_KEY,
};
use crate::domain::keyboard_shortcut::ShortcutModifiers;

/// `false` when the key replaces or deletes the text, or uses the clipboard itself.
/// Every other key can lead to another place, where the user wants to paste the text.
pub fn requires_copy(virtual_key: u16, held: ShortcutModifiers, types_character: bool) -> bool {
    if held.has_windows || held.has_alt {
        return true;
    }
    match virtual_key {
        DELETE_KEY | BACKSPACE_KEY => false,
        INSERT_KEY => !held.has_control && !held.has_shift,
        TAB_KEY | ESCAPE_KEY => true,
        _ if held.has_control => !CLIPBOARD_LETTER_KEYS.contains(&virtual_key),
        _ => !types_character,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: ShortcutModifiers = ShortcutModifiers {
        has_windows: false,
        has_control: false,
        has_alt: false,
        has_shift: false,
    };
    const SHIFT: ShortcutModifiers = ShortcutModifiers { has_shift: true, ..NOTHING };
    const CONTROL: ShortcutModifiers = ShortcutModifiers { has_control: true, ..NOTHING };
    const ALT: ShortcutModifiers = ShortcutModifiers { has_alt: true, ..NOTHING };
    const WINDOWS: ShortcutModifiers = ShortcutModifiers { has_windows: true, ..NOTHING };

    const LETTER_A: u16 = 0x41;
    const LETTER_T: u16 = 0x54;
    const LETTER_V: u16 = 0x56;
    const RIGHT_ARROW: u16 = 0x27;

    #[test]
    fn replacing_the_text_keeps_the_clipboard() {
        assert!(!requires_copy(LETTER_A, NOTHING, true));
        assert!(!requires_copy(LETTER_A, SHIFT, true));
        assert!(!requires_copy(DELETE_KEY, NOTHING, false));
        assert!(!requires_copy(BACKSPACE_KEY, CONTROL, true));
        assert!(!requires_copy(LETTER_V, CONTROL, true));
        assert!(!requires_copy(INSERT_KEY, SHIFT, false));
    }

    #[test]
    fn leaving_the_text_copies_it() {
        assert!(requires_copy(RIGHT_ARROW, NOTHING, false));
        assert!(requires_copy(TAB_KEY, NOTHING, true));
        assert!(requires_copy(TAB_KEY, ALT, true));
        assert!(requires_copy(ESCAPE_KEY, NOTHING, true));
        // A new tab of the browser, and the clipboard history of Windows.
        assert!(requires_copy(LETTER_T, CONTROL, true));
        assert!(requires_copy(LETTER_V, WINDOWS, true));
    }
}
