//! Notices whether the user replaces text that is selected in a text field or goes
//! on to something else, so that replacing text never costs the clipboard contents.
//!
//! The keyboard hook exists only while such a copy is pending. It never records which
//! key was pressed. Clicks are reported by the mouse hook, which always exists.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Accessibility::HWINEVENTHOOK;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MAPVK_VK_TO_CHAR, MapVirtualKeyW, VK_CAPITAL, VK_PACKET, VK_RMENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, KBDLLHOOKSTRUCT, PostMessageW, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_SYSKEYDOWN,
};

use crate::constants::window_identifiers::WM_APP_PENDING_COPY_DECIDED;
use crate::domain::geometry::{PhysicalPoint, PhysicalRect};
use crate::domain::keyboard_shortcut::ShortcutModifiers;
use crate::domain::pending_copy_decision::requires_copy;
use crate::platform::foreground_hook::ForegroundHook;
use crate::platform::keyboard_state::{held_modifiers, is_key_held, is_modifier_key};
use crate::platform::low_level_hook::LowLevelHook;
use crate::platform::mouse_input::OWN_INPUT_MARKER;

static IS_COPY_PENDING: AtomicBool = AtomicBool::new(false);
static NOTIFIED_HWND: AtomicIsize = AtomicIsize::new(0);
static TEXT_HWND: AtomicIsize = AtomicIsize::new(0);

pub struct PendingCopyWatcher {
    _keyboard_hook: Option<LowLevelHook>,
    _foreground_hook: ForegroundHook,
    text_areas: Vec<PhysicalRect>,
}

impl PendingCopyWatcher {
    /// Must be created on a thread that pumps messages. `text_window_handle` is the
    /// window in which the text is selected.
    pub fn start(
        notified_window: HWND,
        text_window_handle: isize,
        text_areas: Vec<PhysicalRect>,
    ) -> Self {
        NOTIFIED_HWND.store(notified_window.0 as isize, Ordering::Release);
        TEXT_HWND.store(text_window_handle, Ordering::Release);
        let watcher = Self {
            _keyboard_hook: LowLevelHook::install(WH_KEYBOARD_LL, Some(decide_on_key_press)).ok(),
            _foreground_hook: ForegroundHook::install(Some(decide_on_foreground_change)),
            text_areas,
        };
        // The user may have been faster, or the keys cannot be noticed.
        let active_window = unsafe { GetForegroundWindow() };
        if watcher._keyboard_hook.is_none() || active_window.0 as isize != text_window_handle {
            post_decision(true);
        }
        watcher
    }

    /// A click there can be the first one of a double-click that selects more or less of
    /// the same text, so it does not decide anything.
    pub fn is_on_text(&self, point: PhysicalPoint) -> bool {
        self.text_areas.iter().any(|area| area.contains(point))
    }

    /// Called by `SelectionWorker`, which keeps the text.
    pub fn set_copy_pending(is_pending: bool) {
        IS_COPY_PENDING.store(is_pending, Ordering::Release);
    }

    pub fn is_copy_pending() -> bool {
        IS_COPY_PENDING.load(Ordering::Acquire)
    }
}

fn post_decision(is_copy_wanted: bool) {
    let notified_window = HWND(NOTIFIED_HWND.load(Ordering::Acquire) as *mut _);
    let decision = WPARAM(usize::from(is_copy_wanted));
    unsafe {
        let _ = PostMessageW(
            Some(notified_window),
            WM_APP_PENDING_COPY_DECIDED,
            decision,
            LPARAM(0),
        );
    }
}

unsafe extern "system" fn decide_on_key_press(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN) && lparam.0 != 0 {
        let key_event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let key = key_event.vkCode;
        let is_ignored = key_event.dwExtraInfo == OWN_INPUT_MARKER
            || is_modifier_key(key)
            || key == u32::from(VK_CAPITAL.0);
        if !is_ignored {
            post_decision(requires_copy(key as u16, held_modifiers_for_typing(), types_character(key)));
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// `AltGr` types characters, but Windows reports it as `Ctrl` with the right `Alt` key.
fn held_modifiers_for_typing() -> ShortcutModifiers {
    let held = held_modifiers();
    let is_alt_graph_held = held.has_control && is_key_held(u32::from(VK_RMENU.0));
    ShortcutModifiers {
        has_control: held.has_control && !is_alt_graph_held,
        has_alt: held.has_alt && !is_alt_graph_held,
        ..held
    }
}

/// The screen keyboard and dictation send characters instead of keys.
fn types_character(virtual_key: u32) -> bool {
    virtual_key == u32::from(VK_PACKET.0)
        || unsafe { MapVirtualKeyW(virtual_key, MAPVK_VK_TO_CHAR) } != 0
}

unsafe extern "system" fn decide_on_foreground_change(
    _hook: HWINEVENTHOOK,
    _event: u32,
    window: HWND,
    _object_id: i32,
    _child_id: i32,
    _event_thread_id: u32,
    _event_time_ms: u32,
) {
    if window.0 as isize != TEXT_HWND.load(Ordering::Acquire) {
        post_decision(true);
    }
}
