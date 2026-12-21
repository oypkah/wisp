//! Low-level mouse hook (`WH_MOUSE_LL`) detecting text-selection gestures.
//!
//! Designed for zero steady-state overhead: the hook callback performs only
//! atomic integer reads/writes and posts asynchronous `WM_APP_*` messages to
//! the overlay window without blocking Windows' input pipeline.
//!
//! The hook lives on its own thread because Windows delivers every mouse event
//! through it: slow work on the UI thread (launching a browser, drawing) would
//! otherwise make the cursor stutter system-wide.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, PeekMessageW, PostMessageW,
    PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_QUIT, WM_RBUTTONDOWN, WindowFromPoint,
};
use windows::core::{Error, Result};

use crate::constants::layout_metrics::{
    MAXIMUM_CLICK_HOLD_FOR_DOUBLE_CLICK_MS, MINIMUM_DRAG_DISTANCE_PHYSICAL_PX,
};
use crate::constants::window_identifiers::{WM_APP_DISMISS_OVERLAY, WM_APP_SELECTION_GESTURE};
use crate::domain::geometry::{PhysicalPoint, PhysicalRect};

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

static PREVIOUS_CLICK_X_PX: AtomicI32 = AtomicI32::new(0);
static PREVIOUS_CLICK_Y_PX: AtomicI32 = AtomicI32::new(0);
static PREVIOUS_CLICK_TIMESTAMP_MS: AtomicU64 = AtomicU64::new(0);

static LATEST_GESTURE_CURSOR_X_PX: AtomicI32 = AtomicI32::new(0);
static LATEST_GESTURE_CURSOR_Y_PX: AtomicI32 = AtomicI32::new(0);
static LATEST_GESTURE_SOURCE_HWND: AtomicIsize = AtomicIsize::new(0);

pub struct GestureSnapshot {
    pub cursor_point: PhysicalPoint,
    pub source_window_handle: isize,
}

pub struct MouseSelectionDetector {
    hook_thread_id: u32,
    hook_thread: Option<JoinHandle<()>>,
}

impl MouseSelectionDetector {
    pub fn install(overlay_window_handle: HWND) -> Result<Self> {
        TARGET_OVERLAY_HWND.store(overlay_window_handle.0 as isize, Ordering::Release);
        let (startup_sender, startup_receiver) = mpsc::channel::<Result<u32>>();
        let hook_thread = thread::spawn(move || run_mouse_hook_thread(&startup_sender));
        let hook_thread_id = startup_receiver
            .recv()
            .unwrap_or_else(|_| Err(Error::from_thread()))?;
        Ok(Self {
            hook_thread_id,
            hook_thread: Some(hook_thread),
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

    pub fn read_latest_gesture_snapshot() -> GestureSnapshot {
        GestureSnapshot {
            cursor_point: PhysicalPoint::new(
                LATEST_GESTURE_CURSOR_X_PX.load(Ordering::Acquire),
                LATEST_GESTURE_CURSOR_Y_PX.load(Ordering::Acquire),
            ),
            source_window_handle: LATEST_GESTURE_SOURCE_HWND.load(Ordering::Acquire),
        }
    }
}

impl Drop for MouseSelectionDetector {
    fn drop(&mut self) {
        TARGET_OVERLAY_HWND.store(0, Ordering::Release);
        let quit_request =
            unsafe { PostThreadMessageW(self.hook_thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if quit_request.is_ok()
            && let Some(hook_thread) = self.hook_thread.take()
        {
            let _ = hook_thread.join();
        }
    }
}

/// Installs the hook, reports the outcome once, then pumps messages (which is
/// how Windows invokes the hook) until `WM_QUIT` arrives.
fn run_mouse_hook_thread(startup_sender: &mpsc::Sender<Result<u32>>) {
    unsafe {
        let mut message = MSG::default();
        // Creates this thread's message queue, so a quit request cannot be lost.
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);

        let hook_handle =
            match SetWindowsHookExW(WH_MOUSE_LL, Some(low_level_mouse_procedure), None, 0) {
                Ok(hook_handle) => hook_handle,
                Err(error) => {
                    let _ = startup_sender.send(Err(error));
                    return;
                }
            };
        let _ = startup_sender.send(Ok(GetCurrentThreadId()));

        while GetMessageW(&mut message, None, 0, 0).0 > 0 {}
        let _ = UnhookWindowsHookEx(hook_handle);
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

fn post_to_overlay(message_id: u32) {
    let raw_hwnd = TARGET_OVERLAY_HWND.load(Ordering::Acquire);
    if raw_hwnd != 0 {
        let overlay_hwnd = HWND(raw_hwnd as *mut _);
        unsafe {
            let _ = PostMessageW(Some(overlay_hwnd), message_id, WPARAM(0), LPARAM(0));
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
                        BUTTON_DOWN_ACTIVE.store(true, Ordering::Release);
                    }
                }
            }
            WM_RBUTTONDOWN | WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                if !is_point_inside_visible_overlay(cursor_point)
                    && IS_OVERLAY_VISIBLE.load(Ordering::Acquire)
                {
                    post_to_overlay(WM_APP_DISMISS_OVERLAY);
                }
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

                if is_drag_selection || is_multi_click_selection {
                    let source_window = unsafe { WindowFromPoint(mouse_event.pt) };
                    let overlay_raw = TARGET_OVERLAY_HWND.load(Ordering::Acquire);
                    if (source_window.0 as isize) != overlay_raw {
                        LATEST_GESTURE_CURSOR_X_PX.store(cursor_point.x, Ordering::Release);
                        LATEST_GESTURE_CURSOR_Y_PX.store(cursor_point.y, Ordering::Release);
                        LATEST_GESTURE_SOURCE_HWND
                            .store(source_window.0 as isize, Ordering::Release);
                        post_to_overlay(WM_APP_SELECTION_GESTURE);
                    }
                }
            }
            _ => {}
        }
    }

    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
