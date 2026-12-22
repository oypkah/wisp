//! Non-activating, topmost Win32 overlay window with host-backdrop support.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreatePolygonRgn, CreateRoundRectRgn, DeleteObject, HRGN, RGN_OR, SetWindowRgn,
    WINDING,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW,
    FindWindowW, GWL_EXSTYLE, GWLP_USERDATA, GetWindowThreadProcessId,
    GetWindowLongPtrW, HWND_TOPMOST, IDC_ARROW, LWA_ALPHA, LoadCursorW,
    MA_NOACTIVATE, PostMessageW, PostQuitMessage, RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_CLOSE, WM_DESTROY,
    WM_MOUSEACTIVATE, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{BOOL, Result};

use crate::constants::layout_metrics::{PILL_ARROW_HALF_WIDTH_DIP, PILL_ARROW_HEIGHT_DIP};
use crate::constants::window_identifiers::{
    OVERLAY_WINDOW_CLASS_NAME, OVERLAY_WINDOW_TITLE, WM_APP_OPEN_SETTINGS,
};
use crate::domain::bubble_shape::{ArrowEdge, BubbleShape};
use crate::domain::geometry::{DpiScale, PhysicalRect};

const FULL_OPACITY_ALPHA: u8 = 255;

/// Contract implemented by the application controller to receive Win32 events
/// without coupling window registration details to domain orchestration.
pub trait WindowMessageHandler {
    fn handle_window_message(
        &mut self,
        window_handle: HWND,
        message_id: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Option<LRESULT>;
}

struct HandlerSlot {
    handler: Box<dyn WindowMessageHandler>,
}

thread_local! {
    /// Guards against re-entrant `wndproc` calls (e.g., while `TrackPopupMenu`
    /// runs its modal message loop) so we never create two `&mut` references.
    static IS_DISPATCHING_MESSAGE: Cell<bool> = const { Cell::new(false) };
}

pub struct OverlayWindow {
    window_handle: HWND,
}

impl OverlayWindow {
    pub fn create() -> Result<Self> {
        unsafe {
            let module_instance = GetModuleHandleW(None)?;
            let window_class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(overlay_window_procedure),
                hInstance: module_instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: OVERLAY_WINDOW_CLASS_NAME,
                ..Default::default()
            };
            RegisterClassExW(&window_class);

            let extended_styles = WS_EX_TOOLWINDOW
                | WS_EX_TOPMOST
                | WS_EX_NOACTIVATE
                | WS_EX_NOREDIRECTIONBITMAP
                | WS_EX_LAYERED
                | WS_EX_TRANSPARENT;

            let window_handle = CreateWindowExW(
                extended_styles,
                OVERLAY_WINDOW_CLASS_NAME,
                OVERLAY_WINDOW_TITLE,
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(module_instance.into()),
                None,
            )?;

            SetLayeredWindowAttributes(
                window_handle,
                COLORREF(0),
                FULL_OPACITY_ALPHA,
                LWA_ALPHA,
            )?;

            let enable_backdrop = BOOL(1);
            let _ = DwmSetWindowAttribute(
                window_handle,
                DWMWA_USE_HOSTBACKDROPBRUSH,
                (&enable_backdrop as *const BOOL).cast(),
                size_of::<BOOL>() as u32,
            );

            Ok(Self { window_handle })
        }
    }

    pub fn handle(&self) -> HWND {
        self.window_handle
    }

    pub fn attach_message_handler(window_handle: HWND, handler: Box<dyn WindowMessageHandler>) {
        let boxed_slot = Box::new(HandlerSlot { handler });
        unsafe {
            SetWindowLongPtrW(
                window_handle,
                GWLP_USERDATA,
                Box::into_raw(boxed_slot) as isize,
            );
        }
    }

    /// Shows the window so that it receives clicks, without activating it.
    pub fn show_interactive(
        window_handle: HWND,
        bounds: PhysicalRect,
        shape: &BubbleShape,
        dpi_scale: DpiScale,
    ) {
        Self::show(window_handle, bounds, shape, dpi_scale, false);
    }

    /// Shows the window so that clicks and hovering pass through it.
    pub fn show_click_through(
        &self,
        bounds: PhysicalRect,
        shape: &BubbleShape,
        dpi_scale: DpiScale,
    ) {
        Self::show(self.window_handle, bounds, shape, dpi_scale, true);
    }

    fn show(
        window_handle: HWND,
        bounds: PhysicalRect,
        shape: &BubbleShape,
        dpi_scale: DpiScale,
        is_click_through: bool,
    ) {
        unsafe {
            let _ = SetWindowPos(
                window_handle,
                Some(HWND_TOPMOST),
                bounds.left,
                bounds.top,
                bounds.width().max(1),
                bounds.height().max(1),
                SWP_NOACTIVATE,
            );
            let region = create_bubble_region(shape, dpi_scale);
            if !region.is_invalid() && SetWindowRgn(window_handle, Some(region), true) == 0 {
                let _ = DeleteObject(region.into());
            }
            Self::set_click_through(window_handle, is_click_through);
            let _ = ShowWindow(window_handle, SW_SHOWNOACTIVATE);
        }
    }

    /// Lets the instance that is already running show its settings in front.
    pub fn open_settings_of_running_instance() {
        unsafe {
            let Ok(window) = FindWindowW(OVERLAY_WINDOW_CLASS_NAME, None) else {
                return;
            };
            let mut process_id = 0;
            GetWindowThreadProcessId(window, Some(&mut process_id));
            let _ = AllowSetForegroundWindow(process_id);
            let _ = PostMessageW(Some(window), WM_APP_OPEN_SETTINGS, WPARAM(0), LPARAM(0));
        }
    }

    pub fn hide(window_handle: HWND) {
        unsafe {
            Self::set_click_through(window_handle, true);
            let _ = ShowWindow(window_handle, SW_HIDE);
        }
    }

    /// Posted rather than destroyed directly: this is called from inside the
    /// message handler, and destroying the window frees that same handler.
    pub fn request_close(window_handle: HWND) {
        unsafe {
            let _ = PostMessageW(Some(window_handle), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }

    fn set_click_through(window_handle: HWND, is_click_through: bool) {
        unsafe {
            let current_style = GetWindowLongPtrW(window_handle, GWL_EXSTYLE);
            let transparent_bit = WS_EX_TRANSPARENT.0 as isize;
            let updated_style = if is_click_through {
                current_style | transparent_bit
            } else {
                current_style & !transparent_bit
            };
            if updated_style != current_style {
                SetWindowLongPtrW(window_handle, GWL_EXSTYLE, updated_style);
            }
        }
    }
}

/// Clickable area: the body plus the arrow. It is one pixel larger than the
/// visible outline, whose smooth edges the compositor draws.
fn create_bubble_region(shape: &BubbleShape, dpi_scale: DpiScale) -> HRGN {
    let to_pixels = |length: f32| dpi_scale.logical_to_physical_length(length);
    let body_top = to_pixels(shape.body_top_dip());
    let body_bottom = to_pixels(shape.body_top_dip() + shape.body_height_dip);
    let corner_diameter = to_pixels(shape.corner_radius_dip * 2.0);
    unsafe {
        let body_region = CreateRoundRectRgn(
            0,
            body_top,
            to_pixels(shape.width_dip) + 1,
            body_bottom + 1,
            corner_diameter,
            corner_diameter,
        );
        if let Some(arrow) = shape.arrow {
            let tip_x = to_pixels(arrow.tip_x_dip);
            let half_width = to_pixels(PILL_ARROW_HALF_WIDTH_DIP) + 1;
            let height = to_pixels(PILL_ARROW_HEIGHT_DIP) + 1;
            let (base_y, tip_y) = match arrow.edge {
                ArrowEdge::Top => (body_top + 1, body_top - height),
                ArrowEdge::Bottom => (body_bottom - 1, body_bottom + height),
            };
            let arrow_region = CreatePolygonRgn(
                &[
                    POINT { x: tip_x - half_width, y: base_y },
                    POINT { x: tip_x, y: tip_y },
                    POINT { x: tip_x + half_width, y: base_y },
                ],
                WINDING,
            );
            CombineRgn(Some(body_region), Some(body_region), Some(arrow_region), RGN_OR);
            let _ = DeleteObject(arrow_region.into());
        }
        body_region
    }
}

unsafe extern "system" fn overlay_window_procedure(
    window_handle: HWND,
    message_id: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if message_id == WM_MOUSEACTIVATE {
            return LRESULT(MA_NOACTIVATE as isize);
        }

        let raw_slot = GetWindowLongPtrW(window_handle, GWLP_USERDATA) as *mut HandlerSlot;

        if message_id == WM_DESTROY {
            if !raw_slot.is_null() {
                SetWindowLongPtrW(window_handle, GWLP_USERDATA, 0);
                drop(Box::from_raw(raw_slot));
            }
            PostQuitMessage(0);
            return LRESULT(0);
        }

        if !raw_slot.is_null() && !IS_DISPATCHING_MESSAGE.get() {
            IS_DISPATCHING_MESSAGE.set(true);
            let response =
                (*raw_slot)
                    .handler
                    .handle_window_message(window_handle, message_id, wparam, lparam);
            IS_DISPATCHING_MESSAGE.set(false);

            if let Some(result) = response {
                return result;
            }
        }

        DefWindowProcW(window_handle, message_id, wparam, lparam)
    }
}
