//! The shortcut that reads text from the screen, in every application.
//!
//! Windows gives a shortcut to a single application. When another one already
//! holds it, a keyboard hook takes the keys before they get there. The hook only
//! exists in that case and while the settings record a new shortcut. It compares
//! each key with the shortcut and never keeps what is typed.

use std::cell::RefCell;
use std::sync::RwLock;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    SendInput, UnregisterHotKey, VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, KBDLLHOOKSTRUCT, PostMessageW, WH_KEYBOARD_LL, WM_HOTKEY, WM_KEYDOWN,
    WM_SYSKEYDOWN,
};

use crate::constants::screen_text_constants::UNASSIGNED_VIRTUAL_KEY;
use crate::constants::window_identifiers::SCREEN_TEXT_SHORTCUT_IDENTIFIER;
use crate::domain::keyboard_shortcut::{KeyboardShortcut, ShortcutModifiers};
use crate::platform::low_level_hook::LowLevelHook;
use crate::platform::overlay_dismissal_watcher::is_modifier_key;

const NO_PRESS: u32 = 0;

static INTERCEPTED_KEYS: RwLock<Option<InterceptedKeys>> = RwLock::new(None);
/// The keys as in the `lparam` of `WM_HOTKEY`. Held keys repeat, but count once.
static HELD_PRESS: AtomicU32 = AtomicU32::new(NO_PRESS);

#[derive(Clone, Copy)]
struct InterceptedKeys {
    notified_window_handle: isize,
    /// `None` takes every key that can be part of one, to record it.
    shortcut: Option<KeyboardShortcut>,
}

/// Belongs to the thread of `window`, which receives `WM_HOTKEY`.
pub struct GlobalShortcut {
    window: HWND,
    keyboard_hook: RefCell<Option<LowLevelHook>>,
}

impl GlobalShortcut {
    pub const fn new(window: HWND) -> Self {
        Self {
            window,
            keyboard_hook: RefCell::new(None),
        }
    }

    /// Replaces the previous shortcut and ends recording.
    pub fn register(&self, shortcut: KeyboardShortcut) {
        self.release();
        let is_registered = unsafe {
            RegisterHotKey(
                Some(self.window),
                SCREEN_TEXT_SHORTCUT_IDENTIFIER,
                to_native_modifiers(shortcut.modifiers()) | MOD_NOREPEAT,
                u32::from(shortcut.virtual_key()),
            )
        };
        if is_registered.is_err() {
            self.intercept(self.window, Some(shortcut));
        }
    }

    /// Sends the pressed keys to `recording_window` as `WM_HOTKEY`, including
    /// shortcuts that would otherwise go to another application. `Esc` cancels.
    pub fn record(&self, recording_window: HWND) {
        self.release();
        self.intercept(recording_window, None);
    }

    /// Without the hook, the tray menu still offers the same.
    fn intercept(&self, notified_window: HWND, shortcut: Option<KeyboardShortcut>) {
        set_intercepted_keys(Some(InterceptedKeys {
            notified_window_handle: notified_window.0 as isize,
            shortcut,
        }));
        *self.keyboard_hook.borrow_mut() =
            LowLevelHook::install(WH_KEYBOARD_LL, Some(intercept_key)).ok();
    }

    fn release(&self) {
        drop(self.keyboard_hook.take());
        set_intercepted_keys(None);
        HELD_PRESS.store(NO_PRESS, Ordering::Release);
        unsafe {
            // Fails harmlessly when nothing is registered.
            let _ = UnregisterHotKey(Some(self.window), SCREEN_TEXT_SHORTCUT_IDENTIFIER);
        }
    }
}

impl Drop for GlobalShortcut {
    fn drop(&mut self) {
        self.release();
    }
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

fn held_modifiers() -> ShortcutModifiers {
    let is_held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
    ShortcutModifiers {
        has_windows: is_held(VK_LWIN) || is_held(VK_RWIN),
        has_control: is_held(VK_CONTROL),
        has_alt: is_held(VK_MENU),
        has_shift: is_held(VK_SHIFT),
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

impl InterceptedKeys {
    fn include(self, modifiers: ShortcutModifiers, virtual_key: u16) -> bool {
        self.shortcut.is_none_or(|shortcut| {
            shortcut.virtual_key() == virtual_key && shortcut.modifiers() == modifiers
        })
    }

    fn notify(self, press: u32) {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.notified_window_handle as *mut _)),
                WM_HOTKEY,
                WPARAM(SCREEN_TEXT_SHORTCUT_IDENTIFIER as usize),
                LPARAM(press as isize),
            );
        }
    }
}

/// `true` when no other application may see the key.
fn take_key(key: u32, is_press: bool) -> bool {
    let held_press = HELD_PRESS.load(Ordering::Acquire);
    let is_held = held_press != NO_PRESS && held_press >> 16 == key;
    if !is_held && (!is_press || is_modifier_key(key)) {
        return false;
    }
    let keys = INTERCEPTED_KEYS.read().ok().and_then(|keys| *keys);
    if is_held {
        if !is_press {
            HELD_PRESS.store(NO_PRESS, Ordering::Release);
            // A new shortcut counts from the release on. Otherwise the key that
            // is still held would immediately trigger it.
            if let Some(keys) = keys.filter(|keys| keys.shortcut.is_none()) {
                keys.notify(held_press);
            }
        }
        return true;
    }

    let virtual_key = key as u16;
    let can_be_recorded =
        KeyboardShortcut::is_supported_key(virtual_key) || virtual_key == VK_ESCAPE.0;
    let Some(keys) = keys.filter(|_| can_be_recorded) else {
        return false;
    };
    let modifiers = held_modifiers();
    if !keys.include(modifiers, virtual_key) {
        return false;
    }
    let press = to_hotkey_parameter(modifiers, virtual_key);
    HELD_PRESS.store(press, Ordering::Release);
    hide_modifiers_from_start_menu();
    if keys.shortcut.is_some() {
        keys.notify(press);
    }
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

    #[test]
    fn pressed_keys_survive_the_trip_through_a_message() {
        let shortcut = KeyboardShortcut::default();
        let parameter = LPARAM(to_hotkey_parameter(shortcut.modifiers(), shortcut.virtual_key()) as isize);
        assert_eq!(pressed_keys(parameter), (shortcut.modifiers(), shortcut.virtual_key()));
    }
}
