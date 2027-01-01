//! Which keys are held down right now, and when something was last pressed.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VIRTUAL_KEY, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU,
    VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};

use crate::domain::keyboard_shortcut::ShortcutModifiers;

const WINDOWS_KEYS: [VIRTUAL_KEY; 2] = [VK_LWIN, VK_RWIN];
const CONTROL_KEYS: [VIRTUAL_KEY; 2] = [VK_LCONTROL, VK_RCONTROL];
const ALT_KEYS: [VIRTUAL_KEY; 2] = [VK_LMENU, VK_RMENU];
const SHIFT_KEYS: [VIRTUAL_KEY; 2] = [VK_LSHIFT, VK_RSHIFT];
/// Do not tell the left key from the right one.
const GENERAL_KEYS: [VIRTUAL_KEY; 3] = [VK_CONTROL, VK_MENU, VK_SHIFT];

pub fn is_modifier_key(virtual_key_code: u32) -> bool {
    [WINDOWS_KEYS, CONTROL_KEYS, ALT_KEYS, SHIFT_KEYS]
        .iter()
        .flatten()
        .chain(&GENERAL_KEYS)
        .any(|modifier| u32::from(modifier.0) == virtual_key_code)
}

/// Inside a keyboard hook, this is still the state before the event.
pub fn is_key_held(virtual_key_code: u32) -> bool {
    unsafe { GetAsyncKeyState(virtual_key_code as i32) < 0 }
}

/// Of a key or the mouse. Inside a hook, this is still the input before the event.
pub fn latest_input_time_ms() -> u32 {
    let mut latest_input = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        ..Default::default()
    };
    let _ = unsafe { GetLastInputInfo(&mut latest_input) };
    latest_input.dwTime
}

pub fn held_modifiers() -> ShortcutModifiers {
    held_modifiers_except(None)
}

/// Leaves out a key that is just being released.
pub fn held_modifiers_except(released_key: Option<u32>) -> ShortcutModifiers {
    let is_any_held = |keys: [VIRTUAL_KEY; 2]| {
        keys.into_iter()
            .map(|key| u32::from(key.0))
            .any(|key| Some(key) != released_key && is_key_held(key))
    };
    ShortcutModifiers {
        has_windows: is_any_held(WINDOWS_KEYS),
        has_control: is_any_held(CONTROL_KEYS),
        has_alt: is_any_held(ALT_KEYS),
        has_shift: is_any_held(SHIFT_KEYS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_not_modifiers() {
        assert!(is_modifier_key(u32::from(VK_LSHIFT.0)));
        assert!(is_modifier_key(u32::from(VK_RMENU.0)));
        assert!(is_modifier_key(u32::from(VK_CONTROL.0)));
        assert!(!is_modifier_key(0x1B)); // Esc
        assert!(!is_modifier_key(0x41)); // A
    }
}
