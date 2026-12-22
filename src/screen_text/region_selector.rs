//! Lets the user frame a part of the screen. The screen is frozen and dimmed
//! meanwhile, so menus and videos stay as they were.

use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateSolidBrush, DeleteObject, EndPaint, ExcludeClipRect, FillRect,
    HBRUSH, HDC, InvalidateRect, PAINTSTRUCT, SRCCOPY, UpdateWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, VIRTUAL_KEY, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
    GetForegroundWindow, GetMessageW, GetWindowLongPtrW, IDC_CROSS, IsWindowVisible, LoadCursorW,
    MSG, PostMessageW, PostQuitMessage, RegisterClassExW, SW_SHOW, SetForegroundWindow,
    SetWindowLongPtrW, ShowWindow, TranslateMessage, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE,
    WM_DISPLAYCHANGE, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NULL, WM_PAINT, WM_RBUTTONUP, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::Result;

use crate::constants::layout_metrics::MINIMUM_DRAG_DISTANCE_PHYSICAL_PX;
use crate::constants::screen_text_constants::FRAME_WIDTH_PX;
use crate::constants::theme_palette::RgbaColor;
use crate::constants::window_identifiers::{OVERLAY_WINDOW_TITLE, REGION_SELECTOR_WINDOW_CLASS_NAME};
use crate::domain::geometry::{PhysicalPoint, PhysicalRect};
use crate::platform::display_environment::query_virtual_screen_bounds;
use crate::platform::native_window::to_color_reference;
use crate::screen_text::screen_image::ScreenImage;

pub struct FramedRegion {
    pub screen_image: ScreenImage,
    /// Relative to the image.
    pub region: PhysicalRect,
    /// Where the mouse button was released, on the screen.
    pub release_point: PhysicalPoint,
}

enum SelectorOutcome {
    Cancelled,
    Framed {
        region: PhysicalRect,
        release_point: PhysicalPoint,
    },
}

struct DraggedRegion {
    start: PhysicalPoint,
    end: PhysicalPoint,
}

impl DraggedRegion {
    fn bounds(&self) -> PhysicalRect {
        PhysicalRect::from_corners(self.start, self.end)
    }
}

/// All points are relative to the window, which covers every monitor.
struct RegionSelector {
    window: HWND,
    screen_image: ScreenImage,
    dimmed_image: ScreenImage,
    frame_brush: HBRUSH,
    dragged_region: Option<DraggedRegion>,
    outcome: Option<SelectorOutcome>,
}

/// Blocks until the user has framed a region, or returns `None` after `Esc`, a
/// right click, or a switch to another window.
pub fn frame_screen_region(frame_color: RgbaColor) -> Option<FramedRegion> {
    let screen_bounds = query_virtual_screen_bounds();
    unsafe {
        // Waits until windows that were just hidden are gone from the screen.
        let _ = DwmFlush();
        let screen_image = ScreenImage::capture(screen_bounds).ok()?;
        let dimmed_image = screen_image.dimmed().ok()?;
        let previous_window = GetForegroundWindow();
        let window = create_native_window(screen_bounds).ok()?;

        let selector = RefCell::new(RegionSelector {
            window,
            screen_image,
            dimmed_image,
            frame_brush: CreateSolidBrush(to_color_reference(frame_color)),
            dragged_region: None,
            outcome: None,
        });
        SetWindowLongPtrW(window, GWLP_USERDATA, &raw const selector as isize);
        let _ = ShowWindow(window, SW_SHOW);
        let _ = UpdateWindow(window);
        let _ = SetForegroundWindow(window);
        run_until_finished(&selector);

        SetWindowLongPtrW(window, GWLP_USERDATA, 0);
        // The tray menu leaves an invisible window of Wisp in the foreground.
        if GetForegroundWindow() == window && IsWindowVisible(previous_window).as_bool() {
            let _ = SetForegroundWindow(previous_window);
        }
        let _ = DestroyWindow(window);

        let selector = selector.into_inner();
        let _ = DeleteObject(selector.frame_brush.into());
        match selector.outcome? {
            SelectorOutcome::Cancelled => None,
            SelectorOutcome::Framed {
                region,
                release_point,
            } => Some(FramedRegion {
                screen_image: selector.screen_image,
                region,
                release_point: PhysicalPoint::new(
                    screen_bounds.left + release_point.x,
                    screen_bounds.top + release_point.y,
                ),
            }),
        }
    }
}

fn create_native_window(bounds: PhysicalRect) -> Result<HWND> {
    unsafe {
        let module_instance = GetModuleHandleW(None)?;
        let window_class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(region_selector_procedure),
            hInstance: module_instance.into(),
            hCursor: LoadCursorW(None, IDC_CROSS)?,
            lpszClassName: REGION_SELECTOR_WINDOW_CLASS_NAME,
            ..Default::default()
        };
        // Fails harmlessly from the second time on.
        RegisterClassExW(&window_class);
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            REGION_SELECTOR_WINDOW_CLASS_NAME,
            OVERLAY_WINDOW_TITLE,
            WS_POPUP,
            bounds.left,
            bounds.top,
            bounds.width(),
            bounds.height(),
            None,
            None,
            Some(module_instance.into()),
            None,
        )
    }
}

fn run_until_finished(selector: &RefCell<RegionSelector>) {
    let mut message = MSG::default();
    unsafe {
        while selector.borrow().outcome.is_none() {
            if GetMessageW(&mut message, None, 0, 0).0 <= 0 {
                // Meant for the main message loop.
                PostQuitMessage(message.wParam.0 as i32);
                return;
            }
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

impl RegionSelector {
    fn finish(&mut self, outcome: SelectorOutcome) {
        self.outcome = Some(outcome);
        // Wakes up the message loop, which sent messages do not.
        unsafe {
            let _ = PostMessageW(Some(self.window), WM_NULL, WPARAM(0), LPARAM(0));
        }
    }

    fn on_mouse_pressed(&mut self, point: PhysicalPoint) {
        self.dragged_region = Some(DraggedRegion {
            start: point,
            end: point,
        });
        unsafe {
            SetCapture(self.window);
        }
    }

    fn on_mouse_moved(&mut self, point: PhysicalPoint) {
        if let Some(dragged_region) = &mut self.dragged_region {
            let previous = dragged_region.bounds();
            dragged_region.end = point;
            let changed = previous.union(dragged_region.bounds());
            self.request_redraw(changed);
        }
    }

    fn on_mouse_released(&mut self, point: PhysicalPoint) {
        self.on_mouse_moved(point);
        let Some(dragged_region) = self.dragged_region.take() else {
            return;
        };
        unsafe {
            let _ = ReleaseCapture();
        }
        let framed = dragged_region.bounds();
        let region = framed.intersection(self.screen_image.bounds());
        if region.width().min(region.height()) < MINIMUM_DRAG_DISTANCE_PHYSICAL_PX {
            // A click without dragging: the user can still try again.
            self.request_redraw(framed);
        } else {
            self.finish(SelectorOutcome::Framed {
                region,
                release_point: point,
            });
        }
    }

    fn request_redraw(&self, region: PhysicalRect) {
        let area = to_native_rect(region.expanded(FRAME_WIDTH_PX));
        unsafe {
            let _ = InvalidateRect(Some(self.window), Some(&area), false);
        }
    }

    fn paint(&self) {
        let mut paint_request = PAINTSTRUCT::default();
        unsafe {
            let device_context = BeginPaint(self.window, &mut paint_request);
            // Every pixel is drawn once, so nothing flickers.
            if let Some(dragged_region) = &self.dragged_region {
                self.draw_region(device_context, dragged_region.bounds());
            }
            copy_image(device_context, &self.dimmed_image, paint_request.rcPaint);
            let _ = EndPaint(self.window, &paint_request);
        }
    }

    /// Keeps the drawn area out of what is painted next.
    fn draw_region(&self, device_context: HDC, region: PhysicalRect) {
        let inner = to_native_rect(region);
        let outer = to_native_rect(region.expanded(FRAME_WIDTH_PX));
        unsafe {
            copy_image(device_context, &self.screen_image, inner);
            ExcludeClipRect(device_context, inner.left, inner.top, inner.right, inner.bottom);
            FillRect(device_context, &outer, self.frame_brush);
            ExcludeClipRect(device_context, outer.left, outer.top, outer.right, outer.bottom);
        }
    }

    fn handle_message(
        &mut self,
        message_id: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Option<LRESULT> {
        match message_id {
            WM_PAINT => self.paint(),
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_LBUTTONDOWN => self.on_mouse_pressed(client_point(lparam)),
            WM_MOUSEMOVE => self.on_mouse_moved(client_point(lparam)),
            WM_LBUTTONUP => self.on_mouse_released(client_point(lparam)),
            // Not on the press: the release would open a menu in the window below.
            WM_RBUTTONUP | WM_CLOSE | WM_DISPLAYCHANGE => self.finish(SelectorOutcome::Cancelled),
            WM_KEYDOWN if VIRTUAL_KEY(wparam.0 as u16) == VK_ESCAPE => {
                self.finish(SelectorOutcome::Cancelled);
            }
            WM_ACTIVATE if wparam.0 as u32 & 0xFFFF == WA_INACTIVE => {
                self.finish(SelectorOutcome::Cancelled);
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }
}

fn copy_image(device_context: HDC, image: &ScreenImage, area: RECT) {
    unsafe {
        let _ = BitBlt(
            device_context,
            area.left,
            area.top,
            area.right - area.left,
            area.bottom - area.top,
            Some(image.device_context()),
            area.left,
            area.top,
            SRCCOPY,
        );
    }
}

const fn to_native_rect(bounds: PhysicalRect) -> RECT {
    RECT {
        left: bounds.left,
        top: bounds.top,
        right: bounds.right,
        bottom: bounds.bottom,
    }
}

fn client_point(lparam: LPARAM) -> PhysicalPoint {
    PhysicalPoint::new(
        i32::from(lparam.0 as u16 as i16),
        i32::from((lparam.0 >> 16) as u16 as i16),
    )
}

unsafe extern "system" fn region_selector_procedure(
    window: HWND,
    message_id: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        let selector = GetWindowLongPtrW(window, GWLP_USERDATA) as *const RefCell<RegionSelector>;
        if !selector.is_null()
            && let Ok(mut selector) = (*selector).try_borrow_mut()
            && let Some(result) = selector.handle_message(message_id, wparam, lparam)
        {
            return result;
        }
        DefWindowProcW(window, message_id, wparam, lparam)
    }
}
