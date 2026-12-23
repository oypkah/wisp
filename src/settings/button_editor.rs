//! The dialog for a button of the user's own: its name, the address it opens, and
//! for which text it appears.

use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, HBRUSH, HDC, HFONT, SetBkColor, SetTextColor};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{EM_SETCUEBANNER, EM_SETLIMITTEXT, WM_MOUSELEAVE};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetKeyState, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY,
    VK_ESCAPE, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, EN_CHANGE, EN_SETFOCUS, ES_AUTOHSCROLL,
    GWLP_USERDATA, GetParent, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, IDC_ARROW, LoadCursorW, RegisterClassExW, SW_SHOW, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETFOCUS, WM_SETFONT, WNDCLASSEXW,
    WS_CAPTION, WS_CLIPCHILDREN, WS_POPUP, WS_SYSMENU,
};
use windows::core::{HSTRING, PCWSTR, Result};

use crate::constants::theme_palette::{RgbaColor, ThemeColors};
use crate::constants::web_button_constants::{
    EXAMPLE_ADDRESS, MAXIMUM_BUTTON_ADDRESS_LENGTH, MAXIMUM_BUTTON_NAME_LENGTH, TEXT_PLACEHOLDER,
};
use crate::constants::window_identifiers::BUTTON_EDITOR_WINDOW_CLASS_NAME;
use crate::domain::geometry::{LogicalPoint, LogicalRect, PhysicalPoint};
use crate::domain::web_button::{ButtonCondition, CustomPage, complete_address};
use crate::localization::ui_text::UiText;
use crate::platform::application_icon::load_application_icon;
use crate::platform::child_control::{
    TEXT_FIELD_CLASS_NAME, create_child_control, create_control_font, delete_graphics_object,
    place_child_control,
};
use crate::platform::modal_loop::{run_modal_loop, wake_modal_loop};
use crate::platform::native_window::{
    apply_suggested_bounds, apply_title_bar_theme, center_on_monitor, outer_size_px,
    request_redraw, to_color_reference, window_dpi_scale,
};
use crate::rendering::direct2d_canvas::{Direct2dCanvas, TextAlignment};
use crate::rendering::form_controls::{
    CONTROL_CORNER_RADIUS_DIP, choice_area, draw_control_box, draw_segment, split_evenly,
};
use crate::rendering::graphics_device::DrawingFactories;
use crate::rendering::window_painter::WindowPainter;

const WINDOW_WIDTH_DIP: f32 = 440.0;
const WINDOW_HEIGHT_DIP: f32 = 318.0;
const NAME_LABEL_BOUNDS: LogicalRect = LogicalRect::new(20.0, 14.0, 400.0, 22.0);
const NAME_BOUNDS: LogicalRect = LogicalRect::new(20.0, 38.0, 400.0, 32.0);
const ADDRESS_LABEL_BOUNDS: LogicalRect = LogicalRect::new(20.0, 80.0, 400.0, 22.0);
const ADDRESS_BOUNDS: LogicalRect = LogicalRect::new(20.0, 104.0, 400.0, 32.0);
const HINT_BOUNDS: LogicalRect = LogicalRect::new(20.0, 140.0, 400.0, 36.0);
const CONDITION_LABEL_BOUNDS: LogicalRect = LogicalRect::new(20.0, 186.0, 400.0, 22.0);
const CONDITION_BOUNDS: LogicalRect = LogicalRect::new(20.0, 210.0, 400.0, 32.0);
const CANCEL_BOUNDS: LogicalRect = LogicalRect::new(192.0, 266.0, 110.0, 32.0);
const SAVE_BOUNDS: LogicalRect = LogicalRect::new(310.0, 266.0, 110.0, 32.0);
/// The text field inside the box drawn around it.
const FIELD_INSET_X_DIP: f32 = 10.0;
const FIELD_HEIGHT_DIP: f32 = 20.0;
const FONT_SIZE_DIP: f32 = 13.5;
const HINT_FONT_SIZE_DIP: f32 = 12.5;
const FOCUS_STROKE_WIDTH_DIP: f32 = 2.0;
const EDITOR_WINDOW_STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_POPUP.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_CLIPCHILDREN.0);
const FIELD_STYLE: WINDOW_STYLE = WINDOW_STYLE(ES_AUTOHSCROLL as u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditorControl {
    Name,
    Address,
    Condition(ButtonCondition),
    Cancel,
    Save,
}

impl EditorControl {
    /// The order of the `Tab` key.
    const ALL: [Self; 6] = [
        Self::Name,
        Self::Address,
        Self::Condition(ButtonCondition::CHOICES[0]),
        Self::Condition(ButtonCondition::CHOICES[1]),
        Self::Cancel,
        Self::Save,
    ];

    fn bounds(self) -> LogicalRect {
        match self {
            Self::Name => NAME_BOUNDS,
            Self::Address => ADDRESS_BOUNDS,
            Self::Condition(condition) => {
                let places: [LogicalRect; ButtonCondition::CHOICES.len()] =
                    split_evenly(choice_area(CONDITION_BOUNDS));
                let index = ButtonCondition::CHOICES.iter().position(|&choice| choice == condition);
                places[index.unwrap_or_default()]
            }
            Self::Cancel => CANCEL_BOUNDS,
            Self::Save => SAVE_BOUNDS,
        }
    }

    fn next(self, is_backwards: bool) -> Self {
        let count = Self::ALL.len();
        let position = Self::ALL.iter().position(|&control| control == self).unwrap_or_default();
        Self::ALL[if is_backwards { position + count - 1 } else { position + 1 } % count]
    }
}

/// How the dialog looks.
pub struct ButtonEditorStyle<'a> {
    pub factories: &'a DrawingFactories,
    pub colors: ThemeColors,
    pub is_dark: bool,
    pub text: &'static UiText,
}

struct ButtonEditor<'a> {
    window: HWND,
    name_field: HWND,
    address_field: HWND,
    field_font: Option<HFONT>,
    field_brush: HBRUSH,
    painter: WindowPainter,
    style: &'a ButtonEditorStyle<'a>,
    condition: ButtonCondition,
    focused_control: EditorControl,
    hovered_control: Option<EditorControl>,
    /// Executed only if the mouse button is also released there.
    pressed_control: Option<EditorControl>,
    /// Emphasizes the hint, because it says what is missing.
    is_address_rejected: bool,
    outcome: Option<EditorOutcome>,
}

enum EditorOutcome {
    Cancelled,
    Saved(CustomPage),
}

/// Blocks until the user saves the button, or returns `None` when they do not.
/// `owner` cannot be used meanwhile.
pub fn edit_custom_page(
    owner: HWND,
    style: &ButtonEditorStyle<'_>,
    existing: Option<&CustomPage>,
) -> Option<CustomPage> {
    unsafe {
        let window = create_native_window(owner, style.text).ok()?;
        let Ok(editor) = ButtonEditor::create(window, style, existing).map(RefCell::new) else {
            let _ = DestroyWindow(window);
            return None;
        };
        let mut owner_bounds = RECT::default();
        let _ = GetWindowRect(owner, &mut owner_bounds);
        center_on_monitor(window, PhysicalPoint::new(owner_bounds.left, owner_bounds.top), || {
            outer_size_px(window, EDITOR_WINDOW_STYLE, WINDOW_WIDTH_DIP, WINDOW_HEIGHT_DIP)
        });
        editor.borrow_mut().place_fields();
        apply_title_bar_theme(window, style.is_dark);

        SetWindowLongPtrW(window, GWLP_USERDATA, &raw const editor as isize);
        let _ = EnableWindow(owner, false);
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
        run_modal_loop(
            || editor.borrow().outcome.is_some(),
            // Before the text fields get them, which would beep.
            |message| {
                message.message == WM_KEYDOWN
                    && editor.borrow().contains(message.hwnd)
                    && editor.borrow_mut().on_key_pressed(VIRTUAL_KEY(message.wParam.0 as u16))
            },
        );

        // Before the dialog is gone, or Windows would activate another program.
        let _ = EnableWindow(owner, true);
        SetWindowLongPtrW(window, GWLP_USERDATA, 0);
        let _ = DestroyWindow(window);
        let mut editor = editor.into_inner();
        delete_graphics_object(editor.field_font.take());
        delete_graphics_object(Some(editor.field_brush));
        match editor.outcome? {
            EditorOutcome::Cancelled => None,
            EditorOutcome::Saved(page) => Some(page),
        }
    }
}

impl<'a> ButtonEditor<'a> {
    fn create(
        window: HWND,
        style: &'a ButtonEditorStyle<'a>,
        existing: Option<&CustomPage>,
    ) -> Result<Self> {
        let localized = |address: &str| {
            HSTRING::from(address.replace(TEXT_PLACEHOLDER, style.text.selection_placeholder))
        };
        let create_field = |contents: &HSTRING, maximum_length: usize| -> Result<HWND> {
            let contents = PCWSTR(contents.as_ptr());
            let field =
                create_child_control(window, TEXT_FIELD_CLASS_NAME, contents, FIELD_STYLE)?;
            unsafe {
                SendMessageW(field, EM_SETLIMITTEXT, Some(WPARAM(maximum_length)), None);
            }
            Ok(field)
        };
        let name = existing.map(|page| HSTRING::from(&page.name)).unwrap_or_default();
        let address = existing.map(|page| localized(&page.address)).unwrap_or_default();
        let name_field = create_field(&name, MAXIMUM_BUTTON_NAME_LENGTH)?;
        let address_field = create_field(&address, MAXIMUM_BUTTON_ADDRESS_LENGTH)?;
        let example = localized(EXAMPLE_ADDRESS);
        unsafe {
            // Shows the example even while the field has the focus.
            let shows_while_focused = Some(WPARAM(1));
            let example = Some(LPARAM(example.as_ptr() as isize));
            SendMessageW(address_field, EM_SETCUEBANNER, shows_while_focused, example);
        }
        Ok(Self {
            window,
            name_field,
            address_field,
            field_font: None,
            field_brush: unsafe {
                CreateSolidBrush(to_color_reference(style.colors.card_background))
            },
            painter: WindowPainter::new(window),
            style,
            condition: existing.map_or(ButtonCondition::AnyText, |page| page.condition),
            focused_control: EditorControl::Name,
            hovered_control: None,
            pressed_control: None,
            is_address_rejected: false,
            outcome: None,
        })
    }

    fn contains(&self, window: HWND) -> bool {
        window == self.window || unsafe { GetParent(window) }.is_ok_and(|it| it == self.window)
    }

    /// Position and font depend on the DPI.
    fn place_fields(&mut self) {
        let scale = window_dpi_scale(self.window);
        let font = create_control_font(scale.logical_to_physical_length(FONT_SIZE_DIP));
        for (field, bounds) in
            [(self.name_field, NAME_BOUNDS), (self.address_field, ADDRESS_BOUNDS)]
        {
            unsafe {
                SendMessageW(field, WM_SETFONT, Some(WPARAM(font.0 as usize)), None);
            }
            let field_bounds = LogicalRect::new(
                bounds.x + FIELD_INSET_X_DIP,
                bounds.y + (bounds.height - FIELD_HEIGHT_DIP) * 0.5,
                bounds.width - 2.0 * FIELD_INSET_X_DIP,
                FIELD_HEIGHT_DIP,
            );
            place_child_control(field, field_bounds, scale);
        }
        delete_graphics_object(self.field_font.replace(font));
    }

    fn control_at(&self, lparam: LPARAM) -> Option<EditorControl> {
        let scale = window_dpi_scale(self.window);
        let point = LogicalPoint::new(
            scale.physical_to_logical_length(i32::from(lparam.0 as u16 as i16)),
            scale.physical_to_logical_length(i32::from((lparam.0 >> 16) as u16 as i16)),
        );
        EditorControl::ALL.into_iter().find(|control| control.bounds().contains(point))
    }

    fn focus(&mut self, control: EditorControl) {
        self.focused_control = control;
        self.apply_keyboard_focus();
        request_redraw(self.window);
    }

    fn apply_keyboard_focus(&self) {
        let target = match self.focused_control {
            EditorControl::Name => self.name_field,
            EditorControl::Address => self.address_field,
            _ => self.window,
        };
        unsafe {
            let _ = SetFocus(Some(target));
        }
    }

    fn execute(&mut self, control: EditorControl) {
        match control {
            EditorControl::Name | EditorControl::Address => self.focus(control),
            EditorControl::Condition(condition) => {
                self.condition = condition;
                request_redraw(self.window);
            }
            EditorControl::Cancel => self.finish(EditorOutcome::Cancelled),
            EditorControl::Save => self.save(),
        }
    }

    /// Goes to the first field that is not filled in correctly instead.
    fn save(&mut self) {
        let name = read_text(self.name_field);
        let address = read_text(self.address_field)
            .replace(self.style.text.selection_placeholder, TEXT_PLACEHOLDER);
        if let Some(page) = CustomPage::try_new(&name, &address, self.condition) {
            self.finish(EditorOutcome::Saved(page));
            return;
        }
        self.is_address_rejected = complete_address(&address).is_none();
        self.focus(if name.trim().is_empty() {
            EditorControl::Name
        } else {
            EditorControl::Address
        });
    }

    fn finish(&mut self, outcome: EditorOutcome) {
        self.outcome = Some(outcome);
        wake_modal_loop(self.window);
    }

    fn on_key_pressed(&mut self, key: VIRTUAL_KEY) -> bool {
        let is_in_field =
            matches!(self.focused_control, EditorControl::Name | EditorControl::Address);
        match key {
            VK_TAB => {
                let is_backwards = unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0;
                self.focus(self.focused_control.next(is_backwards));
            }
            VK_ESCAPE => self.finish(EditorOutcome::Cancelled),
            VK_RETURN if is_in_field => self.save(),
            VK_RETURN | VK_SPACE if !is_in_field => self.execute(self.focused_control),
            _ => return false,
        }
        true
    }

    fn on_mouse_moved(&mut self, lparam: LPARAM) {
        self.set_hovered_control(self.control_at(lparam));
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

    fn set_hovered_control(&mut self, control: Option<EditorControl>) {
        if control != self.hovered_control {
            self.hovered_control = control;
            request_redraw(self.window);
        }
    }

    fn on_field_notification(&mut self, notification: u32, field: HWND) {
        let control = if field == self.name_field {
            EditorControl::Name
        } else {
            EditorControl::Address
        };
        match notification {
            EN_SETFOCUS => self.focused_control = control,
            EN_CHANGE if control == EditorControl::Address => self.is_address_rejected = false,
            _ => return,
        }
        request_redraw(self.window);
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
            WM_CTLCOLOREDIT => {
                let device_context = HDC(wparam.0 as *mut _);
                let colors = &self.style.colors;
                unsafe {
                    SetTextColor(device_context, to_color_reference(colors.primary_text));
                    SetBkColor(device_context, to_color_reference(colors.card_background));
                }
                return Some(LRESULT(self.field_brush.0 as isize));
            }
            WM_COMMAND => {
                self.on_field_notification((wparam.0 >> 16) as u32, HWND(lparam.0 as *mut _));
            }
            WM_SETFOCUS => self.apply_keyboard_focus(),
            WM_MOUSEMOVE => self.on_mouse_moved(lparam),
            WM_MOUSELEAVE => self.set_hovered_control(None),
            WM_LBUTTONDOWN => self.pressed_control = self.control_at(lparam),
            WM_LBUTTONUP => {
                let pressed_control = self.pressed_control.take();
                if let Some(control) = self.control_at(lparam)
                    && pressed_control == Some(control)
                {
                    self.execute(control);
                }
            }
            WM_CLOSE => self.finish(EditorOutcome::Cancelled),
            WM_DPICHANGED if lparam.0 != 0 => {
                apply_suggested_bounds(self.window, unsafe { &*(lparam.0 as *const RECT) });
                self.place_fields();
                request_redraw(self.window);
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn paint(&mut self) {
        let ButtonEditorStyle { factories, colors, text, .. } = self.style;
        let is_hovered = |control| self.hovered_control == Some(control);
        self.painter.paint(factories, colors.window_background, |canvas| {
            for (label, bounds) in [
                (text.button_name, NAME_LABEL_BOUNDS),
                (text.button_address, ADDRESS_LABEL_BOUNDS),
                (text.button_condition, CONDITION_LABEL_BOUNDS),
            ] {
                let color = colors.primary_text;
                canvas.draw_text(label, bounds, FONT_SIZE_DIP, false, color, TextAlignment::Leading);
            }
            let hint_color =
                if self.is_address_rejected { colors.accent } else { colors.secondary_text };
            let hint = text.button_address_hint;
            canvas.draw_wrapped_text(hint, HINT_BOUNDS, HINT_FONT_SIZE_DIP, hint_color);

            for bounds in [NAME_BOUNDS, ADDRESS_BOUNDS, CONDITION_BOUNDS] {
                draw_control_box(canvas, bounds, false, colors);
            }
            for condition in ButtonCondition::CHOICES {
                let control = EditorControl::Condition(condition);
                draw_segment(
                    canvas,
                    control.bounds(),
                    condition_label(condition, text),
                    FONT_SIZE_DIP,
                    condition == self.condition,
                    is_hovered(control),
                    colors,
                );
            }

            let is_cancel_hovered = is_hovered(EditorControl::Cancel);
            draw_control_box(canvas, CANCEL_BOUNDS, is_cancel_hovered, colors);
            draw_button_label(canvas, text.button_cancel, CANCEL_BOUNDS, colors.primary_text);
            canvas.fill_rounded_rectangle(SAVE_BOUNDS, CONTROL_CORNER_RADIUS_DIP, colors.accent);
            if is_hovered(EditorControl::Save) {
                let color = colors.hover_background;
                canvas.fill_rounded_rectangle(SAVE_BOUNDS, CONTROL_CORNER_RADIUS_DIP, color);
            }
            draw_button_label(canvas, text.button_save, SAVE_BOUNDS, colors.text_on_accent);

            let focus_color = match self.focused_control {
                EditorControl::Save => colors.primary_text,
                EditorControl::Condition(condition) if condition == self.condition => {
                    colors.primary_text
                }
                _ => colors.accent,
            };
            canvas.stroke_rounded_rectangle(
                self.focused_control.bounds(),
                CONTROL_CORNER_RADIUS_DIP,
                FOCUS_STROKE_WIDTH_DIP,
                focus_color,
            );
        });
    }
}

const fn condition_label(condition: ButtonCondition, text: &UiText) -> &'static str {
    match condition {
        ButtonCondition::Numbers => text.button_for_numbers,
        ButtonCondition::AnyText | ButtonCondition::ParcelNumber => text.button_for_any_text,
    }
}

fn draw_button_label(
    canvas: &Direct2dCanvas<'_>,
    label: &str,
    bounds: LogicalRect,
    color: RgbaColor,
) {
    canvas.draw_text(label, bounds, FONT_SIZE_DIP, false, color, TextAlignment::Center);
}

fn read_text(field: HWND) -> String {
    unsafe {
        let mut buffer = vec![0u16; GetWindowTextLengthW(field) as usize + 1];
        let length = GetWindowTextW(field, &mut buffer) as usize;
        String::from_utf16_lossy(&buffer[..length])
    }
}

fn create_native_window(owner: HWND, text: &UiText) -> Result<HWND> {
    unsafe {
        let module_instance = GetModuleHandleW(None)?;
        let window_class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(button_editor_procedure),
            hInstance: module_instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: load_application_icon(true)?,
            hIconSm: load_application_icon(false)?,
            lpszClassName: BUTTON_EDITOR_WINDOW_CLASS_NAME,
            ..Default::default()
        };
        // Fails harmlessly from the second time on.
        RegisterClassExW(&window_class);
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            BUTTON_EDITOR_WINDOW_CLASS_NAME,
            PCWSTR::null(),
            EDITOR_WINDOW_STYLE,
            0,
            0,
            1,
            1,
            Some(owner),
            None,
            Some(module_instance.into()),
            None,
        )?;
        let _ = SetWindowTextW(window, &HSTRING::from(text.settings_own_button));
        Ok(window)
    }
}

unsafe extern "system" fn button_editor_procedure(
    window: HWND,
    message_id: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        let editor = GetWindowLongPtrW(window, GWLP_USERDATA) as *const RefCell<ButtonEditor<'_>>;
        if !editor.is_null()
            && let Ok(mut editor) = (*editor).try_borrow_mut()
            && let Some(result) = editor.handle_message(message_id, wparam, lparam)
        {
            return result;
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
    fn tab_visits_every_control_and_wraps_around() {
        let mut control = EditorControl::Name;
        for expected in EditorControl::ALL {
            assert_eq!(control, expected);
            assert_eq!(control.next(false).next(true), control);
            control = control.next(false);
        }
        assert_eq!(control, EditorControl::Name);
    }

    /// Collects every overflow, so one run shows all translations to shorten.
    #[test]
    fn every_translation_fits_the_dialog() {
        let factories = DrawingFactories::create().expect("drawing factories");
        let mut overflows = Vec::new();
        for language in UiLanguage::ALL {
            let text = language.text();
            factories.set_text_locale(text.locale_name);
            let choices = ButtonCondition::CHOICES.map(|condition| {
                let bounds = EditorControl::Condition(condition).bounds();
                (condition_label(condition, text), bounds)
            });
            for (label, bounds) in [
                (text.button_name, NAME_LABEL_BOUNDS),
                (text.button_address, ADDRESS_LABEL_BOUNDS),
                (text.button_condition, CONDITION_LABEL_BOUNDS),
                (text.button_cancel, CANCEL_BOUNDS),
                (text.button_save, SAVE_BOUNDS),
            ]
            .into_iter()
            .chain(choices)
            {
                let width =
                    measure_single_line_text_width_dip(&factories, label, FONT_SIZE_DIP, false);
                if width > bounds.width {
                    overflows.push(format!("{language:?}: {label:?} {width} > {}", bounds.width));
                }
            }
            let hint = text.button_address_hint;
            let height = measure_wrapped_text_height_dip(
                &factories,
                hint,
                HINT_FONT_SIZE_DIP,
                HINT_BOUNDS.width,
            );
            if height > HINT_BOUNDS.height {
                overflows.push(format!("{language:?}: {hint:?} {height} > {}", HINT_BOUNDS.height));
            }
        }
        assert!(overflows.is_empty(), "{}", overflows.join("\n"));
    }
}
