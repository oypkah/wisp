//! Shown until it is closed once, and again after an update with news. In its first
//! step, the user tries both ways to open the bar: one practice text is a real text
//! field, the other is part of a picture, so the real bar opens for both.

use std::cell::RefCell;
use std::rc::Rc;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, HBRUSH, HDC, HFONT, ScreenToClient, SetBkColor, SetTextColor,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY,
    VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyIcon, ES_CENTER, ES_READONLY, GA_ROOT, GWLP_USERDATA,
    GetAncestor, GetWindowLongPtrW, HICON, HideCaret, IDC_ARROW, LoadCursorW, PostMessageW,
    RegisterClassExW, STM_SETICON, SW_HIDE, SW_SHOWNA, SW_SHOWNOACTIVATE, SW_SHOWNORMAL, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, ShowWindow, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_ACTIVATE, WM_CHAR, WM_CLOSE, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED,
    WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETFOCUS, WM_SETFONT,
    WM_SETTINGCHANGE, WNDCLASSEXW, WS_CAPTION, WS_CLIPCHILDREN, WS_SYSMENU,
};
use windows::core::{PCWSTR, Result, w};

use crate::constants::theme_palette::ThemeColors;
use crate::constants::window_identifiers::{
    OVERLAY_WINDOW_TITLE, PRACTICE_TEXT, WELCOME_WINDOW_CLASS_NAME, WM_APP_BEHAVIOR_CHANGED,
    WM_APP_OWN_WINDOW_CLOSED, WM_APP_PRACTICE_SUCCEEDED, WM_APP_SCREEN_TEXT_PRACTICE_SUCCEEDED,
};
use crate::domain::geometry::{LogicalPoint, LogicalRect, PhysicalPoint};
use crate::domain::update_mode::UpdateMode;
use crate::localization::ui_language::UiLanguage;
use crate::platform::application_icon::{load_application_icon, load_application_icon_at};
use crate::platform::child_control::{
    TEXT_FIELD_CLASS_NAME, create_child_control, create_control_font, delete_graphics_object,
    place_child_control,
};
use crate::platform::display_environment::query_cursor_position;
use crate::platform::native_window::{
    apply_suggested_bounds, apply_title_bar_theme, center_on_monitor, client_size_px,
    outer_size_px, request_redraw, to_color_reference, window_dpi_scale,
};
use crate::platform::system_theme::{is_dark_theme_active, resolve_theme_colors};
use crate::platform::user_locale::resolve_ui_language;
use crate::rendering::graphics_device::DrawingFactories;
use crate::rendering::window_painter::WindowPainter;
use crate::settings::settings_store::SettingsStore;
use crate::settings::user_settings::UserSettings;
use crate::welcome::welcome_layout::{
    WINDOW_WIDTH_DIP, WelcomeCommand, WelcomeStep, command_at, controls_of, next_focus,
};
use crate::welcome::welcome_view::{
    HEADER_ICON_BOUNDS, LOCATION_ICON_BOUNDS, PICTURE_CARD_BOUNDS, PRACTICE_BOUNDS,
    PRACTICE_FONT_SIZE_DIP, WelcomeView,
};

const WINDOW_KEYS: [VIRTUAL_KEY; 3] = [VK_RETURN, VK_SPACE, VK_TAB];
const CARRIAGE_RETURN: usize = 0x0D;
const TABULATOR: usize = 0x09;
const STATIC_CLASS_NAME: PCWSTR = w!("STATIC");
/// `SS_ICON`: the control draws an icon.
const ICON_CONTROL_STYLE: WINDOW_STYLE = WINDOW_STYLE(0x3);
const PRACTICE_CONTROL_STYLE: WINDOW_STYLE = WINDOW_STYLE((ES_CENTER | ES_READONLY) as u32);
const WELCOME_WINDOW_STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_CLIPCHILDREN.0);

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
    header_icon: IconControl,
    /// Shows what to look for next to the clock.
    location_icon: IconControl,
    painter: WindowPainter,
    factories: DrawingFactories,
    store: Rc<SettingsStore>,
    /// Learns when the user has changed how Wisp behaves.
    notified_window: HWND,
    view: WelcomeView,
}

impl WelcomeWindow {
    pub fn open(
        first_step: WelcomeStep,
        factories: DrawingFactories,
        store: Rc<SettingsStore>,
        notified_window: HWND,
    ) -> Result<HWND> {
        unsafe {
            let window = create_native_window()?;
            let practice_control =
                create_child_control(window, TEXT_FIELD_CLASS_NAME, PRACTICE_TEXT, PRACTICE_CONTROL_STYLE)?;
            let _ = SetWindowSubclass(practice_control, Some(practice_control_procedure), 0, 0);
            let create_icon_control = |bounds| {
                create_child_control(window, STATIC_CLASS_NAME, PCWSTR::null(), ICON_CONTROL_STYLE).map(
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
                header_icon: create_icon_control(HEADER_ICON_BOUNDS)?,
                location_icon: create_icon_control(LOCATION_ICON_BOUNDS)?,
                painter: WindowPainter::new(window),
                factories,
                store,
                notified_window,
                view: WelcomeView {
                    step: first_step,
                    has_practiced: false,
                    has_read_screen_text: false,
                    hovered_command: None,
                    focused_command: None,
                },
            };
            let height_dip = first_step.window_height_dip();
            center_on_monitor(window, query_cursor_position(), || {
                outer_size_px(window, WELCOME_WINDOW_STYLE, WINDOW_WIDTH_DIP, height_dip)
            });
            welcome_window.place_controls();
            welcome_window.show_controls_of_step();
            welcome_window.apply_title_bar_theme();

            let state = Box::new(RefCell::new(welcome_window));
            SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(state) as isize);
            if first_step == WelcomeStep::News {
                // Can come at any time, so it must not take the keyboard away.
                let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            } else {
                let _ = ShowWindow(window, SW_SHOWNORMAL);
                let _ = SetForegroundWindow(window);
            }
            Ok(window)
        }
    }

    /// Whether a gesture that ended at `point` can have selected the practice text.
    /// Moving the window by its title bar cannot, and neither can the picture, which
    /// needs the shortcut, or a double-click on anything below it.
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
            && logical_point.y < PICTURE_CARD_BOUNDS.y
            && current_step(welcome_window) == Some(WelcomeStep::Practice)
    }

    fn language(&self) -> UiLanguage {
        resolve_ui_language(self.store.current().language)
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
        for slot in [&mut self.header_icon, &mut self.location_icon] {
            let size_px = scale.logical_to_physical_length(slot.bounds.width);
            let previous = std::mem::replace(&mut slot.icon, load_application_icon_at(size_px));
            if let Some(icon) = slot.icon {
                let icon_parameter = WPARAM(icon.0 as usize);
                unsafe {
                    SendMessageW(slot.control, STM_SETICON, Some(icon_parameter), None);
                }
            }
            destroy_icon(previous);
            place_child_control(slot.control, slot.bounds, scale);
        }

        let previous = self
            .practice_font
            .replace(create_control_font(scale.logical_to_physical_length(PRACTICE_FONT_SIZE_DIP)));
        if let Some(font) = self.practice_font {
            let font_parameter = WPARAM(font.0 as usize);
            unsafe {
                SendMessageW(self.practice_control, WM_SETFONT, Some(font_parameter), None);
            }
        }
        delete_graphics_object(previous);
        place_child_control(self.practice_control, PRACTICE_BOUNDS, scale);
    }

    fn show_controls_of_step(&self) {
        let show = |control, is_visible| unsafe {
            let _ = ShowWindow(control, if is_visible { SW_SHOWNA } else { SW_HIDE });
        };
        show(self.practice_control, self.view.step == WelcomeStep::Practice);
        show(self.location_icon.control, self.view.step == WelcomeStep::Buttons);
    }

    fn command_at(&self, lparam: LPARAM) -> Option<WelcomeCommand> {
        let x = i32::from(lparam.0 as u16 as i16);
        let y = i32::from((lparam.0 >> 16) as u16 as i16);
        let point = to_logical_point(self.window, x, y);
        command_at(self.view.step, self.language(), point)
    }

    fn set_hovered_command(&mut self, command: Option<WelcomeCommand>) {
        if command != self.view.hovered_command {
            self.view.hovered_command = command;
            request_redraw(self.window);
        }
    }

    fn go_to(&mut self, step: Option<WelcomeStep>) {
        let Some(step) = step else {
            request_close(self.window);
            return;
        };
        self.view.step = step;
        self.view.hovered_command = None;
        let has_focused_control = controls_of(step, self.language())
            .iter()
            .any(|(command, _)| Some(*command) == self.view.focused_command);
        if !has_focused_control {
            self.view.focused_command = None;
        }
        self.show_controls_of_step();
        self.focus_practice_text();
    }

    /// Elsewhere, the window itself receives the keys.
    fn focus_practice_text(&self) {
        let is_practicing = self.view.step == WelcomeStep::Practice;
        let receiver = if is_practicing { self.practice_control } else { self.window };
        unsafe {
            if GetFocus() != receiver {
                let _ = SetFocus(Some(receiver));
            }
        }
    }

    fn execute(&mut self, command: WelcomeCommand) {
        match command {
            WelcomeCommand::ToggleCopyOnSelection => self.change_behavior(|settings| {
                settings.copies_selection = !settings.copies_selection;
            }),
            WelcomeCommand::SelectPasteButton(button) => {
                self.change_behavior(|settings| settings.paste_button = button);
            }
            WelcomeCommand::SelectCalculationPlacement(placement) => {
                self.store.update(|settings| settings.calculation_placement = placement);
            }
            WelcomeCommand::ToggleAutomaticUpdates => self.change_behavior(|settings| {
                let was_automatic = settings.updates == UpdateMode::Automatic;
                settings.updates = UpdateMode::with_automatic_installation(!was_automatic);
            }),
            WelcomeCommand::SelectAssistant(assistant) => {
                self.store.update(|settings| settings.assistant = assistant);
            }
            WelcomeCommand::ToggleSite(site) => {
                self.store.update(|settings| settings.toggle_site_button(site));
            }
            WelcomeCommand::GoBack => self.go_to(self.view.step.previous()),
            WelcomeCommand::Continue => self.go_to(self.view.step.next()),
        }
        request_redraw(self.window);
    }

    fn change_behavior(&self, change: impl FnOnce(&mut UserSettings)) {
        self.store.update(change);
        self.notify_application(WM_APP_BEHAVIOR_CHANGED);
    }

    fn notify_application(&self, message_id: u32) {
        unsafe {
            let _ = PostMessageW(Some(self.notified_window), message_id, WPARAM(0), LPARAM(0));
        }
    }

    fn on_key_pressed(&mut self, key: VIRTUAL_KEY) -> bool {
        match (key, self.view.focused_command) {
            (VK_TAB, focused) => {
                let is_backwards = unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0;
                let next = next_focus(self.view.step, self.language(), focused, is_backwards);
                self.view.focused_command = Some(next);
                request_redraw(self.window);
            }
            (VK_RETURN, focused) => self.execute(focused.unwrap_or(WelcomeCommand::Continue)),
            (VK_SPACE, Some(focused)) => self.execute(focused),
            _ => return false,
        }
        true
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
            WM_SETFOCUS => self.focus_practice_text(),
            WM_KEYDOWN => {
                if !self.on_key_pressed(VIRTUAL_KEY(wparam.0 as u16)) {
                    return None;
                }
            }
            WM_MOUSEMOVE => self.on_mouse_moved(lparam),
            WM_MOUSELEAVE => self.set_hovered_command(None),
            WM_LBUTTONUP => {
                if let Some(command) = self.command_at(lparam) {
                    self.view.focused_command = None;
                    self.execute(command);
                }
            }
            WM_APP_PRACTICE_SUCCEEDED => {
                self.view.has_practiced = true;
                request_redraw(self.window);
            }
            WM_APP_SCREEN_TEXT_PRACTICE_SUCCEEDED => {
                self.view.has_read_screen_text = true;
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
                for slot in [&self.header_icon, &self.location_icon] {
                    request_redraw(slot.control);
                }
                return None;
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn paint(&mut self) {
        let colors = self.theme_colors();
        let language = self.language();
        let settings = self.store.current();
        self.painter.paint(&self.factories, colors.window_background, |canvas| {
            self.view.draw(canvas, &settings, language, &colors);
        });
    }
}

impl Drop for WelcomeWindow {
    fn drop(&mut self) {
        delete_graphics_object(self.practice_font.take());
        delete_graphics_object(self.control_brush.take());
        for slot in [&mut self.header_icon, &mut self.location_icon] {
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

fn destroy_icon(icon: Option<HICON>) {
    if let Some(icon) = icon {
        unsafe {
            let _ = DestroyIcon(icon);
        }
    }
}

/// `None` while the window is handling a message.
fn current_step(welcome_window: HWND) -> Option<WelcomeStep> {
    unsafe {
        let state = GetWindowLongPtrW(welcome_window, GWLP_USERDATA) as *const RefCell<WelcomeWindow>;
        Some(state.as_ref()?.try_borrow().ok()?.view.step)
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
            // The window operates its controls. Its answer can hide this one.
            WM_KEYDOWN if WINDOW_KEYS.contains(&VIRTUAL_KEY(wparam.0 as u16)) => {
                let window = GetAncestor(control, GA_ROOT);
                let _ = PostMessageW(Some(window), WM_KEYDOWN, wparam, lparam);
                LRESULT(0)
            }
            // The control would beep.
            WM_CHAR if [CARRIAGE_RETURN, TABULATOR].contains(&wparam.0) => LRESULT(0),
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
                welcome_window.store.update(UserSettings::complete_welcome);
                welcome_window.notify_application(WM_APP_OWN_WINDOW_CLOSED);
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
