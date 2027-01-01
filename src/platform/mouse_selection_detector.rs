//! Low-level mouse hook (`WH_MOUSE_LL`) detecting text-selection gestures.
//!
//! Designed for zero steady-state overhead: the hook callback performs only
//! atomic integer reads/writes and a few quick queries of Windows, and posts
//! asynchronous `WM_APP_*` messages to the overlay window without blocking
//! Windows' input pipeline.
//!
//! `LowLevelHook` runs it on its own thread.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU64, Ordering};
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetDoubleClickTime, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, MSLLHOOKSTRUCT, PostMessageW, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WindowFromPoint,
};
use windows::core::Result;

use crate::constants::layout_metrics::{
    MAXIMUM_CLICK_HOLD_FOR_DOUBLE_CLICK_MS, MINIMUM_DRAG_DISTANCE_PHYSICAL_PX,
};
use crate::constants::window_identifiers::{
    WM_APP_DISMISS_OVERLAY, WM_APP_PASTE_BUTTON_PRESSED, WM_APP_PENDING_COPY_CLICK,
    WM_APP_PENDING_COPY_DECIDED,
    WM_APP_SELECTION_GESTURE,
};
use crate::domain::geometry::{PhysicalPoint, PhysicalRect};
use crate::domain::paste_button::PasteButton;
use crate::platform::display_environment::is_text_ibeam_cursor_active;
use crate::platform::keyboard_state::is_key_held;
use crate::platform::low_level_hook::LowLevelHook;
use crate::platform::mouse_input::OWN_INPUT_MARKER;
use crate::platform::paste_button_press::PasteButtonPress;
use crate::platform::pending_copy_watcher::PendingCopyWatcher;

static TARGET_OVERLAY_HWND: AtomicIsize = AtomicIsize::new(0);
static IS_DETECTION_PAUSED: AtomicBool = AtomicBool::new(false);
static IS_OVERLAY_VISIBLE: AtomicBool = AtomicBool::new(false);

static OVERLAY_LEFT_PX: AtomicI32 = AtomicI32::new(0);
static OVERLAY_TOP_PX: AtomicI32 = AtomicI32::new(0);
static OVERLAY_RIGHT_PX: AtomicI32 = AtomicI32::new(0);
static OVERLAY_BOTTOM_PX: AtomicI32 = AtomicI32::new(0);

static BUTTON_DOWN_ACTIVE: AtomicBool = AtomicBool::new(false);
static BUTTON_DOWN_X_PX: AtomicI32 = AtomicI32::new(0);
static BUTTON_DOWN_Y_PX: AtomicI32 = AtomicI32::new(0);
static BUTTON_DOWN_TIMESTAMP_MS: AtomicU64 = AtomicU64::new(0);
static BUTTON_DOWN_ON_TEXT: AtomicBool = AtomicBool::new(false);

/// The last press of the left button anywhere, also when Wisp has sent it.
static LATEST_PRESS_X_PX: AtomicI32 = AtomicI32::new(0);
static LATEST_PRESS_Y_PX: AtomicI32 = AtomicI32::new(0);
static LATEST_PRESS_TIMESTAMP_MS: AtomicU64 = AtomicU64::new(0);

/// When the left button was last released, wherever the cursor is, except at the
/// end of a selection gesture.
static LATEST_CLICK_TIMESTAMP_MS: AtomicU64 = AtomicU64::new(0);

static PREVIOUS_CLICK_X_PX: AtomicI32 = AtomicI32::new(0);
static PREVIOUS_CLICK_Y_PX: AtomicI32 = AtomicI32::new(0);
static PREVIOUS_CLICK_TIMESTAMP_MS: AtomicU64 = AtomicU64::new(0);

static LATEST_GESTURE_START_X_PX: AtomicI32 = AtomicI32::new(0);
static LATEST_GESTURE_START_Y_PX: AtomicI32 = AtomicI32::new(0);
static LATEST_GESTURE_CURSOR_X_PX: AtomicI32 = AtomicI32::new(0);
static LATEST_GESTURE_CURSOR_Y_PX: AtomicI32 = AtomicI32::new(0);
static LATEST_GESTURE_ON_TEXT: AtomicBool = AtomicBool::new(false);
static LATEST_GESTURE_SOURCE_HWND: AtomicIsize = AtomicIsize::new(0);

/// Tells Windows that the application must not get the event.
const HELD_BACK: LRESULT = LRESULT(1);

pub struct GestureSnapshot {
    /// Where the mouse button was pressed.
    pub start_point: PhysicalPoint,
    pub cursor_point: PhysicalPoint,
    /// Whether the mouse cursor pointed to text at the start or at the end.
    pub is_on_text: bool,
    pub source_window_handle: isize,
}

pub struct ButtonPress {
    pub point: PhysicalPoint,
    timestamp_ms: u64,
}

impl ButtonPress {
    pub fn elapsed(&self) -> Duration {
        let now_ms = unsafe { GetTickCount64() };
        Duration::from_millis(now_ms.saturating_sub(self.timestamp_ms))
    }
}

pub struct MouseSelectionDetector {
    /// Uninstalls the hook when dropped.
    _mouse_hook: LowLevelHook,
}

impl MouseSelectionDetector {
    pub fn install(overlay_window_handle: HWND) -> Result<Self> {
        TARGET_OVERLAY_HWND.store(overlay_window_handle.0 as isize, Ordering::Release);
        let mouse_hook = LowLevelHook::install(WH_MOUSE_LL, Some(low_level_mouse_procedure))?;
        Ok(Self {
            _mouse_hook: mouse_hook,
        })
    }

    pub fn set_paused(is_paused: bool) {
        IS_DETECTION_PAUSED.store(is_paused, Ordering::Release);
    }

    pub fn update_overlay_visibility(is_visible: bool, visible_bounds: Option<PhysicalRect>) {
        if let Some(bounds) = visible_bounds {
            OVERLAY_LEFT_PX.store(bounds.left, Ordering::Release);
            OVERLAY_TOP_PX.store(bounds.top, Ordering::Release);
            OVERLAY_RIGHT_PX.store(bounds.right, Ordering::Release);
            OVERLAY_BOTTOM_PX.store(bounds.bottom, Ordering::Release);
        }
        IS_OVERLAY_VISIBLE.store(is_visible, Ordering::Release);
    }

    pub fn latest_press() -> ButtonPress {
        ButtonPress {
            point: PhysicalPoint::new(
                LATEST_PRESS_X_PX.load(Ordering::Acquire),
                LATEST_PRESS_Y_PX.load(Ordering::Acquire),
            ),
            timestamp_ms: LATEST_PRESS_TIMESTAMP_MS.load(Ordering::Acquire),
        }
    }

    pub fn latest_click_timestamp_ms() -> u64 {
        LATEST_CLICK_TIMESTAMP_MS.load(Ordering::Acquire)
    }

    pub fn read_latest_gesture_snapshot() -> GestureSnapshot {
        GestureSnapshot {
            start_point: PhysicalPoint::new(
                LATEST_GESTURE_START_X_PX.load(Ordering::Acquire),
                LATEST_GESTURE_START_Y_PX.load(Ordering::Acquire),
            ),
            cursor_point: PhysicalPoint::new(
                LATEST_GESTURE_CURSOR_X_PX.load(Ordering::Acquire),
                LATEST_GESTURE_CURSOR_Y_PX.load(Ordering::Acquire),
            ),
            is_on_text: LATEST_GESTURE_ON_TEXT.load(Ordering::Acquire),
            source_window_handle: LATEST_GESTURE_SOURCE_HWND.load(Ordering::Acquire),
        }
    }
}

impl Drop for MouseSelectionDetector {
    fn drop(&mut self) {
        TARGET_OVERLAY_HWND.store(0, Ordering::Release);
    }
}

fn is_point_inside_visible_overlay(point: PhysicalPoint) -> bool {
    if !IS_OVERLAY_VISIBLE.load(Ordering::Acquire) {
        return false;
    }
    let bounds = PhysicalRect::new(
        OVERLAY_LEFT_PX.load(Ordering::Acquire),
        OVERLAY_TOP_PX.load(Ordering::Acquire),
        OVERLAY_RIGHT_PX.load(Ordering::Acquire),
        OVERLAY_BOTTOM_PX.load(Ordering::Acquire),
    );
    bounds.contains(point)
}

fn paste_button_of(message_id: u32) -> Option<PasteButton> {
    match message_id {
        WM_MBUTTONDOWN | WM_MBUTTONUP => Some(PasteButton::Middle),
        WM_RBUTTONDOWN | WM_RBUTTONUP => Some(PasteButton::Right),
        _ => None,
    }
}

fn post_to_overlay(message_id: u32) {
    post_to_overlay_with(message_id, WPARAM(0));
}

fn post_to_overlay_with(message_id: u32, wparam: WPARAM) {
    let raw_hwnd = TARGET_OVERLAY_HWND.load(Ordering::Acquire);
    if raw_hwnd != 0 {
        let overlay_hwnd = HWND(raw_hwnd as *mut _);
        unsafe {
            let _ = PostMessageW(Some(overlay_hwnd), message_id, wparam, LPARAM(0));
        }
    }
}

unsafe extern "system" fn low_level_mouse_procedure(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && lparam.0 != 0 {
        let mouse_event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let cursor_point = PhysicalPoint::new(mouse_event.pt.x, mouse_event.pt.y);
        let message_id = wparam.0 as u32;
        PasteButtonPress::notice_typing(cursor_point, mouse_event.time);
        if message_id == WM_LBUTTONDOWN {
            LATEST_PRESS_X_PX.store(cursor_point.x, Ordering::Release);
            LATEST_PRESS_Y_PX.store(cursor_point.y, Ordering::Release);
            LATEST_PRESS_TIMESTAMP_MS.store(unsafe { GetTickCount64() }, Ordering::Release);
        }
        if mouse_event.dwExtraInfo == OWN_INPUT_MARKER {
            return unsafe { CallNextHookEx(None, code, wparam, lparam) };
        }
        let mut is_selection_gesture = false;

        match message_id {
            WM_LBUTTONDOWN => {
                if is_point_inside_visible_overlay(cursor_point) {
                    BUTTON_DOWN_ACTIVE.store(false, Ordering::Release);
                } else {
                    if IS_OVERLAY_VISIBLE.load(Ordering::Acquire) {
                        post_to_overlay(WM_APP_DISMISS_OVERLAY);
                    }
                    if !IS_DETECTION_PAUSED.load(Ordering::Acquire) {
                        let now_ms = unsafe { GetTickCount64() };
                        BUTTON_DOWN_X_PX.store(cursor_point.x, Ordering::Release);
                        BUTTON_DOWN_Y_PX.store(cursor_point.y, Ordering::Release);
                        BUTTON_DOWN_TIMESTAMP_MS.store(now_ms, Ordering::Release);
                        BUTTON_DOWN_ON_TEXT
                            .store(is_text_ibeam_cursor_active(), Ordering::Release);
                        BUTTON_DOWN_ACTIVE.store(true, Ordering::Release);
                    }
                }
            }
            WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let is_inside_overlay = is_point_inside_visible_overlay(cursor_point);
                let is_held_back = !is_inside_overlay
                    && !IS_DETECTION_PAUSED.load(Ordering::Acquire)
                    && paste_button_of(message_id)
                        .is_some_and(|button| PasteButtonPress::hold_back(button, cursor_point));
                // Comes first, because Wisp can restart when the bar has closed.
                if is_held_back {
                    post_to_overlay(WM_APP_PASTE_BUTTON_PRESSED);
                } else if !is_inside_overlay && paste_button_of(message_id).is_some()
                    && PendingCopyWatcher::is_copy_pending()
                {
                    // A menu opens. The worker decides about a press that may paste.
                    post_to_overlay_with(WM_APP_PENDING_COPY_DECIDED, WPARAM(1));
                }
                if !is_inside_overlay && IS_OVERLAY_VISIBLE.load(Ordering::Acquire) {
                    post_to_overlay(WM_APP_DISMISS_OVERLAY);
                }
                if is_held_back {
                    return HELD_BACK;
                }
            }
            WM_RBUTTONUP | WM_MBUTTONUP
                if paste_button_of(message_id)
                    .is_some_and(PasteButtonPress::hold_back_release) =>
            {
                return HELD_BACK;
            }
            WM_LBUTTONUP
                if BUTTON_DOWN_ACTIVE.swap(false, Ordering::AcqRel)
                    && !IS_DETECTION_PAUSED.load(Ordering::Acquire)
                    && !is_point_inside_visible_overlay(cursor_point) =>
            {
                let now_ms = unsafe { GetTickCount64() };
                let down_point = PhysicalPoint::new(
                    BUTTON_DOWN_X_PX.load(Ordering::Acquire),
                    BUTTON_DOWN_Y_PX.load(Ordering::Acquire),
                );
                let down_timestamp_ms = BUTTON_DOWN_TIMESTAMP_MS.load(Ordering::Acquire);
                let drag_distance = cursor_point.max_axis_distance_to(down_point);

                let is_drag_selection = drag_distance >= MINIMUM_DRAG_DISTANCE_PHYSICAL_PX;
                let is_multi_click_selection = if !is_drag_selection
                    && now_ms.saturating_sub(down_timestamp_ms)
                        <= MAXIMUM_CLICK_HOLD_FOR_DOUBLE_CLICK_MS
                {
                    let previous_point = PhysicalPoint::new(
                        PREVIOUS_CLICK_X_PX.load(Ordering::Acquire),
                        PREVIOUS_CLICK_Y_PX.load(Ordering::Acquire),
                    );
                    let previous_timestamp_ms = PREVIOUS_CLICK_TIMESTAMP_MS.load(Ordering::Acquire);
                    let double_click_window_ms = u64::from(unsafe { GetDoubleClickTime() });

                    PREVIOUS_CLICK_X_PX.store(cursor_point.x, Ordering::Release);
                    PREVIOUS_CLICK_Y_PX.store(cursor_point.y, Ordering::Release);
                    PREVIOUS_CLICK_TIMESTAMP_MS.store(now_ms, Ordering::Release);

                    now_ms.saturating_sub(previous_timestamp_ms) <= double_click_window_ms
                        && cursor_point.max_axis_distance_to(previous_point)
                            <= MINIMUM_DRAG_DISTANCE_PHYSICAL_PX
                } else {
                    PREVIOUS_CLICK_TIMESTAMP_MS.store(0, Ordering::Release);
                    false
                };

                let is_extended_selection = is_key_held(u32::from(VK_SHIFT.0));

                is_selection_gesture =
                    is_drag_selection || is_multi_click_selection || is_extended_selection;
                if is_selection_gesture {
                    let source_window = unsafe { WindowFromPoint(mouse_event.pt) };
                    let overlay_raw = TARGET_OVERLAY_HWND.load(Ordering::Acquire);
                    if (source_window.0 as isize) != overlay_raw {
                        LATEST_GESTURE_START_X_PX.store(down_point.x, Ordering::Release);
                        LATEST_GESTURE_START_Y_PX.store(down_point.y, Ordering::Release);
                        LATEST_GESTURE_CURSOR_X_PX.store(cursor_point.x, Ordering::Release);
                        LATEST_GESTURE_CURSOR_Y_PX.store(cursor_point.y, Ordering::Release);
                        LATEST_GESTURE_ON_TEXT.store(
                            BUTTON_DOWN_ON_TEXT.load(Ordering::Acquire)
                                || is_text_ibeam_cursor_active(),
                            Ordering::Release,
                        );
                        LATEST_GESTURE_SOURCE_HWND
                            .store(source_window.0 as isize, Ordering::Release);
                        post_to_overlay(WM_APP_SELECTION_GESTURE);
                    }
                }
            }
            _ => {}
        }
        if message_id == WM_LBUTTONUP && !is_selection_gesture {
            LATEST_CLICK_TIMESTAMP_MS.store(unsafe { GetTickCount64() }, Ordering::Release);
            if PendingCopyWatcher::is_copy_pending()
                && !is_point_inside_visible_overlay(cursor_point)
            {
                post_to_overlay(WM_APP_PENDING_COPY_CLICK);
            }
        }
    }

    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::POINT;

    use super::*;

    fn send(message_id: u32, x: i32) {
        let event = MSLLHOOKSTRUCT { pt: POINT { x, y: 0 }, ..Default::default() };
        let event_pointer = LPARAM(&raw const event as isize);
        unsafe { low_level_mouse_procedure(0, WPARAM(message_id as usize), event_pointer) };
    }

    #[test]
    fn selecting_text_is_not_a_click() {
        send(WM_LBUTTONDOWN, 0);
        send(WM_LBUTTONUP, 10 * MINIMUM_DRAG_DISTANCE_PHYSICAL_PX);
        assert_eq!(MouseSelectionDetector::latest_click_timestamp_ms(), 0);

        send(WM_LBUTTONDOWN, 0);
        send(WM_LBUTTONUP, 0);
        assert_ne!(MouseSelectionDetector::latest_click_timestamp_ms(), 0);
    }
}
