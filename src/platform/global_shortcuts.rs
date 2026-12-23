//! The shortcuts of Wisp, which work in every application.
//!
//! Windows gives a shortcut to a single application. When another one already
//! holds it, a keyboard hook takes the keys before they get there. The hook only
//! exists in that case and while the settings record a new shortcut. It compares
//! each key with the shortcuts and never keeps what is typed.

use std::cell::RefCell;
use std::sync::RwLock;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    SendInput, UnregisterHotKey, VIRTUAL_KEY, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, KBDLLHOOKSTRUCT, PostMessageW, WH_KEYBOARD_LL, WM_HOTKEY, WM_KEYDOWN,
    WM_SYSKEYDOWN,
};

use crate::constants::screen_text_constants::UNASSIGNED_VIRTUAL_KEY;
use crate::constants::window_identifiers::{
    SCREEN_TEXT_SHORTCUT_IDENTIFIER, SELECTION_SHORTCUT_IDENTIFIER,
};
use crate::domain::keyboard_shortcut::{KeyboardShortcut, ShortcutModifiers, ShortcutPurpose};
use crate::platform::keyboard_state::{held_modifiers, is_modifier_key};
use crate::platform::low_level_hook::LowLevelHook;

const NO_PRESS: u32 = 0;
/// The window that records a shortcut knows what it is for.
const RECORDED_SHORTCUT_IDENTIFIER: i32 = 0;

static INTERCEPTED_KEYS: RwLock<Option<InterceptedKeys>> = RwLock::new(None);
/// The keys as in the `lparam` of `WM_HOTKEY`. Held keys repeat, but count once.
static HELD_PRESS: AtomicU32 = AtomicU32::new(NO_PRESS);

/// A shortcut and what it does.
pub type AssignedShortcut = (ShortcutPurpose, KeyboardShortcut);

enum InterceptedKeys {
    Shortcuts { notified_window_handle: isize, shortcuts: Vec<AssignedShortcut> },
    /// Every key that can be part of a shortcut, to record a new one.
    Recording { notified_window_handle: isize },
}

/// Belongs to the thread of `window`, which receives `WM_HOTKEY` with the
/// identifier of the shortcut.
pub struct GlobalShortcuts {
    window: HWND,
    keyboard_hook: RefCell<Option<LowLevelHook>>,
}

impl GlobalShortcuts {
    pub const fn new(window: HWND) -> Self {
        Self {
            window,
            keyboard_hook: RefCell::new(None),
        }
    }

    /// Replaces the previous shortcuts and ends recording.
    pub fn register(&self, mut shortcuts: Vec<AssignedShortcut>) {
        self.release();
        shortcuts.retain(|&(purpose, shortcut)| !self.try_register(purpose, shortcut));
        if !shortcuts.is_empty() {
            self.intercept(InterceptedKeys::Shortcuts {
                notified_window_handle: self.window.0 as isize,
                shortcuts,
            });
        }
    }

    fn try_register(&self, purpose: ShortcutPurpose, shortcut: KeyboardShortcut) -> bool {
        unsafe {
            RegisterHotKey(
                Some(self.window),
                to_identifier(purpose),
                to_native_modifiers(shortcut.modifiers()) | MOD_NOREPEAT,
                u32::from(shortcut.virtual_key()),
            )
        }
        .is_ok()
    }

    /// Sends the pressed keys to `recording_window` as `WM_HOTKEY`, including
    /// shortcuts that would otherwise go to another application. `Esc` cancels.
    pub fn record(&self, recording_window: HWND) {
        self.release();
        self.intercept(InterceptedKeys::Recording {
            notified_window_handle: recording_window.0 as isize,
        });
    }

    fn intercept(&self, keys: InterceptedKeys) {
        set_intercepted_keys(Some(keys));
        *self.keyboard_hook.borrow_mut() =
            LowLevelHook::install(WH_KEYBOARD_LL, Some(intercept_key)).ok();
    }

    fn release(&self) {
        drop(self.keyboard_hook.take());
        set_intercepted_keys(None);
        HELD_PRESS.store(NO_PRESS, Ordering::Release);
        for identifier in [SCREEN_TEXT_SHORTCUT_IDENTIFIER, SELECTION_SHORTCUT_IDENTIFIER] {
            unsafe {
                // Fails harmlessly when nothing is registered.
                let _ = UnregisterHotKey(Some(self.window), identifier);
            }
        }
    }
}

impl Drop for GlobalShortcuts {
    fn drop(&mut self) {
        self.release();
    }
}

const fn to_identifier(purpose: ShortcutPurpose) -> i32 {
    match purpose {
        ShortcutPurpose::ReadScreenText => SCREEN_TEXT_SHORTCUT_IDENTIFIER,
        ShortcutPurpose::OpenForSelection => SELECTION_SHORTCUT_IDENTIFIER,
    }
}

/// Reads the shortcut from the `wparam` of `WM_HOTKEY`.
pub fn pressed_shortcut(wparam: WPARAM) -> Option<ShortcutPurpose> {
    [ShortcutPurpose::ReadScreenText, ShortcutPurpose::OpenForSelection]
        .into_iter()
        .find(|&purpose| to_identifier(purpose) as usize == wparam.0)
}

/// Whether the hook has taken this key from the other applications. Windows then
/// does not count it as held down.
pub fn is_taken_key(virtual_key_code: u32) -> bool {
    let held_press = HELD_PRESS.load(Ordering::Acquire);
    held_press != NO_PRESS && held_press >> 16 == virtual_key_code
}

/// Reads the keys from the `lparam` of `WM_HOTKEY`.
pub fn pressed_keys(lparam: LPARAM) -> (ShortcutModifiers, u16) {
    let native_modifiers = HOT_KEY_MODIFIERS(lparam.0 as u32 & 0xFFFF);
    let modifiers = ShortcutModifiers {
        has_windows: native_modifiers.contains(MOD_WIN),
        has_control: native_modifiers.contains(MOD_CONTROL),
        has_alt: native_modifiers.contains(MOD_ALT),
        has_shift: native_modifiers.contains(MOD_SHIFT),
    };
    (modifiers, (lparam.0 >> 16) as u16)
}

/// The same layout that Windows uses for `WM_HOTKEY`.
fn to_hotkey_parameter(modifiers: ShortcutModifiers, virtual_key: u16) -> u32 {
    (u32::from(virtual_key) << 16) | to_native_modifiers(modifiers).0
}

fn to_native_modifiers(modifiers: ShortcutModifiers) -> HOT_KEY_MODIFIERS {
    [
        (modifiers.has_windows, MOD_WIN),
        (modifiers.has_control, MOD_CONTROL),
        (modifiers.has_alt, MOD_ALT),
        (modifiers.has_shift, MOD_SHIFT),
    ]
    .into_iter()
    .filter(|&(is_held, _)| is_held)
    .fold(HOT_KEY_MODIFIERS(0), |flags, (_, flag)| flags | flag)
}

fn set_intercepted_keys(keys: Option<InterceptedKeys>) {
    if let Ok(mut intercepted_keys) = INTERCEPTED_KEYS.write() {
        *intercepted_keys = keys;
    }
}

/// Windows opens the Start menu when it sees nothing between pressing and
/// releasing the Windows key. This key means nothing to any application.
fn hide_modifiers_from_start_menu() {
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(UNASSIGNED_VIRTUAL_KEY),
                dwFlags: KEYEVENTF_KEYUP,
                ..Default::default()
            },
        },
    };
    unsafe {
        SendInput(&[input], size_of::<INPUT>() as i32);
    }
}

fn notify(window_handle: isize, identifier: i32, press: u32) {
    unsafe {
        let _ = PostMessageW(
            Some(HWND(window_handle as *mut _)),
            WM_HOTKEY,
            WPARAM(identifier as usize),
            LPARAM(press as isize),
        );
    }
}

/// `true` when no other application may see the key.
fn take_key(key: u32, is_press: bool) -> bool {
    let is_held = is_taken_key(key);
    if !is_held && (!is_press || is_modifier_key(key)) {
        return false;
    }
    let Ok(keys) = INTERCEPTED_KEYS.read() else {
        return false;
    };
    if is_held {
        if !is_press {
            let press = HELD_PRESS.swap(NO_PRESS, Ordering::AcqRel);
            // A new shortcut counts from the release on. Otherwise the key that
            // is still held would immediately trigger it.
            if let Some(InterceptedKeys::Recording { notified_window_handle }) = *keys {
                notify(notified_window_handle, RECORDED_SHORTCUT_IDENTIFIER, press);
            }
        }
        return true;
    }

    let virtual_key = key as u16;
    let modifiers = held_modifiers();
    let press = to_hotkey_parameter(modifiers, virtual_key);
    match &*keys {
        Some(InterceptedKeys::Recording { .. }) => {
            if !KeyboardShortcut::is_supported_key(virtual_key) && virtual_key != VK_ESCAPE.0 {
                return false;
            }
        }
        Some(InterceptedKeys::Shortcuts { notified_window_handle, shortcuts }) => {
            let pressed = shortcuts.iter().find(|(_, shortcut)| {
                shortcut.virtual_key() == virtual_key && shortcut.modifiers() == modifiers
            });
            let Some(&(purpose, _)) = pressed else {
                return false;
            };
            notify(*notified_window_handle, to_identifier(purpose), press);
        }
        None => return false,
    }
    HELD_PRESS.store(press, Ordering::Release);
    hide_modifiers_from_start_menu();
    true
}

unsafe extern "system" fn intercept_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && lparam.0 != 0 {
        let key_event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let is_press = matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        if take_key(key_event.vkCode, is_press) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::keyboard_shortcut::ShortcutAssignments;

    #[test]
    fn every_shortcut_is_recognized_when_it_is_pressed() {
        for purpose in [ShortcutPurpose::ReadScreenText, ShortcutPurpose::OpenForSelection] {
            assert_eq!(pressed_shortcut(WPARAM(to_identifier(purpose) as usize)), Some(purpose));
        }
        assert_eq!(pressed_shortcut(WPARAM(RECORDED_SHORTCUT_IDENTIFIER as usize)), None);
    }

    #[test]
    fn pressed_keys_survive_the_trip_through_a_message() {
        let shortcut = ShortcutAssignments::default().get(ShortcutPurpose::OpenForSelection);
        let parameter = LPARAM(to_hotkey_parameter(shortcut.modifiers(), shortcut.virtual_key()) as isize);
        assert_eq!(pressed_keys(parameter), (shortcut.modifiers(), shortcut.virtual_key()));
    }
}
