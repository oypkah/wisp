//! Shown until it is closed once: the user tries both ways to open the bar and
//! learns where Wisp runs. One practice text is a real text field, the other is
//! part of a picture, so the real bar opens for both.

use std::cell::RefCell;
use std::rc::Rc;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET,
    DeleteObject, FW_NORMAL, HBRUSH, HDC, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, ScreenToClient,
    SetBkColor, SetTextColor,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_RETURN,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyIcon, ES_CENTER, ES_READONLY, GA_ROOT, GWLP_USERDATA,
    GetAncestor, GetWindowLongPtrW, HICON, HideCaret, IDC_ARROW, LoadCursorW, PostMessageW,
    RegisterClassExW, STM_SETICON, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_ACTIVATE, WM_CHAR, WM_CLOSE, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED,
    WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETFOCUS, WM_SETFONT,
    WM_SETTINGCHANGE, WNDCLASSEXW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_SYSMENU, WS_VISIBLE,
};
use windows::core::{PCWSTR, Result, w};

use crate::constants::theme_palette::{
    PICTURE_MEADOW, PICTURE_SKY, PICTURE_SUN, PICTURE_TEXT, ThemeColors, UI_TEXT_FONT_FAMILY,
};
use crate::constants::window_identifiers::{
    OVERLAY_WINDOW_TITLE, PICTURE_PRACTICE_TEXT, PRACTICE_TEXT, WELCOME_WINDOW_CLASS_NAME,
    WM_APP_PRACTICE_SUCCEEDED, WM_APP_SCREEN_TEXT_PRACTICE_SUCCEEDED,
};
use crate::domain::ai_assistant::AiAssistant;
use crate::domain::geometry::{LogicalPoint, LogicalRect, PhysicalPoint};
use crate::domain::keyboard_shortcut::KeyboardShortcut;
use crate::localization::ui_text::{SHORTCUT_PLACEHOLDER, UiText};
use crate::platform::application_icon::{load_application_icon, load_application_icon_at};
use crate::platform::native_window::{
    apply_suggested_bounds, apply_title_bar_theme, center_on_monitor, client_size_px,
    outer_size_px, request_redraw, to_color_reference, window_dpi_scale,
};
use crate::platform::system_theme::{is_dark_theme_active, resolve_theme_colors};
use crate::platform::user_locale::resolve_ui_text;
use crate::rendering::direct2d_canvas::{Direct2dCanvas, TextAlignment};
use crate::rendering::form_controls::{
    choice_area, control_bounds, draw_control_box, draw_segment, split_evenly,
};
use crate::rendering::graphics_device::DrawingFactories;
use crate::rendering::window_painter::WindowPainter;
use crate::settings::settings_store::SettingsStore;

const WINDOW_WIDTH_DIP: f32 = 420.0;
const WINDOW_HEIGHT_DIP: f32 = 526.0;
const HEADER_ICON_BOUNDS: LogicalRect = LogicalRect::new(24.0, 22.0, 36.0, 36.0);
const TITLE_BOUNDS: LogicalRect = LogicalRect::new(72.0, 18.0, 324.0, 24.0);
const SUBTITLE_BOUNDS: LogicalRect = LogicalRect::new(72.0, 41.0, 324.0, 20.0);
/// The space above the practice text is where the bar opens.
const CARD_BOUNDS: LogicalRect = LogicalRect::new(24.0, 76.0, 372.0, 138.0);
const PRACTICE_BOUNDS: LogicalRect = LogicalRect::new(36.0, 140.0, 348.0, 32.0);
const HINT_BOUNDS: LogicalRect = LogicalRect::new(32.0, 178.0, 356.0, 22.0);
const PICTURE_CARD_BOUNDS: LogicalRect = LogicalRect::new(24.0, 226.0, 372.0, 112.0);
const PICTURE_BOUNDS: LogicalRect = LogicalRect::new(36.0, 238.0, 140.0, 88.0);
const PICTURE_SUN_BOUNDS: LogicalRect = LogicalRect::new(148.0, 246.0, 18.0, 18.0);
const PICTURE_MEADOW_BOUNDS: LogicalRect = LogicalRect::new(36.0, 304.0, 140.0, 22.0);
const PICTURE_TEXT_BOUNDS: LogicalRect = LogicalRect::new(36.0, 264.0, 140.0, 32.0);
const PICTURE_HINT_BOUNDS: LogicalRect = LogicalRect::new(190.0, 238.0, 196.0, 88.0);
const ASSISTANT_CARD_BOUNDS: LogicalRect = LogicalRect::new(24.0, 350.0, 372.0, 44.0);
const ASSISTANT_LABEL_BOUNDS: LogicalRect = LogicalRect::new(36.0, 350.0, 116.0, 44.0);
const ASSISTANT_CONTROL_RIGHT_DIP: f32 = 388.0;
const LOCATION_ICON_BOUNDS: LogicalRect = LogicalRect::new(24.0, 423.0, 24.0, 24.0);
const LOCATION_BOUNDS: LogicalRect = LogicalRect::new(60.0, 406.0, 336.0, 58.0);
const BUTTON_BOUNDS: LogicalRect = LogicalRect::new(276.0, 474.0, 120.0, 32.0);
const TITLE_FONT_SIZE_DIP: f32 = 17.0;
const PRACTICE_FONT_SIZE_DIP: f32 = 22.0;
const TEXT_FONT_SIZE_DIP: f32 = 13.0;
const CARD_CORNER_RADIUS_DIP: f32 = 8.0;
const BUTTON_CORNER_RADIUS_DIP: f32 = 6.0;
const CARRIAGE_RETURN: usize = 0x0D;
const EDIT_CLASS_NAME: PCWSTR = w!("EDIT");
const STATIC_CLASS_NAME: PCWSTR = w!("STATIC");
/// `SS_ICON`: the control draws an icon.
const ICON_CONTROL_STYLE: WINDOW_STYLE = WINDOW_STYLE(0x3);
const PRACTICE_CONTROL_STYLE: WINDOW_STYLE = WINDOW_STYLE((ES_CENTER | ES_READONLY) as u32);
const WELCOME_WINDOW_STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_CLIPCHILDREN.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WelcomeCommand {
    SelectAssistant(AiAssistant),
    Close,
}

struct IconControl {
    control: HWND,
    bounds: LogicalRect,
    icon: Option<HICON>,
}

pub struct WelcomeWindow {
    window: HWND,
    practice_control: HWND,
    practice_font: Option<HFONT>,
    /// Background of the control that was painted last.
    control_brush: Option<HBRUSH>,
    icon_controls: [IconControl; 2],
    painter: WindowPainter,
    factories: DrawingFactories,
    store: Rc<SettingsStore>,
    hovered_command: Option<WelcomeCommand>,
    has_practiced: bool,
    has_read_screen_text: bool,
}

impl WelcomeWindow {
    pub fn open(
        position_hint: PhysicalPoint,
        factories: DrawingFactories,
        store: Rc<SettingsStore>,
    ) -> Result<HWND> {
        unsafe {
            let window = create_native_window()?;
            let practice_control =
                create_control(window, EDIT_CLASS_NAME, PRACTICE_TEXT, PRACTICE_CONTROL_STYLE)?;
            let _ = SetWindowSubclass(practice_control, Some(practice_control_procedure), 0, 0);
            let create_icon_control = |bounds| {
                create_control(window, STATIC_CLASS_NAME, PCWSTR::null(), ICON_CONTROL_STYLE).map(
                    |control| IconControl {
                        control,
                        bounds,
                        icon: None,
                    },
                )
            };
            let mut welcome_window = Self {
                window,
                practice_control,
                practice_font: None,
                control_brush: None,
                icon_controls: [
                    create_icon_control(HEADER_ICON_BOUNDS)?,
                    create_icon_control(LOCATION_ICON_BOUNDS)?,
                ],
                painter: WindowPainter::new(window),
                factories,
                store,
                hovered_command: None,
                has_practiced: false,
                has_read_screen_text: false,
            };
            center_on_monitor(window, position_hint, || {
                outer_size_px(window, WELCOME_WINDOW_STYLE, WINDOW_WIDTH_DIP, WINDOW_HEIGHT_DIP)
            });
            welcome_window.place_controls();
            welcome_window.apply_title_bar_theme();

            let state = Box::new(RefCell::new(welcome_window));
            SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(state) as isize);
            let _ = ShowWindow(window, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(window);
            Ok(window)
        }
    }

    /// Whether a gesture that ended at `point` can have selected the practice text.
    /// Moving the window by its title bar cannot, and neither can the picture, which
    /// needs the shortcut, or a double-click on the choices below it.
    pub fn is_practice_gesture(
        welcome_window: HWND,
        source_window: HWND,
        point: PhysicalPoint,
    ) -> bool {
        let mut client_point = POINT {
            x: point.x,
            y: point.y,
        };
        let is_inside_window = unsafe {
            GetAncestor(source_window, GA_ROOT) == welcome_window
                && ScreenToClient(welcome_window, &mut client_point).as_bool()
        };
        let (width, height) = client_size_px(welcome_window);
        let logical_point = to_logical_point(welcome_window, client_point.x, client_point.y);
        is_inside_window
            && (0..width).contains(&client_point.x)
            && (0..height).contains(&client_point.y)
            && !PICTURE_CARD_BOUNDS.contains(logical_point)
            && !ASSISTANT_CARD_BOUNDS.contains(logical_point)
    }

    fn ui_text(&self) -> &'static UiText {
        resolve_ui_text(self.store.current().language)
    }

    fn theme_colors(&self) -> ThemeColors {
        let settings = self.store.current();
        resolve_theme_colors(settings.theme, settings.accent)
    }

    fn apply_title_bar_theme(&self) {
        apply_title_bar_theme(self.window, is_dark_theme_active(self.store.current().theme));
    }

    /// Positions, icons, and font all depend on the DPI.
    fn place_controls(&mut self) {
        let scale = window_dpi_scale(self.window);
        let place = |control, bounds: LogicalRect| unsafe {
            let _ = SetWindowPos(
                control,
                None,
                scale.logical_to_physical_length(bounds.x),
                scale.logical_to_physical_length(bounds.y),
                scale.logical_to_physical_length(bounds.width),
                scale.logical_to_physical_length(bounds.height),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        };
        for slot in &mut self.icon_controls {
            let size_px = scale.logical_to_physical_length(slot.bounds.width);
            let previous = std::mem::replace(&mut slot.icon, load_application_icon_at(size_px));
            if let Some(icon) = slot.icon {
                let icon_parameter = WPARAM(icon.0 as usize);
                unsafe {
                    SendMessageW(slot.control, STM_SETICON, Some(icon_parameter), None);
                }
            }
            destroy_icon(previous);
            place(slot.control, slot.bounds);
        }

        let previous = self
            .practice_font
            .replace(create_font(scale.logical_to_physical_length(PRACTICE_FONT_SIZE_DIP)));
        if let Some(font) = self.practice_font {
            let font_parameter = WPARAM(font.0 as usize);
            unsafe {
                SendMessageW(self.practice_control, WM_SETFONT, Some(font_parameter), None);
            }
        }
        delete_graphics_object(previous);
        place(self.practice_control, PRACTICE_BOUNDS);
    }

    fn command_at(&self, lparam: LPARAM) -> Option<WelcomeCommand> {
        let x = i32::from(lparam.0 as u16 as i16);
        let y = i32::from((lparam.0 >> 16) as u16 as i16);
        let point = to_logical_point(self.window, x, y);
        if BUTTON_BOUNDS.contains(point) {
            return Some(WelcomeCommand::Close);
        }
        assistant_choices()
            .find(|(_, bounds)| bounds.contains(point))
            .map(|(assistant, _)| WelcomeCommand::SelectAssistant(assistant))
    }

    fn set_hovered_command(&mut self, command: Option<WelcomeCommand>) {
        if command != self.hovered_command {
            self.hovered_command = command;
            request_redraw(self.window);
        }
    }

    fn on_mouse_moved(&mut self, lparam: LPARAM) {
        self.set_hovered_command(self.command_at(lparam));
        let mut track_request = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: self.window,
            dwHoverTime: 0,
        };
        unsafe {
            let _ = TrackMouseEvent(&mut track_request);
        }
    }

    /// Colors the controls like the surface they sit on.
    fn control_background(&mut self, device_context: HDC, control: HWND) -> LRESULT {
        let colors = self.theme_colors();
        let background = if control == self.practice_control {
            colors.card_background
        } else {
            colors.window_background
        };
        // Not `DC_BRUSH`: icons are painted through another device context, where
        // that brush is white.
        let brush = unsafe {
            SetTextColor(device_context, to_color_reference(colors.primary_text));
            SetBkColor(device_context, to_color_reference(background));
            CreateSolidBrush(to_color_reference(background))
        };
        delete_graphics_object(self.control_brush.replace(brush));
        LRESULT(brush.0 as isize)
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
            WM_CTLCOLORSTATIC => {
                let device_context = HDC(wparam.0 as *mut _);
                return Some(self.control_background(device_context, HWND(lparam.0 as *mut _)));
            }
            WM_SETFOCUS => unsafe {
                let _ = SetFocus(Some(self.practice_control));
            },
            WM_MOUSEMOVE => self.on_mouse_moved(lparam),
            WM_MOUSELEAVE => self.set_hovered_command(None),
            WM_LBUTTONUP => match self.command_at(lparam) {
                Some(WelcomeCommand::SelectAssistant(assistant)) => {
                    self.store.update(|settings| settings.assistant = assistant);
                    request_redraw(self.window);
                }
                Some(WelcomeCommand::Close) => request_close(self.window),
                None => {}
            },
            WM_APP_PRACTICE_SUCCEEDED => {
                self.has_practiced = true;
                request_redraw(self.window);
            }
            WM_APP_SCREEN_TEXT_PRACTICE_SUCCEEDED => {
                self.has_read_screen_text = true;
                request_redraw(self.window);
            }
            WM_DPICHANGED if lparam.0 != 0 => {
                apply_suggested_bounds(self.window, unsafe { &*(lparam.0 as *const RECT) });
                self.place_controls();
                request_redraw(self.window);
            }
            // The settings may have changed while another window was active.
            WM_SETTINGCHANGE | WM_ACTIVATE => {
                self.apply_title_bar_theme();
                request_redraw(self.window);
                request_redraw(self.practice_control);
                for slot in &self.icon_controls {
                    request_redraw(slot.control);
                }
                return None;
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn paint(&mut self) {
        let text = self.ui_text();
        let colors = self.theme_colors();
        let (hint, hint_color) = if self.has_practiced {
            (text.welcome_practice_done, colors.primary_text)
        } else {
            (text.welcome_practice_hint, colors.secondary_text)
        };
        let (picture_hint, picture_hint_color) = if self.has_read_screen_text {
            (text.welcome_screen_text_done.to_string(), colors.primary_text)
        } else {
            let shortcut = self.store.current().screen_text_shortcut;
            (screen_text_hint(text, shortcut), colors.secondary_text)
        };
        let selected_assistant = self.store.current().assistant;
        let hovered_command = self.hovered_command;
        self.painter
            .paint(&self.factories, 0.0, colors.window_background, |canvas| {
                canvas.draw_text(
                    text.welcome_title,
                    TITLE_BOUNDS,
                    TITLE_FONT_SIZE_DIP,
                    true,
                    colors.primary_text,
                    TextAlignment::Leading,
                );
                canvas.draw_text(
                    text.welcome_subtitle,
                    SUBTITLE_BOUNDS,
                    TEXT_FONT_SIZE_DIP,
                    false,
                    colors.secondary_text,
                    TextAlignment::Leading,
                );
                canvas.fill_rounded_rectangle(
                    CARD_BOUNDS,
                    CARD_CORNER_RADIUS_DIP,
                    colors.card_background,
                );
                canvas.draw_text(
                    hint,
                    HINT_BOUNDS,
                    TEXT_FONT_SIZE_DIP,
                    false,
                    hint_color,
                    TextAlignment::Center,
                );
                canvas.fill_rounded_rectangle(
                    PICTURE_CARD_BOUNDS,
                    CARD_CORNER_RADIUS_DIP,
                    colors.card_background,
                );
                draw_picture(canvas);
                canvas.draw_wrapped_text(
                    &picture_hint,
                    PICTURE_HINT_BOUNDS,
                    TEXT_FONT_SIZE_DIP,
                    picture_hint_color,
                );
                canvas.fill_rounded_rectangle(
                    ASSISTANT_CARD_BOUNDS,
                    CARD_CORNER_RADIUS_DIP,
                    colors.card_background,
                );
                canvas.draw_text(
                    text.settings_assistant,
                    ASSISTANT_LABEL_BOUNDS,
                    TEXT_FONT_SIZE_DIP,
                    false,
                    colors.primary_text,
                    TextAlignment::Leading,
                );
                draw_control_box(canvas, assistant_control_bounds(), false, &colors);
                for (assistant, bounds) in assistant_choices() {
                    draw_segment(
                        canvas,
                        bounds,
                        assistant.display_name(),
                        TEXT_FONT_SIZE_DIP,
                        assistant == selected_assistant,
                        hovered_command == Some(WelcomeCommand::SelectAssistant(assistant)),
                        &colors,
                    );
                }
                canvas.draw_wrapped_text(
                    text.welcome_location,
                    LOCATION_BOUNDS,
                    TEXT_FONT_SIZE_DIP,
                    colors.primary_text,
                );
                canvas.fill_rounded_rectangle(
                    BUTTON_BOUNDS,
                    BUTTON_CORNER_RADIUS_DIP,
                    colors.accent,
                );
                if hovered_command == Some(WelcomeCommand::Close) {
                    canvas.fill_rounded_rectangle(
                        BUTTON_BOUNDS,
                        BUTTON_CORNER_RADIUS_DIP,
                        colors.hover_background,
                    );
                }
                canvas.draw_text(
                    text.welcome_close,
                    BUTTON_BOUNDS,
                    TEXT_FONT_SIZE_DIP,
                    false,
                    colors.text_on_accent,
                    TextAlignment::Center,
                );
            });
    }
}

impl Drop for WelcomeWindow {
    fn drop(&mut self) {
        delete_graphics_object(self.practice_font.take());
        delete_graphics_object(self.control_brush.take());
        for slot in &mut self.icon_controls {
            destroy_icon(slot.icon.take());
        }
    }
}

/// The client position in the units of the layout.
fn to_logical_point(window: HWND, x_px: i32, y_px: i32) -> LogicalPoint {
    let scale = window_dpi_scale(window);
    LogicalPoint::new(
        scale.physical_to_logical_length(x_px),
        scale.physical_to_logical_length(y_px),
    )
}

fn assistant_control_bounds() -> LogicalRect {
    control_bounds(ASSISTANT_CARD_BOUNDS, ASSISTANT_CONTROL_RIGHT_DIP)
}

fn assistant_choices() -> impl Iterator<Item = (AiAssistant, LogicalRect)> {
    let places: [LogicalRect; AiAssistant::ALL.len()] =
        split_evenly(choice_area(assistant_control_bounds()));
    AiAssistant::ALL.into_iter().zip(places)
}

fn screen_text_hint(text: &UiText, shortcut: KeyboardShortcut) -> String {
    text.welcome_screen_text_hint
        .replace(SHORTCUT_PLACEHOLDER, &shortcut.to_string())
}

/// Text that cannot be selected, in front of a small landscape.
fn draw_picture(canvas: &Direct2dCanvas<'_>) {
    canvas.fill_rounded_rectangle(PICTURE_BOUNDS, BUTTON_CORNER_RADIUS_DIP, PICTURE_SKY);
    let sun_radius = PICTURE_SUN_BOUNDS.width * 0.5;
    canvas.fill_rounded_rectangle(PICTURE_SUN_BOUNDS, sun_radius, PICTURE_SUN);
    canvas.fill_rounded_rectangle(PICTURE_MEADOW_BOUNDS, BUTTON_CORNER_RADIUS_DIP, PICTURE_MEADOW);
    canvas.draw_text(
        PICTURE_PRACTICE_TEXT,
        PICTURE_TEXT_BOUNDS,
        PRACTICE_FONT_SIZE_DIP,
        true,
        PICTURE_TEXT,
        TextAlignment::Center,
    );
}

fn create_native_window() -> Result<HWND> {
    unsafe {
        let module_instance = GetModuleHandleW(None)?;
        let window_class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(welcome_window_procedure),
            hInstance: module_instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: load_application_icon(true)?,
            hIconSm: load_application_icon(false)?,
            lpszClassName: WELCOME_WINDOW_CLASS_NAME,
            ..Default::default()
        };
        RegisterClassExW(&window_class);
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            WELCOME_WINDOW_CLASS_NAME,
            OVERLAY_WINDOW_TITLE,
            WELCOME_WINDOW_STYLE,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(module_instance.into()),
            None,
        )
    }
}

fn create_control(
    parent: HWND,
    class_name: PCWSTR,
    text: PCWSTR,
    style: WINDOW_STYLE,
) -> Result<HWND> {
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class_name,
            text,
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            1,
            1,
            Some(parent),
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )
    }
}

fn create_font(height_px: i32) -> HFONT {
    unsafe {
        CreateFontW(
            // Negative heights exclude the internal leading, as DirectWrite sizes do.
            -height_px,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            UI_TEXT_FONT_FAMILY,
        )
    }
}

fn delete_graphics_object(object: Option<impl Into<HGDIOBJ>>) {
    if let Some(object) = object {
        unsafe {
            let _ = DeleteObject(object.into());
        }
    }
}

fn destroy_icon(icon: Option<HICON>) {
    if let Some(icon) = icon {
        unsafe {
            let _ = DestroyIcon(icon);
        }
    }
}

/// Posted, because closing destroys the window that is handling a message.
fn request_close(window: HWND) {
    unsafe {
        let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

unsafe extern "system" fn practice_control_procedure(
    control: HWND,
    message_id: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass_id: usize,
    _reference_data: usize,
) -> LRESULT {
    unsafe {
        match message_id {
            WM_KEYDOWN if VIRTUAL_KEY(wparam.0 as u16) == VK_RETURN => {
                request_close(GetAncestor(control, GA_ROOT));
                LRESULT(0)
            }
            // The control would beep.
            WM_CHAR if wparam.0 == CARRIAGE_RETURN => LRESULT(0),
            WM_SETFOCUS => {
                let result = DefSubclassProc(control, message_id, wparam, lparam);
                // Nothing can be typed here.
                let _ = HideCaret(Some(control));
                result
            }
            _ => DefSubclassProc(control, message_id, wparam, lparam),
        }
    }
}

unsafe extern "system" fn welcome_window_procedure(
    window: HWND,
    message_id: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        let state = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut RefCell<WelcomeWindow>;
        if !state.is_null() {
            if message_id == WM_DESTROY {
                SetWindowLongPtrW(window, GWLP_USERDATA, 0);
                let welcome_window = Box::from_raw(state).into_inner();
                welcome_window
                    .store
                    .update(|settings| settings.is_welcome_completed = true);
                return LRESULT(0);
            }
            if let Ok(mut welcome_window) = (*state).try_borrow_mut()
                && let Some(result) = welcome_window.handle_message(message_id, wparam, lparam)
            {
                return result;
            }
        }
        DefWindowProcW(window, message_id, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::localization::ui_language::UiLanguage;
    use crate::rendering::direct2d_canvas::{
        measure_single_line_text_width_dip, measure_wrapped_text_height_dip,
    };

    #[test]
    fn every_hint_names_the_shortcut() {
        let shortcut = KeyboardShortcut::default();
        for language in UiLanguage::ALL {
            let hint = screen_text_hint(language.text(), shortcut);
            assert!(hint.contains(&shortcut.to_string()), "{language:?}: {hint}");
        }
    }

    /// Collects every overflow, so one run shows all translations to shorten.
    #[test]
    fn every_translation_fits_its_place() {
        let factories = DrawingFactories::create().expect("drawing factories");
        let mut overflows = Vec::new();
        let longest_shortcut =
            KeyboardShortcut::parse("Win + Ctrl + Alt + Shift + F12").expect("a shortcut");
        for language in UiLanguage::ALL {
            let text = language.text();
            factories.set_text_locale(text.locale_name);
            for (label, bounds, font_size, is_bold) in [
                (text.welcome_title, TITLE_BOUNDS, TITLE_FONT_SIZE_DIP, true),
                (text.welcome_subtitle, SUBTITLE_BOUNDS, TEXT_FONT_SIZE_DIP, false),
                (text.welcome_practice_hint, HINT_BOUNDS, TEXT_FONT_SIZE_DIP, false),
                (text.welcome_practice_done, HINT_BOUNDS, TEXT_FONT_SIZE_DIP, false),
                (text.settings_assistant, ASSISTANT_LABEL_BOUNDS, TEXT_FONT_SIZE_DIP, false),
                (text.welcome_close, BUTTON_BOUNDS, TEXT_FONT_SIZE_DIP, false),
            ] {
                let width =
                    measure_single_line_text_width_dip(&factories, label, font_size, is_bold);
                if width > bounds.width {
                    overflows.push(format!("{language:?}: {label:?} {width} > {}", bounds.width));
                }
            }
            for (label, bounds) in [
                (text.welcome_location.to_string(), LOCATION_BOUNDS),
                (screen_text_hint(text, longest_shortcut), PICTURE_HINT_BOUNDS),
                (text.welcome_screen_text_done.to_string(), PICTURE_HINT_BOUNDS),
            ] {
                let height = measure_wrapped_text_height_dip(
                    &factories,
                    &label,
                    TEXT_FONT_SIZE_DIP,
                    bounds.width,
                );
                if height > bounds.height {
                    overflows.push(format!("{language:?}: {label:?} {height} > {}", bounds.height));
                }
            }
        }
        assert!(overflows.is_empty(), "{}", overflows.join("\n"));
    }
}
