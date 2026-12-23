//! Notices when text has been selected with the keyboard.
//!
//! Only runs while the user has chosen "Automatic" in the settings. The hook asks
//! of each key whether it selects text and forgets it right away.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, KBDLLHOOKSTRUCT, PostMessageW, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
};
use windows::core::Result;

use crate::constants::window_identifiers::WM_APP_KEYBOARD_SELECTION;
use crate::domain::keyboard_selection::selects_text;
use crate::platform::keyboard_state::{held_modifiers, held_modifiers_except, is_modifier_key};
use crate::platform::low_level_hook::LowLevelHook;

static NOTIFIED_WINDOW: AtomicIsize = AtomicIsize::new(0);
/// Whether the last key selected text while the modifiers are still held.
static HAS_SELECTED: AtomicBool = AtomicBool::new(false);
/// Whether no other key has been pressed since the last reported selection.
static IS_SELECTION_CURRENT: AtomicBool = AtomicBool::new(false);

pub struct KeyboardSelectionDetector {
    /// Uninstalls the hook when dropped.
    _keyboard_hook: LowLevelHook,
}

impl KeyboardSelectionDetector {
    /// Posts `WM_APP_KEYBOARD_SELECTION` to `notified_window` once the keys of a
    /// selection are released, not for every step in between.
    pub fn install(notified_window: HWND) -> Result<Self> {
        NOTIFIED_WINDOW.store(notified_window.0 as isize, Ordering::Release);
        HAS_SELECTED.store(false, Ordering::Release);
        let keyboard_hook = LowLevelHook::install(WH_KEYBOARD_LL, Some(detect_selection_keys))?;
        Ok(Self {
            _keyboard_hook: keyboard_hook,
        })
    }

    /// Some applications take a while to tell what is selected. By then, the user
    /// may already be typing over it.
    pub fn is_selection_current() -> bool {
        IS_SELECTION_CURRENT.load(Ordering::Acquire)
    }
}

fn process_key(key: u32, is_press: bool) {
    if is_press {
        if !is_modifier_key(key) {
            let has_selected = selects_text(key as u16, held_modifiers());
            HAS_SELECTED.store(has_selected, Ordering::Release);
            IS_SELECTION_CURRENT.store(false, Ordering::Release);
        }
    } else if HAS_SELECTED.load(Ordering::Acquire) && is_modifier_key(key) {
        let held = held_modifiers_except(Some(key));
        if !held.has_shift && !held.has_control {
            HAS_SELECTED.store(false, Ordering::Release);
            IS_SELECTION_CURRENT.store(true, Ordering::Release);
            let notified_window = HWND(NOTIFIED_WINDOW.load(Ordering::Acquire) as *mut _);
            unsafe {
                let _ = PostMessageW(
                    Some(notified_window),
                    WM_APP_KEYBOARD_SELECTION,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }
}

unsafe extern "system" fn detect_selection_keys(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && lparam.0 != 0 {
        let key_event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        process_key(key_event.vkCode, matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN));
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
