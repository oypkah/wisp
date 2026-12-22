//! The settings window: a fixed-size window drawn with the same tools as the pill.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES, ID2D1HwndRenderTarget,
};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{ClientToScreen, InvalidateRect, ValidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Controls::Dialogs::{
    CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW, GetOpenFileNameW, OFN_FILEMUSTEXIST,
    OFN_NOCHANGEDIR, OPENFILENAMEW,
};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
    VIRTUAL_KEY, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GWLP_USERDATA, GetClientRect, GetWindowLongPtrW, IDC_ARROW,
    IDC_SIZENS, IsWindow, LoadCursorW, PostMessageW, RegisterClassExW, SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOZORDER, SetCursor, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
    SetWindowTextW, ShowWindow, TPM_TOPALIGN,
    WHEEL_DELTA, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CAPTURECHANGED, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_SETTINGCHANGE, WNDCLASSEXW,
    WS_CAPTION, WS_MINIMIZEBOX, WS_SYSMENU,
};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, Result};

use crate::actions::action_registry::ActionRegistry;
use crate::constants::layout_metrics::STANDARD_WINDOWS_DPI;
use crate::constants::theme_palette::{
    GLYPH_ADD, GLYPH_CHEVRON_DOWN, GLYPH_REMOVE, RgbaColor, ThemeColors,
};
use crate::constants::window_identifiers::{SETTINGS_WINDOW_CLASS_NAME, WM_APP_LANGUAGE_CHANGED};
use crate::domain::geometry::{DpiScale, LogicalPoint, LogicalRect, PhysicalPoint};
use crate::localization::ui_language::{LanguagePreference, UiLanguage};
use crate::localization::ui_text::UiText;
use crate::platform::application_catalog::list_running_applications;
use crate::platform::application_icon::load_application_icon;
use crate::platform::display_environment::query_monitor_at_point;
use crate::platform::popup_menu::{MenuEntry, show_popup_menu};
use crate::platform::startup_registration::{set_starts_with_windows, starts_with_windows};
use crate::platform::system_theme::{
    accent_shade_for_theme, is_dark_theme_active, resolve_theme_colors,
};
use crate::platform::user_locale::resolve_ui_text;
use crate::rendering::direct2d_canvas::{Direct2dCanvas, TextAlignment};
use crate::rendering::graphics_device::DrawingFactories;
use crate::settings::settings_layout::{
    ElementVisual, SettingsCommand, SettingsElement, SettingsLayout, WINDOW_WIDTH_DIP,
};
use crate::settings::settings_store::SettingsStore;
use crate::settings::user_settings::AccentPreference;

const TITLE_FONT_SIZE_DIP: f32 = 12.5;
const LABEL_FONT_SIZE_DIP: f32 = 13.5;
const GLYPH_FONT_SIZE_DIP: f32 = 15.0;
const CHEVRON_FONT_SIZE_DIP: f32 = 10.0;
const LABEL_GLYPH_WIDTH_DIP: f32 = 26.0;
const CARD_CORNER_RADIUS_DIP: f32 = 8.0;
const CONTROL_CORNER_RADIUS_DIP: f32 = 6.0;
const TOGGLE_WIDTH_DIP: f32 = 38.0;
const TOGGLE_HEIGHT_DIP: f32 = 20.0;
const TOGGLE_KNOB_INSET_DIP: f32 = 4.0;
const ROW_PADDING_DIP: f32 = 14.0;
const SWATCH_DIAMETER_DIP: f32 = 14.0;
const SWATCH_RING_DIAMETER_DIP: f32 = 20.0;
const SWATCH_RING_WIDTH_DIP: f32 = 1.5;
const GRIP_DOT_SIZE_DIP: f32 = 2.0;
const GRIP_DOT_SPACING_DIP: f32 = 4.0;
const GRIP_COLUMN_COUNT: u8 = 2;
const GRIP_ROW_COUNT: u8 = 3;
/// Smaller movements still count as a click.
const DRAG_THRESHOLD_DIP: f32 = 4.0;
const CUSTOM_COLOR_SLOT_COUNT: usize = 16;
const EMPTY_COLOR_SLOT: COLORREF = COLORREF(0x00FF_FFFF);
const FOCUS_STROKE_WIDTH_DIP: f32 = 2.0;
const SCREEN_MARGIN_PX: i32 = 60;
const WHEEL_STEP_DIP: f32 = 57.0;
const MAXIMUM_LISTED_APPLICATIONS: usize = 30;
const MAXIMUM_PATH_UTF16_LENGTH: usize = 1024;
const SETTINGS_WINDOW_STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);

/// An action row on which the mouse button is held down.
struct PressedAction {
    identifier: &'static str,
    press_y_dip: f32,
    /// The grip only drags, so releasing it in place changes nothing.
    is_on_grip: bool,
    is_dragged: bool,
}

pub struct SettingsWindow {
    window: HWND,
    factories: DrawingFactories,
    render_target: Option<ID2D1HwndRenderTarget>,
    store: Rc<SettingsStore>,
    action_registry: Rc<ActionRegistry>,
    /// Told when the interface language changes.
    notified_window: HWND,
    layout: SettingsLayout,
    scroll_offset_dip: f32,
    hovered_index: Option<usize>,
    /// Set once the keyboard is used, so mouse users never see a focus frame.
    focused_index: Option<usize>,
    pressed_action: Option<PressedAction>,
}

impl SettingsWindow {
    /// Brings `existing` to the front, or creates the window if it was closed.
    pub fn open(
        existing: Option<HWND>,
        position_hint: PhysicalPoint,
        factories: DrawingFactories,
        store: Rc<SettingsStore>,
        action_registry: Rc<ActionRegistry>,
        notified_window: HWND,
    ) -> Result<HWND> {
        unsafe {
            if let Some(window) = existing
                && IsWindow(Some(window)).as_bool()
            {
                let _ = ShowWindow(window, SW_RESTORE);
                let _ = SetForegroundWindow(window);
                return Ok(window);
            }

            let window = Self::create_native_window()?;
            let layout = build_layout(&store, &action_registry);
            let mut settings_window = Self {
                window,
                factories,
                render_target: None,
                store,
                action_registry,
                notified_window,
                layout,
                scroll_offset_dip: 0.0,
                hovered_index: None,
                focused_index: None,
                pressed_action: None,
            };
            settings_window.center_on_monitor(position_hint);
            settings_window.apply_title_bar_theme();
            settings_window.apply_window_title();

            let state = Box::new(RefCell::new(settings_window));
            SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(state) as isize);
            let _ = ShowWindow(window, SW_RESTORE);
            let _ = SetForegroundWindow(window);
            Ok(window)
        }
    }

    fn create_native_window() -> Result<HWND> {
        unsafe {
            let module_instance = GetModuleHandleW(None)?;
            let window_class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(settings_window_procedure),
                hInstance: module_instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hIcon: load_application_icon(true)?,
                hIconSm: load_application_icon(false)?,
                lpszClassName: SETTINGS_WINDOW_CLASS_NAME,
                ..Default::default()
            };
            // Fails harmlessly when the window is opened for a second time.
            RegisterClassExW(&window_class);
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                SETTINGS_WINDOW_CLASS_NAME,
                PCWSTR::null(),
                SETTINGS_WINDOW_STYLE,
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

    fn dpi_scale(&self) -> DpiScale {
        DpiScale::from_dpi(unsafe { GetDpiForWindow(self.window) })
    }

    fn center_on_monitor(&mut self, point: PhysicalPoint) {
        let work_area = query_monitor_at_point(point).work_area;
        unsafe {
            // Moving first makes Windows report the DPI of the right monitor.
            let _ = SetWindowPos(
                self.window,
                None,
                work_area.left,
                work_area.top,
                0,
                0,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            let (width, height) = self.desired_window_size();
            let _ = SetWindowPos(
                self.window,
                None,
                work_area.left + (work_area.width() - width) / 2,
                work_area.top + (work_area.height() - height) / 2,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// Tall enough for all content, or for the screen when that is smaller.
    fn desired_window_size(&self) -> (i32, i32) {
        let scale = self.dpi_scale();
        let mut frame = RECT {
            left: 0,
            top: 0,
            right: scale.logical_to_physical_length(WINDOW_WIDTH_DIP),
            bottom: scale.logical_to_physical_length(self.layout.content_height_dip),
        };
        let dpi = (scale.factor() * STANDARD_WINDOWS_DPI).round() as u32;
        let mut origin = POINT::default();
        unsafe {
            let _ = AdjustWindowRectExForDpi(
                &mut frame,
                SETTINGS_WINDOW_STYLE,
                false,
                WINDOW_EX_STYLE::default(),
                dpi,
            );
            let _ = ClientToScreen(self.window, &mut origin);
        }
        let work_area = query_monitor_at_point(PhysicalPoint::new(origin.x, origin.y)).work_area;
        (
            frame.right - frame.left,
            (frame.bottom - frame.top).min(work_area.height() - SCREEN_MARGIN_PX),
        )
    }

    fn client_size_px(&self) -> (i32, i32) {
        let mut client = RECT::default();
        unsafe {
            let _ = GetClientRect(self.window, &mut client);
        }
        (client.right, client.bottom)
    }

    fn redraw(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.window), None, false);
        }
    }

    fn apply_title_bar_theme(&self) {
        let is_dark = BOOL::from(is_dark_theme_active(self.store.current().theme));
        unsafe {
            let _ = DwmSetWindowAttribute(
                self.window,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&raw const is_dark).cast(),
                size_of::<BOOL>() as u32,
            );
        }
    }

    fn theme_colors(&self) -> ThemeColors {
        let settings = self.store.current();
        resolve_theme_colors(settings.theme, settings.accent)
    }

    fn ui_text(&self) -> &'static UiText {
        resolve_ui_text(self.store.current().language)
    }

    fn apply_window_title(&self) {
        let title = HSTRING::from(self.ui_text().settings_window_title);
        unsafe {
            let _ = SetWindowTextW(self.window, &title);
        }
    }

    fn rebuild_layout(&mut self) {
        self.layout = build_layout(&self.store, &self.action_registry);
        self.hovered_index = None;
        self.focused_index = self
            .focused_index
            .filter(|&index| {
                let element = self.layout.elements.get(index);
                element.is_some_and(|element| element.command.is_some())
            });
        let (width, height) = self.desired_window_size();
        unsafe {
            let _ = SetWindowPos(
                self.window,
                None,
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        self.scroll_to(self.scroll_offset_dip);
        self.redraw();
    }

    fn scroll_to(&mut self, offset_dip: f32) {
        let visible_height = self
            .dpi_scale()
            .physical_to_logical_length(self.client_size_px().1);
        let maximum = (self.layout.content_height_dip - visible_height).max(0.0);
        self.scroll_offset_dip = offset_dip.clamp(0.0, maximum);
        self.redraw();
    }

    fn reveal_focused_element(&mut self) {
        let Some(bounds) = self
            .focused_index
            .map(|index| self.layout.elements[index].bounds)
        else {
            return;
        };
        let visible_height = self
            .dpi_scale()
            .physical_to_logical_length(self.client_size_px().1);
        if bounds.y < self.scroll_offset_dip {
            self.scroll_to(bounds.y);
        } else if bounds.bottom() > self.scroll_offset_dip + visible_height {
            self.scroll_to(bounds.bottom() - visible_height);
        }
    }

    fn content_point(&self, lparam: LPARAM) -> LogicalPoint {
        let scale = self.dpi_scale();
        let x = i32::from(lparam.0 as u16 as i16);
        let y = i32::from((lparam.0 >> 16) as u16 as i16);
        LogicalPoint::new(
            scale.physical_to_logical_length(x),
            scale.physical_to_logical_length(y) + self.scroll_offset_dip,
        )
    }

    fn element_index_at(&self, lparam: LPARAM) -> Option<usize> {
        self.layout.interactive_index_at(self.content_point(lparam))
    }

    fn command_at(&self, index: Option<usize>) -> Option<SettingsCommand> {
        self.layout.elements.get(index?)?.command
    }

    fn move_action(&mut self, identifier: &str, new_position: usize) {
        let mut order = self.layout.listed_actions();
        let Some(position) = order.iter().position(|&listed| listed == identifier) else {
            return;
        };
        if position == new_position || new_position >= order.len() {
            return;
        }
        let moved = order.remove(position);
        order.insert(new_position, moved);
        self.store.update(|settings| {
            settings.action_order = order.into_iter().map(str::to_string).collect();
        });
        self.rebuild_layout();
    }

    /// Keeps the keyboard focus on the moved action.
    fn move_focused_action(&mut self, is_upwards: bool) {
        let focused_command = self.command_at(self.focused_index);
        let Some(SettingsCommand::ToggleAction(identifier)) = focused_command else {
            return;
        };
        let actions = self.layout.listed_actions();
        let Some(position) = actions.iter().position(|&listed| listed == identifier) else {
            return;
        };
        let new_position = if is_upwards { position.checked_sub(1) } else { Some(position + 1) };
        if let Some(new_position) = new_position {
            self.move_action(identifier, new_position);
            let mut elements = self.layout.elements.iter();
            self.focused_index = elements.position(|element| element.command == focused_command);
            self.reveal_focused_element();
        }
    }

    fn on_mouse_pressed(&mut self, lparam: LPARAM) {
        let command = self.command_at(self.element_index_at(lparam));
        if let Some(SettingsCommand::ToggleAction(identifier)) = command {
            let point = self.content_point(lparam);
            self.pressed_action = Some(PressedAction {
                identifier,
                press_y_dip: point.y,
                is_on_grip: self.layout.is_drag_grip_at(point),
                is_dragged: false,
            });
            // Keeps the drag going when the pointer leaves the window.
            unsafe {
                SetCapture(self.window);
            }
        }
    }

    fn on_mouse_released(&mut self, lparam: LPARAM) {
        let pressed_action = self.pressed_action.take();
        if pressed_action.is_some() {
            unsafe {
                let _ = ReleaseCapture();
            }
        }
        if pressed_action.is_some_and(|pressed| pressed.is_dragged || pressed.is_on_grip) {
            self.redraw();
        } else if let Some(index) = self.element_index_at(lparam) {
            self.focused_index = None;
            self.execute(index);
        }
    }

    fn drag_pressed_action(&mut self, lparam: LPARAM) {
        let y_dip = self.content_point(lparam).y;
        let Some(pressed) = &mut self.pressed_action else {
            return;
        };
        if !pressed.is_dragged {
            if (y_dip - pressed.press_y_dip).abs() < DRAG_THRESHOLD_DIP {
                return;
            }
            pressed.is_dragged = true;
            self.focused_index = None;
            unsafe {
                SetCursor(LoadCursorW(None, IDC_SIZENS).ok());
            }
        }
        let identifier = pressed.identifier;
        self.move_action(identifier, self.layout.action_position_at(y_dip));
        self.redraw();
    }

    fn execute(&mut self, index: usize) {
        let Some(command) = self.layout.elements[index].command else {
            return;
        };
        match command {
            SettingsCommand::ToggleStartup => set_starts_with_windows(!starts_with_windows()),
            SettingsCommand::ChooseLanguage => {
                if let Some(language) = self.choose_language(self.layout.elements[index].bounds) {
                    self.store.update(|settings| settings.language = language);
                    self.apply_window_title();
                    self.factories.set_text_locale(self.ui_text().locale_name);
                    unsafe {
                        let _ = PostMessageW(
                            Some(self.notified_window),
                            WM_APP_LANGUAGE_CHANGED,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
            }
            SettingsCommand::SelectTheme(theme) => {
                self.store.update(|settings| settings.theme = theme);
                self.apply_title_bar_theme();
            }
            SettingsCommand::SelectAccent(accent) => {
                self.store.update(|settings| settings.accent = accent);
            }
            SettingsCommand::ChooseCustomAccent => {
                if let Some(color) = self.choose_custom_accent() {
                    let accent = AccentPreference::Fixed(color);
                    self.store.update(|settings| settings.accent = accent);
                }
            }
            SettingsCommand::ToggleAction(identifier) => {
                self.store.update(|settings| settings.toggle_action(identifier));
            }
            SettingsCommand::RemoveApplication(index) => {
                self.store.update(|settings| settings.include_application(index));
            }
            SettingsCommand::AddApplication => {
                if let Some(name) = self.choose_application(self.layout.elements[index].bounds) {
                    self.store.update(|settings| settings.exclude_application(&name));
                }
            }
        }
        self.rebuild_layout();
    }

    fn choose_language(&self, dropdown_bounds: LogicalRect) -> Option<LanguagePreference> {
        let current = self.store.current().language;
        let choices: Vec<LanguagePreference> = std::iter::once(LanguagePreference::System)
            .chain(UiLanguage::ALL.iter().copied().map(LanguagePreference::Fixed))
            .collect();
        let entries: Vec<MenuEntry> = choices
            .iter()
            .map(|&choice| MenuEntry::Choice {
                text: match choice {
                    LanguagePreference::System => self.ui_text().settings_language_system,
                    LanguagePreference::Fixed(language) => language.text().language_name,
                },
                is_selected: choice == current,
            })
            .collect();
        let position = self.screen_position_below(dropdown_bounds);
        let chosen = show_popup_menu(self.window, position, TPM_TOPALIGN, &entries)?;
        choices.get(chosen).copied()
    }

    fn screen_position_below(&self, bounds: LogicalRect) -> PhysicalPoint {
        let scale = self.dpi_scale();
        let mut position = POINT {
            x: scale.logical_to_physical_length(bounds.x),
            y: scale.logical_to_physical_length(bounds.bottom() - self.scroll_offset_dip),
        };
        unsafe {
            let _ = ClientToScreen(self.window, &mut position);
        }
        PhysicalPoint::new(position.x, position.y)
    }

    /// Opens the Windows color dialog, starting from the color in use.
    fn choose_custom_accent(&self) -> Option<RgbaColor> {
        let mut custom_slots = [EMPTY_COLOR_SLOT; CUSTOM_COLOR_SLOT_COUNT];
        let mut dialog = CHOOSECOLORW {
            lStructSize: size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: self.window,
            rgbResult: to_color_reference(match self.store.current().accent {
                AccentPreference::Fixed(color) => color,
                AccentPreference::System => self.theme_colors().accent,
            }),
            lpCustColors: custom_slots.as_mut_ptr(),
            Flags: CC_RGBINIT | CC_FULLOPEN,
            ..Default::default()
        };
        unsafe { ChooseColorW(&mut dialog) }
            .as_bool()
            .then(|| from_color_reference(dialog.rgbResult))
    }

    fn choose_application(&self, button_bounds: LogicalRect) -> Option<String> {
        let mut running = list_running_applications();
        running.retain(|name| !self.store.current().is_application_excluded(name));
        running.truncate(MAXIMUM_LISTED_APPLICATIONS);

        let mut entries: Vec<MenuEntry> =
            running.iter().map(|name| MenuEntry::Item(name)).collect();
        entries.push(MenuEntry::Separator);
        entries.push(MenuEntry::Item(self.ui_text().settings_browse_application));

        let position = self.screen_position_below(button_bounds);
        let chosen = show_popup_menu(self.window, position, TPM_TOPALIGN, &entries)?;
        match running.into_iter().nth(chosen) {
            Some(name) => Some(name),
            None => self.browse_for_application(),
        }
    }

    fn browse_for_application(&self) -> Option<String> {
        let mut path_buffer = [0u16; MAXIMUM_PATH_UTF16_LENGTH];
        let filter = HSTRING::from(self.ui_text().settings_application_file_filter);
        let mut dialog = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: self.window,
            lpstrFilter: PCWSTR(filter.as_ptr()),
            lpstrFile: PWSTR(path_buffer.as_mut_ptr()),
            nMaxFile: path_buffer.len() as u32,
            Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
            ..Default::default()
        };
        if !unsafe { GetOpenFileNameW(&mut dialog) }.as_bool() {
            return None;
        }
        let length = path_buffer.iter().position(|&unit| unit == 0)?;
        let path = String::from_utf16_lossy(&path_buffer[..length]);
        Some(Path::new(&path).file_name()?.to_string_lossy().into_owned())
    }

    fn on_key_pressed(&mut self, key: VIRTUAL_KEY) -> bool {
        match key {
            VK_TAB => {
                let is_backwards = unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0;
                self.focused_index = self.layout.next_focus(self.focused_index, is_backwards);
                self.reveal_focused_element();
                self.redraw();
            }
            VK_SPACE | VK_RETURN => {
                if let Some(index) = self.focused_index {
                    self.execute(index);
                }
            }
            VK_UP | VK_DOWN if unsafe { GetKeyState(i32::from(VK_CONTROL.0)) } < 0 => {
                self.move_focused_action(key == VK_UP);
            }
            // Posted, because closing destroys this very object.
            VK_ESCAPE => unsafe {
                let _ = PostMessageW(Some(self.window), WM_CLOSE, WPARAM(0), LPARAM(0));
            },
            _ => return false,
        }
        true
    }

    fn on_mouse_moved(&mut self, lparam: LPARAM) {
        let hovered_index = self.element_index_at(lparam);
        if hovered_index != self.hovered_index {
            self.hovered_index = hovered_index;
            self.redraw();
        }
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

    fn handle_message(
        &mut self,
        message_id: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Option<LRESULT> {
        match message_id {
            WM_PAINT => self.paint(),
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_MOUSEMOVE => {
                self.on_mouse_moved(lparam);
                self.drag_pressed_action(lparam);
            }
            WM_MOUSELEAVE => {
                self.hovered_index = None;
                self.redraw();
            }
            WM_LBUTTONDOWN => self.on_mouse_pressed(lparam),
            WM_LBUTTONUP => self.on_mouse_released(lparam),
            WM_CAPTURECHANGED => {
                self.pressed_action = None;
                self.redraw();
            }
            WM_MOUSEWHEEL => {
                let wheel_delta = f32::from((wparam.0 >> 16) as u16 as i16);
                let steps = wheel_delta / WHEEL_DELTA as f32;
                self.scroll_to(self.scroll_offset_dip - steps * WHEEL_STEP_DIP);
            }
            WM_KEYDOWN => {
                if !self.on_key_pressed(VIRTUAL_KEY(wparam.0 as u16)) {
                    return None;
                }
            }
            WM_DPICHANGED if lparam.0 != 0 => {
                let suggested = unsafe { &*(lparam.0 as *const RECT) };
                unsafe {
                    let _ = SetWindowPos(
                        self.window,
                        None,
                        suggested.left,
                        suggested.top,
                        suggested.right - suggested.left,
                        suggested.bottom - suggested.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                self.scroll_to(self.scroll_offset_dip);
            }
            WM_SETTINGCHANGE => {
                self.apply_title_bar_theme();
                self.redraw();
                return None;
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn paint(&mut self) {
        if self.draw().is_err() {
            // The graphics device was lost; the next paint starts fresh.
            self.render_target = None;
            self.redraw();
        } else {
            unsafe {
                let _ = ValidateRect(Some(self.window), None);
            }
        }
    }

    fn draw(&mut self) -> Result<()> {
        let (width, height) = self.client_size_px();
        let size = D2D_SIZE_U {
            width: width.max(1) as u32,
            height: height.max(1) as u32,
        };
        let render_target = match &self.render_target {
            Some(render_target) => render_target.clone(),
            None => {
                let render_target = self.create_render_target(size)?;
                self.render_target.insert(render_target).clone()
            }
        };
        unsafe { render_target.Resize(&size)? };

        let colors = self.theme_colors();
        let dragged_action = self
            .pressed_action
            .as_ref()
            .filter(|pressed| pressed.is_dragged)
            .map(|pressed| SettingsCommand::ToggleAction(pressed.identifier));
        Direct2dCanvas::draw_onto_window(
            &render_target,
            &self.factories,
            self.dpi_scale(),
            -self.scroll_offset_dip,
            colors.window_background,
            |canvas| {
                for (index, element) in self.layout.elements.iter().enumerate() {
                    let is_hovered = match dragged_action {
                        Some(_) => element.command == dragged_action,
                        None => self.hovered_index == Some(index),
                    };
                    draw_element(canvas, element, is_hovered, &colors);
                }
                if let Some(index) = self.focused_index {
                    canvas.stroke_rounded_rectangle(
                        self.layout.elements[index].bounds,
                        CONTROL_CORNER_RADIUS_DIP,
                        FOCUS_STROKE_WIDTH_DIP,
                        colors.accent,
                    );
                }
            },
        )
    }

    fn create_render_target(&self, size: D2D_SIZE_U) -> Result<ID2D1HwndRenderTarget> {
        let target_properties = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            // Scaling is applied by the canvas, so one unit is one pixel here.
            dpiX: STANDARD_WINDOWS_DPI,
            dpiY: STANDARD_WINDOWS_DPI,
            ..Default::default()
        };
        let window_properties = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd: self.window,
            pixelSize: size,
            ..Default::default()
        };
        unsafe {
            self.factories
                .direct2d
                .CreateHwndRenderTarget(&target_properties, &window_properties)
        }
    }
}

/// `COLORREF` stores the channels as `0x00BBGGRR`.
fn to_color_reference(color: RgbaColor) -> COLORREF {
    COLORREF(u32::from_le_bytes([color.red, color.green, color.blue, 0]))
}

fn from_color_reference(reference: COLORREF) -> RgbaColor {
    let [red, green, blue, _] = reference.0.to_le_bytes();
    RgbaColor::new(red, green, blue, 0xFF)
}

fn build_layout(store: &SettingsStore, action_registry: &ActionRegistry) -> SettingsLayout {
    let settings = store.current();
    let text = resolve_ui_text(settings.language);
    let actions = action_registry.action_summaries(text, &settings.action_order);
    SettingsLayout::build(&settings, &actions, starts_with_windows(), text)
}

fn draw_element(
    canvas: &Direct2dCanvas<'_>,
    element: &SettingsElement,
    is_hovered: bool,
    colors: &ThemeColors,
) {
    let bounds = element.bounds;
    let text_bounds = text_bounds(&element.visual, bounds);
    let draw_label = |text: &str, bounds, font_size, is_bold, color, alignment| {
        canvas.draw_text(text, bounds, font_size, is_bold, color, alignment);
    };
    match &element.visual {
        ElementVisual::SectionTitle(text) => draw_label(
            text,
            bounds,
            TITLE_FONT_SIZE_DIP,
            true,
            colors.secondary_text,
            TextAlignment::Leading,
        ),
        ElementVisual::Card => {
            canvas.fill_rounded_rectangle(bounds, CARD_CORNER_RADIUS_DIP, colors.card_background);
        }
        ElementVisual::Label { glyph, text } => {
            if let Some(glyph) = glyph {
                let glyph_bounds =
                    LogicalRect::new(bounds.x, bounds.y, GLYPH_FONT_SIZE_DIP, bounds.height);
                canvas.draw_centered_icon(
                    *glyph,
                    glyph_bounds,
                    GLYPH_FONT_SIZE_DIP,
                    colors.primary_text,
                );
            }
            draw_label(
                text,
                text_bounds,
                LABEL_FONT_SIZE_DIP,
                false,
                colors.primary_text,
                TextAlignment::Leading,
            );
        }
        ElementVisual::Hint(text) => draw_label(
            text,
            text_bounds,
            LABEL_FONT_SIZE_DIP,
            false,
            colors.secondary_text,
            TextAlignment::Leading,
        ),
        ElementVisual::Toggle { is_on } => {
            if is_hovered {
                let color = colors.hover_background;
                canvas.fill_rounded_rectangle(bounds, CARD_CORNER_RADIUS_DIP, color);
            }
            draw_toggle(canvas, bounds, *is_on, colors);
        }
        ElementVisual::DragGrip => draw_drag_grip(canvas, bounds, colors.secondary_text),
        ElementVisual::Segment { text, is_selected } => {
            let background = if *is_selected {
                Some(colors.accent)
            } else {
                is_hovered.then_some(colors.hover_background)
            };
            if let Some(background) = background {
                canvas.fill_rounded_rectangle(bounds, CONTROL_CORNER_RADIUS_DIP, background);
            }
            let text_color = if *is_selected {
                colors.text_on_accent
            } else {
                colors.primary_text
            };
            draw_label(
                text,
                bounds,
                LABEL_FONT_SIZE_DIP,
                false,
                text_color,
                TextAlignment::Center,
            );
        }
        ElementVisual::Swatch { color, is_selected } => {
            draw_swatch(canvas, bounds, *color, *is_selected || is_hovered, colors);
        }
        ElementVisual::RemoveButton => {
            if is_hovered {
                let color = colors.hover_background;
                canvas.fill_rounded_rectangle(bounds, CONTROL_CORNER_RADIUS_DIP, color);
            }
            let color = colors.secondary_text;
            canvas.draw_centered_icon(GLYPH_REMOVE, bounds, TITLE_FONT_SIZE_DIP, color);
        }
        ElementVisual::Dropdown(text) => {
            draw_dropdown(canvas, bounds, is_hovered, colors);
            draw_label(
                text,
                text_bounds,
                LABEL_FONT_SIZE_DIP,
                false,
                colors.primary_text,
                TextAlignment::Leading,
            );
        }
        ElementVisual::AddButton(text) => {
            draw_add_button(canvas, bounds, is_hovered, colors);
            draw_label(
                text,
                text_bounds,
                LABEL_FONT_SIZE_DIP,
                false,
                colors.primary_text,
                TextAlignment::Leading,
            );
        }
    }
}

fn draw_drag_grip(canvas: &Direct2dCanvas<'_>, bounds: LogicalRect, color: RgbaColor) {
    let length = |dot_count: u8| {
        f32::from(dot_count - 1) * GRIP_DOT_SPACING_DIP + GRIP_DOT_SIZE_DIP
    };
    let left = bounds.x + (bounds.width - length(GRIP_COLUMN_COUNT)) * 0.5;
    let top = bounds.y + (bounds.height - length(GRIP_ROW_COUNT)) * 0.5;
    for column in 0..GRIP_COLUMN_COUNT {
        for row in 0..GRIP_ROW_COUNT {
            let dot = LogicalRect::new(
                left + f32::from(column) * GRIP_DOT_SPACING_DIP,
                top + f32::from(row) * GRIP_DOT_SPACING_DIP,
                GRIP_DOT_SIZE_DIP,
                GRIP_DOT_SIZE_DIP,
            );
            canvas.fill_rounded_rectangle(dot, GRIP_DOT_SIZE_DIP * 0.5, color);
        }
    }
}

fn draw_swatch(
    canvas: &Direct2dCanvas<'_>,
    bounds: LogicalRect,
    color: Option<RgbaColor>,
    has_ring: bool,
    colors: &ThemeColors,
) {
    if let Some(color) = color {
        // Shown the way it will look in this theme.
        let shade = accent_shade_for_theme(color, colors);
        let circle = centered_square(bounds, SWATCH_DIAMETER_DIP);
        canvas.fill_rounded_rectangle(circle, SWATCH_DIAMETER_DIP * 0.5, shade);
    } else {
        canvas.draw_centered_icon(GLYPH_ADD, bounds, CHEVRON_FONT_SIZE_DIP, colors.primary_text);
    }
    if has_ring {
        let ring = centered_square(bounds, SWATCH_RING_DIAMETER_DIP);
        let radius = SWATCH_RING_DIAMETER_DIP * 0.5;
        canvas.stroke_rounded_rectangle(ring, radius, SWATCH_RING_WIDTH_DIP, colors.primary_text);
    }
}

fn centered_square(bounds: LogicalRect, size: f32) -> LogicalRect {
    LogicalRect::new(
        bounds.x + (bounds.width - size) * 0.5,
        bounds.y + (bounds.height - size) * 0.5,
        size,
        size,
    )
}

fn toggle_track_bounds(row: LogicalRect) -> LogicalRect {
    LogicalRect::new(
        row.right() - ROW_PADDING_DIP - TOGGLE_WIDTH_DIP,
        row.y + (row.height - TOGGLE_HEIGHT_DIP) * 0.5,
        TOGGLE_WIDTH_DIP,
        TOGGLE_HEIGHT_DIP,
    )
}

/// The part of `bounds` left for the text of an element. Labels may still have
/// to share it with the control at the end of their row.
fn text_bounds(visual: &ElementVisual, bounds: LogicalRect) -> LogicalRect {
    let (leading, trailing) = match visual {
        ElementVisual::Label { glyph: Some(_), .. } => (LABEL_GLYPH_WIDTH_DIP, 0.0),
        ElementVisual::Hint(_) => (ROW_PADDING_DIP, ROW_PADDING_DIP),
        ElementVisual::Dropdown(_) => (ROW_PADDING_DIP * 0.75, LABEL_GLYPH_WIDTH_DIP),
        ElementVisual::AddButton(_) => {
            (ROW_PADDING_DIP * 0.5 + LABEL_GLYPH_WIDTH_DIP, ROW_PADDING_DIP * 0.5)
        }
        _ => (0.0, 0.0),
    };
    LogicalRect::new(
        bounds.x + leading,
        bounds.y,
        bounds.width - leading - trailing,
        bounds.height,
    )
}

fn draw_toggle(canvas: &Direct2dCanvas<'_>, row: LogicalRect, is_on: bool, colors: &ThemeColors) {
    let track = toggle_track_bounds(row);
    let radius = TOGGLE_HEIGHT_DIP * 0.5;
    let knob_size = TOGGLE_HEIGHT_DIP - 2.0 * TOGGLE_KNOB_INSET_DIP;
    let mut knob = LogicalRect::new(
        track.x + TOGGLE_KNOB_INSET_DIP,
        track.y + TOGGLE_KNOB_INSET_DIP,
        knob_size,
        knob_size,
    );
    let knob_color = if is_on {
        canvas.fill_rounded_rectangle(track, radius, colors.accent);
        knob.x = track.right() - TOGGLE_KNOB_INSET_DIP - knob_size;
        colors.text_on_accent
    } else {
        canvas.stroke_rounded_rectangle(track, radius, 1.0, colors.toggle_off);
        colors.toggle_off
    };
    canvas.fill_rounded_rectangle(knob, knob_size * 0.5, knob_color);
}

fn draw_button_background(
    canvas: &Direct2dCanvas<'_>,
    bounds: LogicalRect,
    is_hovered: bool,
    colors: &ThemeColors,
) {
    canvas.fill_rounded_rectangle(bounds, CONTROL_CORNER_RADIUS_DIP, colors.card_background);
    if is_hovered {
        canvas.fill_rounded_rectangle(bounds, CONTROL_CORNER_RADIUS_DIP, colors.hover_background);
    }
    canvas.stroke_rounded_rectangle(bounds, CONTROL_CORNER_RADIUS_DIP, 1.0, colors.border);
}

fn draw_dropdown(
    canvas: &Direct2dCanvas<'_>,
    bounds: LogicalRect,
    is_hovered: bool,
    colors: &ThemeColors,
) {
    draw_button_background(canvas, bounds, is_hovered, colors);
    let glyph_bounds = LogicalRect::new(
        bounds.right() - LABEL_GLYPH_WIDTH_DIP,
        bounds.y,
        LABEL_GLYPH_WIDTH_DIP,
        bounds.height,
    );
    canvas.draw_centered_icon(
        GLYPH_CHEVRON_DOWN,
        glyph_bounds,
        CHEVRON_FONT_SIZE_DIP,
        colors.secondary_text,
    );
}

fn draw_add_button(
    canvas: &Direct2dCanvas<'_>,
    bounds: LogicalRect,
    is_hovered: bool,
    colors: &ThemeColors,
) {
    draw_button_background(canvas, bounds, is_hovered, colors);
    let glyph_bounds = LogicalRect::new(
        bounds.x + ROW_PADDING_DIP * 0.5,
        bounds.y,
        LABEL_GLYPH_WIDTH_DIP,
        bounds.height,
    );
    canvas.draw_centered_icon(GLYPH_ADD, glyph_bounds, TITLE_FONT_SIZE_DIP, colors.primary_text);
}

unsafe extern "system" fn settings_window_procedure(
    window: HWND,
    message_id: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        let state = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut RefCell<SettingsWindow>;
        if !state.is_null() {
            if message_id == WM_DESTROY {
                SetWindowLongPtrW(window, GWLP_USERDATA, 0);
                drop(Box::from_raw(state));
                return LRESULT(0);
            }
            // Messages that arrive while a menu or dialog of this window is open
            // find the state borrowed and get the default treatment.
            if let Ok(mut settings_window) = (*state).try_borrow_mut()
                && let Some(result) = settings_window.handle_message(message_id, wparam, lparam)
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
    use crate::rendering::direct2d_canvas::measure_single_line_text_width_dip;
    use crate::settings::user_settings::UserSettings;

    #[test]
    fn color_references_survive_a_round_trip() {
        let color = RgbaColor::new(0x12, 0x34, 0x56, 0xFF);
        assert_eq!(to_color_reference(color), COLORREF(0x0056_3412));
        assert_eq!(from_color_reference(to_color_reference(color)), color);
    }

    fn right_limit(layout: &SettingsLayout, index: usize) -> f32 {
        let element = &layout.elements[index];
        let area = text_bounds(&element.visual, element.bounds);
        if !matches!(element.visual, ElementVisual::Label { .. }) {
            return area.right();
        }
        layout
            .elements
            .iter()
            .filter(|other| other.command.is_some())
            .filter(|other| other.bounds.y < area.bottom() && other.bounds.bottom() > area.y)
            .map(|other| match other.visual {
                ElementVisual::Toggle { .. } => toggle_track_bounds(other.bounds).x,
                _ => other.bounds.x,
            })
            .fold(area.right(), f32::min)
    }

    /// Collects every overflow, so one run shows all translations to shorten.
    #[test]
    fn every_translation_fits_its_place() {
        let factories = DrawingFactories::create().expect("drawing factories");
        let registry = ActionRegistry::with_default_actions();
        let mut overflows = Vec::new();
        for language in UiLanguage::ALL {
            let text = language.text();
            factories.set_text_locale(text.locale_name);
            let actions = registry.action_summaries(text, &[]);
            let layout = SettingsLayout::build(&UserSettings::default(), &actions, false, text);
            for (index, element) in layout.elements.iter().enumerate() {
                let (label, font_size, is_bold) = match &element.visual {
                    ElementVisual::SectionTitle(label) => (*label, TITLE_FONT_SIZE_DIP, true),
                    ElementVisual::Label { text, .. } | ElementVisual::Dropdown(text) => {
                        (text.as_str(), LABEL_FONT_SIZE_DIP, false)
                    }
                    ElementVisual::Hint(label)
                    | ElementVisual::AddButton(label)
                    | ElementVisual::Segment { text: label, .. } => {
                        (*label, LABEL_FONT_SIZE_DIP, false)
                    }
                    _ => continue,
                };
                let area = text_bounds(&element.visual, element.bounds);
                let available = right_limit(&layout, index) - area.x;
                let width =
                    measure_single_line_text_width_dip(&factories, label, font_size, is_bold);
                if width > available {
                    overflows.push(format!("{language:?}: {label:?} {width} > {available}"));
                }
            }
        }
        assert!(overflows.is_empty(), "{}", overflows.join("\n"));
    }
}
