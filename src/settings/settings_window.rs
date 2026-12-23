//! The settings window: a fixed-size window drawn with the same tools as the pill.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Controls::Dialogs::{
    CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW, GetOpenFileNameW, OFN_FILEMUSTEXIST,
    OFN_NOCHANGEDIR, OPENFILENAMEW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
    VIRTUAL_KEY, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GWLP_USERDATA, GetLastActivePopup, GetWindowLongPtrW,
    IsWindow, PostMessageW, RegisterClassExW, SW_RESTORE, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, WHEEL_DELTA, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_ACTIVATE, WM_CAPTURECHANGED, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_HOTKEY,
    WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT,
    WM_SETTINGCHANGE, WNDCLASSEXW,
    WS_CAPTION, WS_MINIMIZEBOX, WS_SYSMENU,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, Result};

use crate::actions::action_registry::ActionRegistry;
use crate::constants::theme_palette::{
    GLYPH_ADD, GLYPH_CHEVRON_DOWN, GLYPH_EDIT, GLYPH_OPEN_EXTERNAL, GLYPH_REMOVE, RgbaColor,
    ThemeColors,
};
use crate::constants::window_identifiers::{
    SETTINGS_WINDOW_CLASS_NAME, WM_APP_KEYBOARD_SELECTION_MODE_CHANGED, WM_APP_LANGUAGE_CHANGED,
    WM_APP_UPDATE_STATE_CHANGED,
};
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::currency::Currency;
use crate::domain::geometry::{DpiScale, LogicalPoint, LogicalRect, PhysicalPoint, PhysicalRect};
use crate::domain::keyboard_shortcut::{KeyboardShortcut, ShortcutModifiers};
use crate::domain::web_button::{CustomPage, WebButtonTarget, WebSite};
use crate::localization::ui_language::{LanguagePreference, UiLanguage};
use crate::localization::ui_text::UiText;
use crate::platform::application_catalog::list_running_applications;
use crate::platform::application_icon::load_application_icon;
use crate::platform::display_environment::query_monitor_at_point;
use crate::platform::global_shortcuts::{GlobalShortcuts, pressed_keys};
use crate::platform::language_format::currency_name;
use crate::platform::mouse_cursor::{MouseCursor, show_mouse_cursor};
use crate::platform::native_window::{
    apply_suggested_bounds, apply_title_bar_theme, center_on_monitor, client_size_px,
    from_color_reference, outer_size_px, request_redraw, to_color_reference, window_dpi_scale,
};
use crate::platform::startup_registration::{set_starts_with_windows, starts_with_windows};
use crate::platform::system_theme::{
    accent_shade_for_theme, is_dark_theme_active, resolve_theme_colors,
};
use crate::platform::user_locale::{
    resolve_ui_language, resolve_ui_text, user_regional_format,
};
use crate::rendering::application_logo::draw_application_logo;
use crate::rendering::direct2d_canvas::{Direct2dCanvas, TextAlignment};
use crate::rendering::form_controls::{
    CONTROL_CORNER_RADIUS_DIP, draw_control_box, draw_segment,
};
use crate::rendering::graphics_device::DrawingFactories;
use crate::rendering::popup_menu::{MenuEntry, MenuStyle, show_popup_menu};
use crate::rendering::scroll_bar::{SCROLL_STRIP_WIDTH_DIP, ScrollBar};
use crate::rendering::window_painter::WindowPainter;
use crate::settings::button_editor::{ButtonEditorStyle, edit_custom_page};
use crate::settings::settings_layout::{
    ElementVisual, LABEL_GLYPH_WIDTH_DIP, SIDEBAR_WIDTH_DIP, SettingsCommand, SettingsLayout,
    ShortcutFieldState, SystemState, WINDOW_HEIGHT_DIP, WINDOW_WIDTH_DIP,
};
use crate::settings::settings_page::SettingsPage;
use crate::settings::settings_store::SettingsStore;
use crate::settings::user_settings::AccentPreference;
use crate::update::updater::Updater;

const PAGE_TITLE_FONT_SIZE_DIP: f32 = 24.0;
const LABEL_FONT_SIZE_DIP: f32 = 13.5;
const HINT_FONT_SIZE_DIP: f32 = 12.0;
const ROW_ICON_FONT_SIZE_DIP: f32 = 12.5;
const GLYPH_FONT_SIZE_DIP: f32 = 15.0;
const CHEVRON_FONT_SIZE_DIP: f32 = 10.0;
const CARD_CORNER_RADIUS_DIP: f32 = 8.0;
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
/// In front of the title of the page that is shown.
const PAGE_MARK_WIDTH_DIP: f32 = 3.0;
const PAGE_MARK_HEIGHT_DIP: f32 = 16.0;
const PAGE_LINK_PADDING_DIP: f32 = 13.0;
/// Kept free around an element that is scrolled into view. More than one row of a
/// list, so a row dragged to the edge of the window keeps moving.
const REVEAL_MARGIN_DIP: f32 = 40.0;
const WHEEL_STEP_DIP: f32 = 57.0;
const MAXIMUM_LISTED_APPLICATIONS: usize = 30;
const MAXIMUM_PATH_UTF16_LENGTH: usize = 1024;
const SETTINGS_WINDOW_STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);

/// An action row on which the mouse button is held down.
struct PressedAction {
    identifier: ActionIdentifier,
    press_y_dip: f32,
    /// The grip only drags, so releasing it in place changes nothing.
    is_on_grip: bool,
    is_dragged: bool,
}

/// What the settings window shares with the rest of the application.
pub struct SettingsWindowServices {
    pub factories: DrawingFactories,
    pub store: Rc<SettingsStore>,
    pub action_registry: Rc<ActionRegistry>,
    pub global_shortcuts: Rc<GlobalShortcuts>,
    pub updater: Rc<Updater>,
    /// Told when a change affects more than this window.
    pub notified_window: HWND,
}

pub struct SettingsWindow {
    window: HWND,
    services: SettingsWindowServices,
    painter: WindowPainter,
    page: SettingsPage,
    layout: SettingsLayout,
    scroll_offset_dip: f32,
    /// Where the scroll bar is held, measured from its upper end.
    held_scroll_bar_at_dip: Option<f32>,
    hovered_index: Option<usize>,
    /// Set once the keyboard is used, so mouse users never see a focus frame.
    focused_index: Option<usize>,
    /// Executed only if the mouse button is also released there. A file dialog
    /// closed with a double click leaves the release to the window below it.
    pressed_command: Option<SettingsCommand>,
    pressed_action: Option<PressedAction>,
    shortcut_field_state: ShortcutFieldState,
}

impl SettingsWindow {
    /// Brings `existing` to the front, or creates the window if it was closed.
    pub fn open(
        existing: Option<HWND>,
        position_hint: PhysicalPoint,
        services: SettingsWindowServices,
    ) -> Result<HWND> {
        unsafe {
            if let Some(window) = existing
                && IsWindow(Some(window)).as_bool()
            {
                let _ = ShowWindow(window, SW_RESTORE);
                // The dialog for a button may be open in front of it.
                let _ = SetForegroundWindow(GetLastActivePopup(window));
                return Ok(window);
            }

            let window = Self::create_native_window()?;
            let page = SettingsPage::General;
            let layout = build_layout(page, &services, ShortcutFieldState::Idle);
            let settings_window = Self {
                window,
                services,
                painter: WindowPainter::new(window),
                page,
                layout,
                scroll_offset_dip: 0.0,
                held_scroll_bar_at_dip: None,
                hovered_index: None,
                focused_index: None,
                pressed_command: None,
                pressed_action: None,
                shortcut_field_state: ShortcutFieldState::Idle,
            };
            center_on_monitor(window, position_hint, || settings_window.desired_window_size());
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
                // No `hCursor`: Windows would restore it on every mouse move, and the
                // hand over the grips would flicker.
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
        window_dpi_scale(self.window)
    }

    /// The usual size, or lower on a small screen.
    fn desired_window_size(&self) -> (i32, i32) {
        let (width, height) = outer_size_px(
            self.window,
            SETTINGS_WINDOW_STYLE,
            WINDOW_WIDTH_DIP,
            WINDOW_HEIGHT_DIP,
        );
        let mut origin = POINT::default();
        unsafe {
            let _ = ClientToScreen(self.window, &mut origin);
        }
        let work_area = query_monitor_at_point(PhysicalPoint::new(origin.x, origin.y)).work_area;
        (width, height.min(work_area.height() - SCREEN_MARGIN_PX))
    }

    fn visible_height_dip(&self) -> f32 {
        self.dpi_scale().physical_to_logical_length(client_size_px(self.window).1)
    }

    fn scroll_bar(&self) -> Option<ScrollBar> {
        ScrollBar::try_new(self.visible_height_dip(), self.layout.content_height_dip)
    }

    fn redraw(&self) {
        request_redraw(self.window);
    }

    fn apply_title_bar_theme(&self) {
        apply_title_bar_theme(self.window, is_dark_theme_active(self.services.store.current().theme));
    }

    fn theme_colors(&self) -> ThemeColors {
        let settings = self.services.store.current();
        resolve_theme_colors(settings.theme, settings.accent)
    }

    fn ui_text(&self) -> &'static UiText {
        resolve_ui_text(self.services.store.current().language)
    }

    fn apply_window_title(&self) {
        let title = HSTRING::from(self.ui_text().settings_window_title);
        unsafe {
            let _ = SetWindowTextW(self.window, &title);
        }
    }

    /// The keyboard focus follows its control, which can move to another place.
    fn rebuild_layout(&mut self) {
        let focused_command = self.command_at(self.focused_index);
        self.layout = build_layout(self.page, &self.services, self.shortcut_field_state);
        self.hovered_index = None;
        self.focused_index = focused_command.and_then(|command| self.layout.index_of(command));
        self.scroll_to(self.scroll_offset_dip);
    }

    fn show_page(&mut self, page: SettingsPage) {
        self.page = page;
        self.scroll_offset_dip = 0.0;
    }

    fn scroll_to(&mut self, offset_dip: f32) {
        let maximum = self.scroll_bar().map_or(0.0, ScrollBar::maximum_offset);
        self.scroll_offset_dip = offset_dip.clamp(0.0, maximum);
        self.redraw();
    }

    fn reveal(&mut self, command: SettingsCommand) {
        let Some(index) = self.layout.index_of(command) else {
            return;
        };
        let element = &self.layout.elements[index];
        if element.is_in_sidebar() {
            return;
        }
        let top = element.bounds.y - REVEAL_MARGIN_DIP;
        let bottom = element.bounds.bottom() + REVEAL_MARGIN_DIP;
        let visible_height = self.visible_height_dip();
        if top < self.scroll_offset_dip {
            self.scroll_to(top);
        } else if bottom > self.scroll_offset_dip + visible_height {
            self.scroll_to(bottom - visible_height);
        }
    }

    fn client_point(&self, lparam: LPARAM) -> LogicalPoint {
        let scale = self.dpi_scale();
        let x = i32::from(lparam.0 as u16 as i16);
        let y = i32::from((lparam.0 >> 16) as u16 as i16);
        LogicalPoint::new(
            scale.physical_to_logical_length(x),
            scale.physical_to_logical_length(y),
        )
    }

    /// Where the pointer is in the layout. The sidebar does not scroll.
    fn content_point(&self, lparam: LPARAM) -> LogicalPoint {
        let point = self.client_point(lparam);
        if point.x < SIDEBAR_WIDTH_DIP {
            point
        } else {
            LogicalPoint::new(point.x, point.y + self.scroll_offset_dip)
        }
    }

    fn visible_bounds(&self, index: usize) -> LogicalRect {
        self.layout.visible_bounds(index, self.scroll_offset_dip)
    }

    fn element_index_at(&self, lparam: LPARAM) -> Option<usize> {
        self.layout.interactive_index_at(self.content_point(lparam))
    }

    fn command_at(&self, index: Option<usize>) -> Option<SettingsCommand> {
        self.layout.elements.get(index?)?.command
    }

    fn move_action(&mut self, identifier: ActionIdentifier, new_position: usize) {
        let mut order = self.layout.listed_actions();
        let Some(position) = order.iter().position(|&listed| listed == identifier) else {
            return;
        };
        if position == new_position || new_position >= order.len() {
            return;
        }
        let moved = order.remove(position);
        order.insert(new_position, moved);
        self.services.store.update(|settings| {
            settings.action_order = order.iter().map(ActionIdentifier::to_string).collect();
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
            self.reveal(SettingsCommand::ToggleAction(identifier));
        }
    }

    /// Returns whether the pointer is on the scroll bar.
    fn try_hold_scroll_bar(&mut self, lparam: LPARAM) -> bool {
        let point = self.client_point(lparam);
        let Some(bar) = self.scroll_bar() else {
            return false;
        };
        if point.x < WINDOW_WIDTH_DIP - SCROLL_STRIP_WIDTH_DIP {
            return false;
        }
        let held_at = bar.distance_from_thumb_top(self.scroll_offset_dip, point.y);
        self.held_scroll_bar_at_dip = Some(held_at);
        unsafe {
            SetCapture(self.window);
        }
        self.drag_scroll_bar(lparam);
        true
    }

    fn drag_scroll_bar(&mut self, lparam: LPARAM) {
        if let Some(held_at) = self.held_scroll_bar_at_dip
            && let Some(bar) = self.scroll_bar()
        {
            let thumb_top = self.client_point(lparam).y - held_at;
            self.scroll_to(bar.offset_for_thumb_top(thumb_top));
        }
    }

    fn on_mouse_pressed(&mut self, lparam: LPARAM) {
        if self.try_hold_scroll_bar(lparam) {
            return;
        }
        let command = self.command_at(self.element_index_at(lparam));
        self.pressed_command = command;
        let recorded_purpose = self.shortcut_field_state.recorded_purpose();
        if command != recorded_purpose.map(SettingsCommand::RecordShortcut) {
            self.stop_recording_shortcut();
        }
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
        let pressed_command = self.pressed_command.take();
        let pressed_action = self.pressed_action.take();
        let held_scroll_bar = self.held_scroll_bar_at_dip.take();
        if pressed_action.is_some() || held_scroll_bar.is_some() {
            unsafe {
                let _ = ReleaseCapture();
            }
        }
        if pressed_action.is_some_and(|pressed| pressed.is_dragged || pressed.is_on_grip) {
            self.redraw();
        } else if let Some(index) = self.element_index_at(lparam)
            && self.command_at(Some(index)) == pressed_command
        {
            self.focused_index = None;
            self.execute(index);
        }
    }

    fn drag_pressed_action(&mut self, lparam: LPARAM) {
        // The pointer may be over the sidebar while the row is dragged.
        let y_dip = self.client_point(lparam).y + self.scroll_offset_dip;
        let Some(pressed) = &mut self.pressed_action else {
            return;
        };
        if !pressed.is_dragged {
            if (y_dip - pressed.press_y_dip).abs() < DRAG_THRESHOLD_DIP {
                return;
            }
            pressed.is_dragged = true;
            self.focused_index = None;
        }
        let identifier = pressed.identifier;
        self.move_action(identifier, self.layout.action_position_at(y_dip));
        self.reveal(SettingsCommand::ToggleAction(identifier));
        self.redraw();
    }

    fn update_mouse_cursor(&self, lparam: LPARAM) {
        let pressed = self.pressed_action.as_ref();
        show_mouse_cursor(
            if pressed.is_some_and(|pressed| pressed.is_on_grip || pressed.is_dragged) {
                MouseCursor::ClosedHand
            } else if self.layout.is_drag_grip_at(self.content_point(lparam)) {
                MouseCursor::OpenHand
            } else {
                MouseCursor::Arrow
            },
        );
    }

    fn execute(&mut self, index: usize) {
        let Some(command) = self.layout.elements[index].command else {
            return;
        };
        match command {
            SettingsCommand::ShowPage(page) => self.show_page(page),
            SettingsCommand::InstallUpdate => self.services.updater.start_download(),
            SettingsCommand::ToggleUpdateCheck => {
                self.services.store.update(|settings| {
                    settings.is_update_check_disabled = !settings.is_update_check_disabled;
                });
                if !self.services.store.current().is_update_check_disabled {
                    self.services.updater.check_if_due();
                }
            }
            SettingsCommand::ToggleStartup => set_starts_with_windows(!starts_with_windows()),
            SettingsCommand::SelectKeyboardSelection(mode) => {
                self.stop_recording_shortcut();
                self.services.store.update(|settings| settings.keyboard_selection = mode);
                self.notify_application(WM_APP_KEYBOARD_SELECTION_MODE_CHANGED);
            }
            SettingsCommand::RecordShortcut(purpose) => {
                let recorded_purpose = self.shortcut_field_state.recorded_purpose();
                self.stop_recording_shortcut();
                if recorded_purpose != Some(purpose) {
                    self.services.global_shortcuts.record(self.window);
                    self.shortcut_field_state = ShortcutFieldState::Waiting(purpose);
                }
            }
            SettingsCommand::ChooseLanguage => {
                if let Some(language) = self.choose_language(self.visible_bounds(index)) {
                    self.services.store.update(|settings| settings.language = language);
                    self.apply_window_title();
                    self.services.factories.set_text_locale(self.ui_text().locale_name);
                    self.notify_application(WM_APP_LANGUAGE_CHANGED);
                }
            }
            SettingsCommand::SelectAssistant(assistant) => {
                self.services.store.update(|settings| settings.assistant = assistant);
            }
            SettingsCommand::SelectTheme(theme) => {
                self.services.store.update(|settings| settings.theme = theme);
                self.apply_title_bar_theme();
            }
            SettingsCommand::SelectAccent(accent) => {
                self.services.store.update(|settings| settings.accent = accent);
            }
            SettingsCommand::ChooseCustomAccent => {
                if let Some(color) = self.choose_custom_accent() {
                    let accent = AccentPreference::Fixed(color);
                    self.services.store.update(|settings| settings.accent = accent);
                }
            }
            SettingsCommand::ChooseCurrency => {
                if let Some(currency) = self.choose_currency(self.visible_bounds(index)) {
                    self.services.store.update(|settings| settings.target_currency = currency);
                }
            }
            SettingsCommand::ToggleResult(identifier)
            | SettingsCommand::ToggleAction(identifier) => {
                self.services.store.update(|settings| settings.toggle_action(identifier));
            }
            SettingsCommand::AddWebButton => {
                if let Some(target) = self.choose_web_button(self.visible_bounds(index)) {
                    self.services.store.update(|settings| settings.add_web_button(target));
                }
            }
            SettingsCommand::EditWebButton(number) => {
                if let Some(target) = self.edit_web_button(number) {
                    self.services
                        .store
                        .update(|settings| settings.change_web_button(number, target));
                }
            }
            SettingsCommand::RemoveWebButton(number) => {
                self.services.store.update(|settings| settings.remove_web_button(number));
            }
            SettingsCommand::RemoveApplication(index) => {
                self.services.store.update(|settings| settings.include_application(index));
            }
            SettingsCommand::AddApplication => {
                if let Some(name) = self.choose_application(self.visible_bounds(index)) {
                    self.services.store.update(|settings| settings.exclude_application(&name));
                }
            }
            SettingsCommand::OpenAboutLink(link) => link.open(),
        }
        self.rebuild_layout();
    }

    fn notify_application(&self, message_id: u32) {
        let notified_window = Some(self.services.notified_window);
        unsafe {
            let _ = PostMessageW(notified_window, message_id, WPARAM(0), LPARAM(0));
        }
    }

    fn register_shortcuts(&self) {
        let shortcuts = self.services.store.current().active_shortcuts();
        self.services.global_shortcuts.register(shortcuts);
    }

    /// Goes back to the shortcuts in the settings.
    fn stop_recording_shortcut(&mut self) {
        if self.shortcut_field_state.recorded_purpose().is_some() {
            self.register_shortcuts();
            self.shortcut_field_state = ShortcutFieldState::Idle;
            self.rebuild_layout();
        }
    }

    fn on_shortcut_pressed(&mut self, modifiers: ShortcutModifiers, virtual_key: u16) {
        if VIRTUAL_KEY(virtual_key) == VK_ESCAPE {
            self.stop_recording_shortcut();
            return;
        }
        let Some(purpose) = self.shortcut_field_state.recorded_purpose() else {
            return;
        };
        let shortcut = KeyboardShortcut::try_new(modifiers, virtual_key).filter(|&shortcut| {
            let active_shortcuts = self.services.store.current().active_shortcuts();
            !active_shortcuts.iter().any(|&(other, taken)| other != purpose && taken == shortcut)
        });
        self.shortcut_field_state = if let Some(shortcut) = shortcut {
            self.services.store.update(|settings| settings.shortcuts.set(purpose, shortcut));
            self.register_shortcuts();
            ShortcutFieldState::Idle
        } else {
            ShortcutFieldState::Rejected(purpose)
        };
        self.rebuild_layout();
    }

    fn choose_language(&self, dropdown_bounds: LogicalRect) -> Option<LanguagePreference> {
        let current = self.services.store.current().language;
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
        let chosen = self.choose_from_menu(dropdown_bounds, &entries)?;
        choices.get(chosen).copied()
    }

    /// The inner `None` stands for the currency of the Windows region.
    fn choose_currency(&self, dropdown_bounds: LogicalRect) -> Option<Option<Currency>> {
        let current = self.services.store.current().target_currency;
        let text = self.ui_text();
        let regional = format!("{} ({})", text.settings_theme_system, user_regional_format().currency);
        let mut choices: Vec<(String, Option<Currency>)> = Currency::all()
            .map(|currency| {
                let name = currency_name(currency, text.locale_name).unwrap_or_default();
                (format!("{name} ({currency})"), Some(currency))
            })
            .collect();
        choices.insert(0, (regional, None));
        let entries: Vec<MenuEntry> = choices
            .iter()
            .map(|(name, choice)| MenuEntry::Choice { text: name, is_selected: *choice == current })
            .collect();
        let chosen = self.choose_from_menu(dropdown_bounds, &entries)?;
        choices.get(chosen).map(|&(_, choice)| choice)
    }

    fn screen_bounds(&self, bounds: LogicalRect) -> PhysicalRect {
        let scale = self.dpi_scale();
        let corner = |x, y| {
            let mut point = POINT {
                x: scale.logical_to_physical_length(x),
                y: scale.logical_to_physical_length(y),
            };
            unsafe {
                let _ = ClientToScreen(self.window, &mut point);
            }
            PhysicalPoint::new(point.x, point.y)
        };
        PhysicalRect::from_corners(
            corner(bounds.x, bounds.y),
            corner(bounds.right(), bounds.bottom()),
        )
    }

    /// Opens a menu at the control with these bounds.
    fn choose_from_menu(&self, control: LogicalRect, entries: &[MenuEntry]) -> Option<usize> {
        let style = MenuStyle {
            factories: &self.services.factories,
            colors: self.theme_colors(),
            is_dark: is_dark_theme_active(self.services.store.current().theme),
        };
        show_popup_menu(self.window, self.screen_bounds(control), &style, entries)
    }

    /// Opens the Windows color dialog, starting from the color in use.
    fn choose_custom_accent(&self) -> Option<RgbaColor> {
        let mut custom_slots = [EMPTY_COLOR_SLOT; CUSTOM_COLOR_SLOT_COUNT];
        let mut dialog = CHOOSECOLORW {
            lStructSize: size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: self.window,
            rgbResult: to_color_reference(match self.services.store.current().accent {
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

    /// Offers the sites that have no button yet, and a button of the user's own.
    fn choose_web_button(&self, button_bounds: LogicalRect) -> Option<WebButtonTarget> {
        let text = self.ui_text();
        let sites: Vec<WebSite> = {
            let settings = self.services.store.current();
            let language = resolve_ui_language(settings.language);
            let has_button = |site| {
                let target = WebButtonTarget::Site(site);
                settings.web_buttons().iter().any(|button| button.target == target)
            };
            WebSite::ALL
                .into_iter()
                .filter(|&site| site.is_offered_in(language) && !has_button(site))
                .collect()
        };
        let mut entries: Vec<MenuEntry> =
            sites.iter().map(|site| MenuEntry::IconItem(site.icon(), site.name(text))).collect();
        if !entries.is_empty() {
            entries.push(MenuEntry::Separator);
        }
        entries.push(MenuEntry::IconItem(GLYPH_EDIT, text.settings_own_button));

        let chosen = self.choose_from_menu(button_bounds, &entries)?;
        match sites.get(chosen) {
            Some(&site) => Some(WebButtonTarget::Site(site)),
            None => self.open_button_editor(None),
        }
    }

    fn edit_web_button(&self, number: u32) -> Option<WebButtonTarget> {
        let target = self.services.store.current().web_button(number)?.target.clone();
        match target {
            WebButtonTarget::Custom(page) => self.open_button_editor(Some(&page)),
            WebButtonTarget::Site(_) => None,
        }
    }

    fn open_button_editor(&self, existing: Option<&CustomPage>) -> Option<WebButtonTarget> {
        let style = ButtonEditorStyle {
            factories: &self.services.factories,
            colors: self.theme_colors(),
            is_dark: is_dark_theme_active(self.services.store.current().theme),
            text: self.ui_text(),
        };
        edit_custom_page(self.window, &style, existing).map(WebButtonTarget::Custom)
    }

    fn choose_application(&self, button_bounds: LogicalRect) -> Option<String> {
        let mut running = list_running_applications();
        running.retain(|name| !self.services.store.current().is_application_excluded(name));
        running.truncate(MAXIMUM_LISTED_APPLICATIONS);

        let mut entries: Vec<MenuEntry> =
            running.iter().map(|name| MenuEntry::Item(name)).collect();
        entries.push(MenuEntry::Separator);
        entries.push(MenuEntry::Item(self.ui_text().settings_browse_application));

        let chosen = self.choose_from_menu(button_bounds, &entries)?;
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
                if let Some(command) = self.command_at(self.focused_index) {
                    self.reveal(command);
                }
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
                self.drag_scroll_bar(lparam);
                self.drag_pressed_action(lparam);
                self.update_mouse_cursor(lparam);
            }
            WM_MOUSELEAVE => {
                self.hovered_index = None;
                self.redraw();
            }
            WM_LBUTTONDOWN => {
                self.on_mouse_pressed(lparam);
                self.update_mouse_cursor(lparam);
            }
            WM_LBUTTONUP => {
                self.on_mouse_released(lparam);
                self.update_mouse_cursor(lparam);
            }
            WM_CAPTURECHANGED => {
                self.pressed_action = None;
                self.held_scroll_bar_at_dip = None;
                self.redraw();
            }
            WM_MOUSEWHEEL => {
                let wheel_delta = f32::from((wparam.0 >> 16) as u16 as i16);
                let steps = wheel_delta / WHEEL_DELTA as f32;
                self.scroll_to(self.scroll_offset_dip - steps * WHEEL_STEP_DIP);
            }
            WM_HOTKEY if self.shortcut_field_state.recorded_purpose().is_some() => {
                let (modifiers, virtual_key) = pressed_keys(lparam);
                self.on_shortcut_pressed(modifiers, virtual_key);
            }
            WM_APP_UPDATE_STATE_CHANGED => self.rebuild_layout(),
            WM_KILLFOCUS => self.stop_recording_shortcut(),
            WM_KEYDOWN => {
                if !self.on_key_pressed(VIRTUAL_KEY(wparam.0 as u16)) {
                    return None;
                }
            }
            WM_DPICHANGED if lparam.0 != 0 => {
                apply_suggested_bounds(self.window, unsafe { &*(lparam.0 as *const RECT) });
                self.scroll_to(self.scroll_offset_dip);
            }
            // The welcome window can change settings too.
            WM_ACTIVATE => {
                self.rebuild_layout();
                return None;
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
        let colors = self.theme_colors();
        let scroll_offset = self.scroll_offset_dip;
        let scroll_bar = self.scroll_bar();
        let dragged_action = self
            .pressed_action
            .as_ref()
            .filter(|pressed| pressed.is_dragged)
            .map(|pressed| SettingsCommand::ToggleAction(pressed.identifier));
        self.painter.paint(
            &self.services.factories,
            colors.window_background,
            |canvas| {
                for (index, element) in self.layout.elements.iter().enumerate() {
                    let is_hovered = match dragged_action {
                        Some(_) => element.command == dragged_action,
                        None => self.hovered_index == Some(index),
                    };
                    let bounds = self.layout.visible_bounds(index, scroll_offset);
                    draw_element(canvas, &element.visual, bounds, is_hovered, &colors);
                }
                if let Some(bar) = scroll_bar {
                    bar.draw(canvas, scroll_offset, WINDOW_WIDTH_DIP, &colors);
                }
                if let Some(index) = self.focused_index {
                    canvas.stroke_rounded_rectangle(
                        self.layout.visible_bounds(index, scroll_offset),
                        CONTROL_CORNER_RADIUS_DIP,
                        FOCUS_STROKE_WIDTH_DIP,
                        colors.accent,
                    );
                }
            },
        );
    }
}

fn build_layout(
    page: SettingsPage,
    services: &SettingsWindowServices,
    shortcut_field_state: ShortcutFieldState,
) -> SettingsLayout {
    let settings = services.store.current();
    let text = resolve_ui_text(settings.language);
    let actions = services.action_registry.action_summaries(
        text,
        settings.web_buttons(),
        &settings.action_order,
    );
    let system_state = SystemState {
        starts_with_windows: starts_with_windows(),
        regional_currency: user_regional_format().currency,
        update: services.updater.state(),
    };
    SettingsLayout::build(page, &settings, &actions, system_state, shortcut_field_state, text)
}

fn draw_element(
    canvas: &Direct2dCanvas<'_>,
    visual: &ElementVisual,
    bounds: LogicalRect,
    is_hovered: bool,
    colors: &ThemeColors,
) {
    let text_bounds = text_bounds(visual, bounds);
    let draw_label = |text: &str, bounds, font_size, is_bold, color, alignment| {
        canvas.draw_text(text, bounds, font_size, is_bold, color, alignment);
    };
    match visual {
        ElementVisual::PageLink { page, title, is_selected } => {
            draw_page_link(canvas, bounds, *page, *is_selected, is_hovered, colors);
            draw_label(
                title,
                text_bounds,
                LABEL_FONT_SIZE_DIP,
                false,
                colors.primary_text,
                TextAlignment::Leading,
            );
        }
        ElementVisual::PageTitle(text) => draw_label(
            text,
            bounds,
            PAGE_TITLE_FONT_SIZE_DIP,
            true,
            colors.primary_text,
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
            bounds,
            HINT_FONT_SIZE_DIP,
            false,
            colors.secondary_text,
            TextAlignment::Leading,
        ),
        ElementVisual::EmptyList(text) => draw_label(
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
        ElementVisual::LinkRow => {
            if is_hovered {
                let color = colors.hover_background;
                canvas.fill_rounded_rectangle(bounds, CARD_CORNER_RADIUS_DIP, color);
            }
            canvas.draw_centered_icon(
                GLYPH_OPEN_EXTERNAL,
                link_glyph_bounds(bounds),
                ROW_ICON_FONT_SIZE_DIP,
                colors.secondary_text,
            );
        }
        ElementVisual::Logo => draw_application_logo(canvas, bounds),
        ElementVisual::ChoiceBox => draw_control_box(canvas, bounds, false, colors),
        ElementVisual::DragGrip => draw_drag_grip(canvas, bounds, colors.secondary_text),
        ElementVisual::Segment { text, is_selected } => draw_segment(
            canvas,
            bounds,
            text,
            LABEL_FONT_SIZE_DIP,
            *is_selected,
            is_hovered,
            colors,
        ),
        ElementVisual::Swatch { color, is_selected } => {
            draw_swatch(canvas, bounds, *color, *is_selected || is_hovered, colors);
        }
        ElementVisual::EditButton => draw_icon_button(canvas, GLYPH_EDIT, bounds, is_hovered, colors),
        ElementVisual::RemoveButton => {
            draw_icon_button(canvas, GLYPH_REMOVE, bounds, is_hovered, colors);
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
        ElementVisual::ShortcutField { text, is_recording } => {
            draw_shortcut_field(canvas, bounds, *is_recording, is_hovered, colors);
            draw_label(
                text,
                text_bounds,
                LABEL_FONT_SIZE_DIP,
                false,
                colors.primary_text,
                TextAlignment::Center,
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

fn draw_page_link(
    canvas: &Direct2dCanvas<'_>,
    bounds: LogicalRect,
    page: SettingsPage,
    is_selected: bool,
    is_hovered: bool,
    colors: &ThemeColors,
) {
    if is_selected {
        canvas.fill_rounded_rectangle(bounds, CONTROL_CORNER_RADIUS_DIP, colors.card_background);
        let mark = LogicalRect::new(
            bounds.x,
            bounds.y + (bounds.height - PAGE_MARK_HEIGHT_DIP) * 0.5,
            PAGE_MARK_WIDTH_DIP,
            PAGE_MARK_HEIGHT_DIP,
        );
        canvas.fill_rounded_rectangle(mark, PAGE_MARK_WIDTH_DIP * 0.5, colors.accent);
    } else if is_hovered {
        canvas.fill_rounded_rectangle(bounds, CONTROL_CORNER_RADIUS_DIP, colors.hover_background);
    }
    let glyph_bounds = LogicalRect::new(
        bounds.x + PAGE_LINK_PADDING_DIP,
        bounds.y,
        GLYPH_FONT_SIZE_DIP,
        bounds.height,
    );
    let color = accent_shade_for_theme(page.color(), colors);
    canvas.draw_centered_icon(page.glyph(), glyph_bounds, GLYPH_FONT_SIZE_DIP, color);
}

fn draw_icon_button(
    canvas: &Direct2dCanvas<'_>,
    glyph: char,
    bounds: LogicalRect,
    is_hovered: bool,
    colors: &ThemeColors,
) {
    if is_hovered {
        let color = colors.hover_background;
        canvas.fill_rounded_rectangle(bounds, CONTROL_CORNER_RADIUS_DIP, color);
    }
    canvas.draw_centered_icon(glyph, bounds, ROW_ICON_FONT_SIZE_DIP, colors.secondary_text);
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

fn link_glyph_bounds(row: LogicalRect) -> LogicalRect {
    LogicalRect::new(
        row.right() - ROW_PADDING_DIP - GLYPH_FONT_SIZE_DIP,
        row.y,
        GLYPH_FONT_SIZE_DIP,
        row.height,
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

fn draw_shortcut_field(
    canvas: &Direct2dCanvas<'_>,
    bounds: LogicalRect,
    is_recording: bool,
    is_hovered: bool,
    colors: &ThemeColors,
) {
    draw_control_box(canvas, bounds, is_hovered, colors);
    if is_recording {
        canvas.stroke_rounded_rectangle(
            bounds,
            CONTROL_CORNER_RADIUS_DIP,
            FOCUS_STROKE_WIDTH_DIP,
            colors.accent,
        );
    }
}

/// The part of `bounds` left for the text of an element. Labels may still have
/// to share it with the control at the end of their row.
fn text_bounds(visual: &ElementVisual, bounds: LogicalRect) -> LogicalRect {
    let (leading, trailing) = match visual {
        ElementVisual::Label { glyph: Some(_), .. } => (LABEL_GLYPH_WIDTH_DIP, 0.0),
        ElementVisual::PageLink { .. } => {
            (PAGE_LINK_PADDING_DIP + LABEL_GLYPH_WIDTH_DIP, PAGE_LINK_PADDING_DIP * 0.5)
        }
        ElementVisual::EmptyList(_) => (ROW_PADDING_DIP, ROW_PADDING_DIP),
        ElementVisual::ShortcutField { .. } => (ROW_PADDING_DIP * 0.5, ROW_PADDING_DIP * 0.5),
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

fn draw_dropdown(
    canvas: &Direct2dCanvas<'_>,
    bounds: LogicalRect,
    is_hovered: bool,
    colors: &ThemeColors,
) {
    draw_control_box(canvas, bounds, is_hovered, colors);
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
    draw_control_box(canvas, bounds, is_hovered, colors);
    let glyph_bounds = LogicalRect::new(
        bounds.x + ROW_PADDING_DIP * 0.5,
        bounds.y,
        LABEL_GLYPH_WIDTH_DIP,
        bounds.height,
    );
    canvas.draw_centered_icon(GLYPH_ADD, glyph_bounds, ROW_ICON_FONT_SIZE_DIP, colors.primary_text);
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
    use crate::domain::keyboard_selection::KeyboardSelectionMode;
    use crate::domain::keyboard_shortcut::ShortcutPurpose;
    use crate::rendering::direct2d_canvas::measure_single_line_text_width_dip;
    use crate::settings::user_settings::UserSettings;
    use crate::update::release::ReleaseVersion;
    use crate::update::updater::UpdateState;

    fn right_limit(layout: &SettingsLayout, index: usize) -> f32 {
        let element = &layout.elements[index];
        let area = text_bounds(&element.visual, element.bounds);
        if !matches!(element.visual, ElementVisual::Label { .. } | ElementVisual::Hint(_)) {
            return area.right();
        }
        layout
            .elements
            .iter()
            .filter(|other| other.command.is_some() && !other.is_in_sidebar())
            .filter(|other| other.bounds.y < area.bottom() && other.bounds.bottom() > area.y)
            .map(|other| match other.visual {
                ElementVisual::Toggle { .. } => toggle_track_bounds(other.bounds).x,
                ElementVisual::LinkRow => link_glyph_bounds(other.bounds).x,
                _ => other.bounds.x,
            })
            .fold(area.right(), f32::min)
    }

    /// Collects every overflow, so one run shows all translations to shorten.
    #[test]
    fn every_translation_fits_its_place() {
        let factories = DrawingFactories::create().expect("drawing factories");
        let registry = ActionRegistry::with_default_actions();
        let long_version = ReleaseVersion::parse("10.10.10").expect("a version");
        let mut overflows = Vec::new();
        for language in UiLanguage::ALL {
            let text = language.text();
            factories.set_text_locale(text.locale_name);
            let mut settings = UserSettings::default();
            for site in WebSite::ALL {
                settings.add_web_button(WebButtonTarget::Site(site));
            }
            let actions = registry.action_summaries(text, settings.web_buttons(), &[]);
            for (state, update, mode) in [
                (
                    ShortcutFieldState::Idle,
                    UpdateState::NoneKnown,
                    KeyboardSelectionMode::Shortcut,
                ),
                (
                    ShortcutFieldState::Waiting(ShortcutPurpose::ReadScreenText),
                    UpdateState::Available(long_version),
                    KeyboardSelectionMode::Automatic,
                ),
                (
                    ShortcutFieldState::Rejected(ShortcutPurpose::OpenForSelection),
                    UpdateState::Downloading,
                    KeyboardSelectionMode::Automatic,
                ),
            ] {
                settings.keyboard_selection = mode;
                let system_state = SystemState {
                    starts_with_windows: false,
                    regional_currency: Currency::EURO,
                    update,
                };
                let mut layouts = SettingsPage::ALL
                    .map(|page| {
                        SettingsLayout::build(page, &settings, &actions, system_state, state, text)
                    })
                    .to_vec();
                layouts.extend(Currency::all().map(|regional_currency| {
                    let page = SettingsPage::Results;
                    let system_state = SystemState { regional_currency, ..system_state };
                    SettingsLayout::build(page, &settings, &actions, system_state, state, text)
                }));
                let elements = layouts.iter().flat_map(|layout| {
                    let elements = layout.elements.iter().enumerate();
                    elements.map(move |(index, element)| (layout, index, element))
                });
                for (layout, index, element) in elements {
                    let (label, font_size, is_bold) = match &element.visual {
                        ElementVisual::PageTitle(label) => (*label, PAGE_TITLE_FONT_SIZE_DIP, true),
                        ElementVisual::Hint(label) => (label.as_ref(), HINT_FONT_SIZE_DIP, false),
                        ElementVisual::Label { text, .. }
                        | ElementVisual::Dropdown(text)
                        | ElementVisual::ShortcutField { text, .. } => {
                            (text.as_str(), LABEL_FONT_SIZE_DIP, false)
                        }
                        ElementVisual::EmptyList(label)
                        | ElementVisual::PageLink { title: label, .. }
                        | ElementVisual::AddButton(label)
                        | ElementVisual::Segment { text: label, .. } => {
                            (*label, LABEL_FONT_SIZE_DIP, false)
                        }
                        _ => continue,
                    };
                    let area = text_bounds(&element.visual, element.bounds);
                    let available = right_limit(layout, index) - area.x;
                    let width =
                        measure_single_line_text_width_dip(&factories, label, font_size, is_bold);
                    if width > available {
                        overflows.push(format!("{language:?}: {label:?} {width} > {available}"));
                    }
                }
            }
        }
        assert!(overflows.is_empty(), "{}", overflows.join("\n"));
    }
}
