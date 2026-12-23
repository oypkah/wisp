//! Keyboard shortcuts that work in every application.

use std::fmt::{self, Display, Formatter};

use crate::constants::screen_text_constants::{
    DIGIT_KEYS, FUNCTION_KEYS, LETTER_KEYS, MINIMUM_SHORTCUT_MODIFIER_COUNT,
};

const MODIFIER_WINDOWS: &str = "Win";
const MODIFIER_CONTROL: &str = "Ctrl";
const MODIFIER_ALT: &str = "Alt";
const MODIFIER_SHIFT: &str = "Shift";
const PART_SEPARATOR: char = '+';
const FUNCTION_KEY_PREFIX: char = 'F';

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShortcutModifiers {
    pub has_windows: bool,
    pub has_control: bool,
    pub has_alt: bool,
    pub has_shift: bool,
}

impl ShortcutModifiers {
    fn names(self) -> impl Iterator<Item = &'static str> {
        [
            (self.has_windows, MODIFIER_WINDOWS),
            (self.has_control, MODIFIER_CONTROL),
            (self.has_alt, MODIFIER_ALT),
            (self.has_shift, MODIFIER_SHIFT),
        ]
        .into_iter()
        .filter_map(|(is_held, name)| is_held.then_some(name))
    }

    /// `AltGr` arrives as `Ctrl+Alt`. Such a shortcut would block characters
    /// that many keyboard layouts type with it.
    const fn is_alt_graph(self) -> bool {
        self.has_control && self.has_alt && !self.has_windows
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyboardShortcut {
    modifiers: ShortcutModifiers,
    virtual_key: u16,
}

impl KeyboardShortcut {
    /// `None` for combinations that would get in the way of typing.
    pub fn try_new(modifiers: ShortcutModifiers, virtual_key: u16) -> Option<Self> {
        let is_usable = Self::is_supported_key(virtual_key)
            && modifiers.names().count() >= MINIMUM_SHORTCUT_MODIFIER_COUNT
            && !modifiers.is_alt_graph();
        is_usable.then_some(Self {
            modifiers,
            virtual_key,
        })
    }

    pub fn is_supported_key(virtual_key: u16) -> bool {
        [DIGIT_KEYS, LETTER_KEYS, FUNCTION_KEYS]
            .iter()
            .any(|keys| keys.contains(&virtual_key))
    }

    /// Reads the form written by `Display`.
    pub fn parse(text: &str) -> Option<Self> {
        let mut modifiers = ShortcutModifiers::default();
        let mut virtual_key = None;
        for part in text.split(PART_SEPARATOR).map(str::trim) {
            match part {
                MODIFIER_WINDOWS => modifiers.has_windows = true,
                MODIFIER_CONTROL => modifiers.has_control = true,
                MODIFIER_ALT => modifiers.has_alt = true,
                MODIFIER_SHIFT => modifiers.has_shift = true,
                key => virtual_key = Some(parse_key(key)?),
            }
        }
        Self::try_new(modifiers, virtual_key?)
    }

    pub const fn modifiers(self) -> ShortcutModifiers {
        self.modifiers
    }

    pub const fn virtual_key(self) -> u16 {
        self.virtual_key
    }
}

/// What a shortcut does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutPurpose {
    ReadScreenText,
    /// Opens the bar for text that is already selected.
    OpenForSelection,
}

/// The keys the user has chosen for each purpose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortcutAssignments {
    read_screen_text: KeyboardShortcut,
    open_for_selection: KeyboardShortcut,
}

impl ShortcutAssignments {
    pub const fn get(self, purpose: ShortcutPurpose) -> KeyboardShortcut {
        match purpose {
            ShortcutPurpose::ReadScreenText => self.read_screen_text,
            ShortcutPurpose::OpenForSelection => self.open_for_selection,
        }
    }

    pub const fn set(&mut self, purpose: ShortcutPurpose, shortcut: KeyboardShortcut) {
        match purpose {
            ShortcutPurpose::ReadScreenText => self.read_screen_text = shortcut,
            ShortcutPurpose::OpenForSelection => self.open_for_selection = shortcut,
        }
    }
}

impl Default for ShortcutAssignments {
    /// `Win + Shift + W` and `Win + Shift + Q`
    fn default() -> Self {
        let with_windows_and_shift = |letter: u8| KeyboardShortcut {
            modifiers: ShortcutModifiers {
                has_windows: true,
                has_shift: true,
                ..ShortcutModifiers::default()
            },
            virtual_key: u16::from(letter),
        };
        Self {
            read_screen_text: with_windows_and_shift(b'W'),
            open_for_selection: with_windows_and_shift(b'Q'),
        }
    }
}

impl Display for KeyboardShortcut {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        for name in self.modifiers.names() {
            write!(formatter, "{name} {PART_SEPARATOR} ")?;
        }
        if FUNCTION_KEYS.contains(&self.virtual_key) {
            let number = self.virtual_key - FUNCTION_KEYS.start() + 1;
            write!(formatter, "{FUNCTION_KEY_PREFIX}{number}")
        } else {
            write!(formatter, "{}", char::from(self.virtual_key as u8))
        }
    }
}

fn parse_key(name: &str) -> Option<u16> {
    if let [character] = name.as_bytes() {
        // Lowercase letters are the codes of other keys.
        return (!character.is_ascii_lowercase()).then_some(u16::from(*character));
    }
    let number: u16 = name.strip_prefix(FUNCTION_KEY_PREFIX)?.parse().ok()?;
    FUNCTION_KEYS.clone().nth(usize::from(number.checked_sub(1)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_survive_a_round_trip_as_text() {
        for text in ["Win + Shift + W", "Ctrl + Shift + 7", "Win + Ctrl + Alt + F12"] {
            let shortcut = KeyboardShortcut::parse(text).expect("a usable shortcut");
            assert_eq!(shortcut.to_string(), text);
        }
        let default_shortcuts = ShortcutAssignments::default();
        let default_text = |purpose| default_shortcuts.get(purpose).to_string();
        assert_eq!(default_text(ShortcutPurpose::ReadScreenText), "Win + Shift + W");
        assert_eq!(default_text(ShortcutPurpose::OpenForSelection), "Win + Shift + Q");
    }

    #[test]
    fn shortcuts_that_disturb_typing_are_rejected() {
        for text in ["W", "Ctrl + C", "Shift + A", "Ctrl + Alt + T", "Ctrl + Alt + Shift + T"] {
            assert_eq!(KeyboardShortcut::parse(text), None, "{text}");
        }
    }

    #[test]
    fn unreadable_shortcuts_are_rejected() {
        for text in ["", "Win + Shift", "Win + Shift + ", "Win + Shift + F0", "Win + Shift + F13", "Win + Shift + w"] {
            assert_eq!(KeyboardShortcut::parse(text), None, "{text}");
        }
    }
}
