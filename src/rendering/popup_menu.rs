//! A menu in the colors of Wisp. The menus of Windows stay light in the dark theme.

use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_DOWN,
    VK_ESCAPE, VK_RETURN, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetForegroundWindow,
    GetWindowLongPtrW, IDC_ARROW, LoadCursorW, RegisterClassExW, SW_SHOW, SWP_NOACTIVATE,
    SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    WA_INACTIVE, WHEEL_DELTA, WM_ACTIVATE, WM_CAPTURECHANGED, WM_CHAR, WM_CLOSE, WM_ERASEBKGND,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCACTIVATE, WM_PAINT,
    WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, Result};

use crate::constants::theme_palette::{GLYPH_CHECK_MARK, ThemeColors};
use crate::constants::window_identifiers::POPUP_MENU_WINDOW_CLASS_NAME;
use crate::domain::geometry::{
    LogicalPoint, LogicalRect, PhysicalPoint, PhysicalRect, place_menu,
};
use crate::platform::display_environment::query_monitor_at_point;
use crate::platform::modal_loop::{run_modal_loop, wake_modal_loop};
use crate::platform::native_window::{
    apply_title_bar_theme, client_size_px, request_redraw, window_dpi_scale,
};
use crate::rendering::direct2d_canvas::{
    Direct2dCanvas, TextAlignment, measure_single_line_text_width_dip,
};
use crate::rendering::graphics_device::DrawingFactories;
use crate::rendering::scroll_bar::{SCROLL_STRIP_WIDTH_DIP, ScrollBar};
use crate::rendering::window_painter::WindowPainter;

const PADDING_DIP: f32 = 5.0;
const ROW_HEIGHT_DIP: f32 = 32.0;
const ROW_PADDING_DIP: f32 = 10.0;
const ROW_CORNER_RADIUS_DIP: f32 = 4.0;
const SEPARATOR_HEIGHT_DIP: f32 = 9.0;
const SEPARATOR_THICKNESS_DIP: f32 = 1.0;
/// In front of the texts, for icons and check marks.
const ICON_COLUMN_WIDTH_DIP: f32 = 26.0;
const ICON_WIDTH_DIP: f32 = 15.0;
const ICON_FONT_SIZE_DIP: f32 = 15.0;
const FONT_SIZE_DIP: f32 = 13.5;
const TRAILING_TEXT_GAP_DIP: f32 = 28.0;
const MAXIMUM_WIDTH_DIP: f32 = 420.0;
/// Longer menus scroll.
const MAXIMUM_HEIGHT_DIP: f32 = 500.0;
const ANCHOR_GAP_DIP: f32 = 4.0;
const WHEEL_STEP_DIP: f32 = 3.0 * ROW_HEIGHT_DIP;
/// Set in a key message when the key was already down before.
const KEY_REPEAT_FLAG: isize = 1 << 30;

/// Text after a tab is placed at the end of the row.
pub enum MenuEntry<'a> {
    Item(&'a str),
    IconItem(char, &'a str),
    /// One of several alternatives; the current one gets a check mark.
    Choice { text: &'a str, is_selected: bool },
    Separator,
}

impl MenuEntry<'_> {
    fn text(&self) -> Option<&str> {
        match self {
            Self::Item(text) | Self::IconItem(_, text) | Self::Choice { text, .. } => Some(text),
            Self::Separator => None,
        }
    }

    /// The text in front of the tab and the one behind it.
    fn text_parts(&self) -> (&str, &str) {
        let text = self.text().unwrap_or_default();
        text.split_once('\t').unwrap_or((text, ""))
    }

    fn starts_with(&self, character: char) -> bool {
        let first = self.text().and_then(|text| text.chars().next());
        first.is_some_and(|first| first.to_lowercase().eq(character.to_lowercase()))
    }
}

/// How the menu looks.
pub struct MenuStyle<'a> {
    pub factories: &'a DrawingFactories,
    pub colors: ThemeColors,
    pub is_dark: bool,
}

struct MenuLayout {
    rows: Vec<LogicalRect>,
    text_indent_dip: f32,
    width_dip: f32,
    height_dip: f32,
}

impl MenuLayout {
    fn build(factories: &DrawingFactories, entries: &[MenuEntry], minimum_width_dip: f32) -> Self {
        let has_icon_column =
            entries.iter().any(|entry| !matches!(entry, MenuEntry::Item(_) | MenuEntry::Separator));
        let text_indent_dip = if has_icon_column { ICON_COLUMN_WIDTH_DIP } else { 0.0 };
        let measure =
            |text| measure_single_line_text_width_dip(factories, text, FONT_SIZE_DIP, false);
        let widest_text = entries
            .iter()
            .map(|entry| match entry.text_parts() {
                (text, "") => measure(text),
                (text, trailing) => measure(text) + TRAILING_TEXT_GAP_DIP + measure(trailing),
            })
            .fold(0.0, f32::max);
        let wanted_width =
            widest_text + text_indent_dip + 2.0 * (ROW_PADDING_DIP + PADDING_DIP);
        let mut layout = Self {
            rows: Vec::with_capacity(entries.len()),
            text_indent_dip,
            width_dip: wanted_width.max(minimum_width_dip).min(MAXIMUM_WIDTH_DIP),
            height_dip: PADDING_DIP,
        };
        for entry in entries {
            let height = match entry {
                MenuEntry::Separator => SEPARATOR_HEIGHT_DIP,
                _ => ROW_HEIGHT_DIP,
            };
            let row_width = layout.width_dip - 2.0 * PADDING_DIP;
            layout.rows.push(LogicalRect::new(PADDING_DIP, layout.height_dip, row_width, height));
            layout.height_dip += height;
        }
        layout.height_dip += PADDING_DIP;
        layout
    }
}

struct PopupMenu<'a> {
    window: HWND,
    painter: WindowPainter,
    style: &'a MenuStyle<'a>,
    entries: &'a [MenuEntry<'a>],
    layout: MenuLayout,
    scroll_offset_dip: f32,
    /// Where the scroll bar is held, measured from its upper end.
    held_scroll_bar_at_dip: Option<f32>,
    highlighted_index: Option<usize>,
    /// Chosen only if the mouse button is also released there.
    pressed_index: Option<usize>,
    outcome: Option<MenuOutcome>,
}

enum MenuOutcome {
    Dismissed,
    Chosen(usize),
}

/// Opens a menu below `anchor`, or above it when there is no room. Blocks until it
/// closes and returns the index of the chosen entry.
pub fn show_popup_menu(
    owner: HWND,
    anchor: PhysicalRect,
    style: &MenuStyle<'_>,
    entries: &[MenuEntry],
) -> Option<usize> {
    unsafe {
        let window = create_native_window(owner).ok()?;
        let place = |position: PhysicalPoint, width, height| {
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            let _ = SetWindowPos(window, None, position.x, position.y, width, height, flags);
        };
        // Moving first makes Windows report the DPI of the right monitor.
        let anchor_corner = PhysicalPoint::new(anchor.left, anchor.top);
        place(anchor_corner, 0, 0);
        let scale = window_dpi_scale(window);
        let work_area = query_monitor_at_point(anchor_corner).work_area;

        let minimum_width = scale.physical_to_logical_length(anchor.width());
        let layout = MenuLayout::build(style.factories, entries, minimum_width);
        let length = |length_dip| scale.logical_to_physical_length(length_dip);
        let width = length(layout.width_dip);
        let height =
            length(layout.height_dip.min(MAXIMUM_HEIGHT_DIP)).min(work_area.height());
        let position = place_menu(anchor, (width, height), length(ANCHOR_GAP_DIP), work_area);
        place(position, width, height);
        apply_title_bar_theme(window, style.is_dark);
        let corners = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corners).cast(),
            size_of_val(&corners) as u32,
        );

        let mut menu = PopupMenu {
            window,
            painter: WindowPainter::new(window),
            style,
            entries,
            layout,
            scroll_offset_dip: 0.0,
            held_scroll_bar_at_dip: None,
            highlighted_index: None,
            pressed_index: None,
            outcome: None,
        };
        let is_selected =
            |entry: &MenuEntry| matches!(entry, MenuEntry::Choice { is_selected: true, .. });
        menu.highlight(entries.iter().position(is_selected));
        let menu = RefCell::new(menu);

        SetWindowLongPtrW(window, GWLP_USERDATA, &raw const menu as isize);
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
        // The menu belongs to its owner, whose title bar should not turn gray.
        draw_title_bar_as_active(owner, true);
        run_modal_loop(|| menu.borrow().outcome.is_some(), |_| false);

        SetWindowLongPtrW(window, GWLP_USERDATA, 0);
        let foreground_window = GetForegroundWindow();
        if foreground_window != window {
            draw_title_bar_as_active(owner, foreground_window == owner);
        }
        let _ = DestroyWindow(window);
        match menu.into_inner().outcome? {
            MenuOutcome::Dismissed => None,
            MenuOutcome::Chosen(index) => Some(index),
        }
    }
}

fn draw_title_bar_as_active(window: HWND, is_active: bool) {
    unsafe {
        let is_active = WPARAM(usize::from(is_active));
        SendMessageW(window, WM_NCACTIVATE, Some(is_active), Some(LPARAM(0)));
    }
}

impl PopupMenu<'_> {
    fn visible_height_dip(&self) -> f32 {
        window_dpi_scale(self.window).physical_to_logical_length(client_size_px(self.window).1)
    }

    fn scroll_bar(&self) -> Option<ScrollBar> {
        ScrollBar::try_new(self.visible_height_dip(), self.layout.height_dip)
    }

    fn scroll_to(&mut self, offset_dip: f32) {
        let maximum = self.scroll_bar().map_or(0.0, ScrollBar::maximum_offset);
        self.scroll_offset_dip = offset_dip.clamp(0.0, maximum);
        request_redraw(self.window);
    }

    /// Scrolls to the entry if necessary.
    fn highlight(&mut self, index: Option<usize>) {
        self.highlighted_index = index;
        if let Some(index) = index {
            let row = self.layout.rows[index];
            let last_offset = row.y - PADDING_DIP;
            let first_offset = row.bottom() + PADDING_DIP - self.visible_height_dip();
            self.scroll_to(self.scroll_offset_dip.max(first_offset).min(last_offset));
        }
        request_redraw(self.window);
    }

    /// Goes on from the highlighted entry and starts over at the end.
    fn highlight_next(&mut self, is_backwards: bool, is_wanted: impl Fn(&MenuEntry) -> bool) {
        let count = self.entries.len();
        let start = match (self.highlighted_index, is_backwards) {
            (Some(index), _) => index,
            (None, false) => count - 1,
            (None, true) => 0,
        };
        let next = (1..=count)
            .map(|step| if is_backwards { start + count - step } else { start + step } % count)
            .find(|&index| self.entries[index].text().is_some() && is_wanted(&self.entries[index]));
        if next.is_some() {
            self.highlight(next);
        }
    }

    fn client_point(&self, lparam: LPARAM) -> LogicalPoint {
        let scale = window_dpi_scale(self.window);
        LogicalPoint::new(
            scale.physical_to_logical_length(i32::from(lparam.0 as u16 as i16)),
            scale.physical_to_logical_length(i32::from((lparam.0 >> 16) as u16 as i16)),
        )
    }

    fn index_at(&self, lparam: LPARAM) -> Option<usize> {
        let point = self.client_point(lparam);
        let content_point = LogicalPoint::new(point.x, point.y + self.scroll_offset_dip);
        let index = self.layout.rows.iter().position(|row| row.contains(content_point))?;
        self.entries[index].text().map(|_| index)
    }

    fn finish(&mut self, outcome: MenuOutcome) {
        // Closing the window deactivates it, which must not replace a choice.
        self.outcome.get_or_insert(outcome);
        wake_modal_loop(self.window);
    }

    fn on_mouse_pressed(&mut self, lparam: LPARAM) {
        let point = self.client_point(lparam);
        match self.scroll_bar() {
            Some(bar) if point.x >= self.layout.width_dip - SCROLL_STRIP_WIDTH_DIP => {
                let held_at = bar.distance_from_thumb_top(self.scroll_offset_dip, point.y);
                self.held_scroll_bar_at_dip = Some(held_at);
                unsafe {
                    SetCapture(self.window);
                }
                self.drag_scroll_bar(lparam);
            }
            _ => self.pressed_index = self.index_at(lparam),
        }
    }

    fn drag_scroll_bar(&mut self, lparam: LPARAM) {
        if let Some(held_at) = self.held_scroll_bar_at_dip
            && let Some(bar) = self.scroll_bar()
        {
            let thumb_top = self.client_point(lparam).y - held_at;
            self.scroll_to(bar.offset_for_thumb_top(thumb_top));
        }
    }

    fn on_mouse_released(&mut self, lparam: LPARAM) {
        let pressed_index = self.pressed_index.take();
        if self.held_scroll_bar_at_dip.take().is_some() {
            unsafe {
                let _ = ReleaseCapture();
            }
        } else if let Some(index) = self.index_at(lparam)
            && pressed_index == Some(index)
        {
            self.finish(MenuOutcome::Chosen(index));
        }
    }

    fn on_mouse_moved(&mut self, lparam: LPARAM) {
        if self.held_scroll_bar_at_dip.is_some() {
            self.drag_scroll_bar(lparam);
            return;
        }
        self.set_hovered_index(self.index_at(lparam));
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

    /// Never scrolls, unlike `highlight`: the row would move away from the pointer.
    fn set_hovered_index(&mut self, index: Option<usize>) {
        if index != self.highlighted_index {
            self.highlighted_index = index;
            request_redraw(self.window);
        }
    }

    fn on_key_pressed(&mut self, key: VIRTUAL_KEY, is_repeated: bool) {
        match key {
            VK_UP | VK_DOWN => self.highlight_next(key == VK_UP, |_| true),
            VK_ESCAPE => self.finish(MenuOutcome::Dismissed),
            // The key that opened the menu may still be held down.
            VK_RETURN | VK_SPACE if !is_repeated => {
                if let Some(index) = self.highlighted_index {
                    self.finish(MenuOutcome::Chosen(index));
                }
            }
            _ => {}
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
            WM_MOUSEMOVE => self.on_mouse_moved(lparam),
            WM_MOUSELEAVE => self.set_hovered_index(None),
            WM_LBUTTONDOWN => self.on_mouse_pressed(lparam),
            WM_LBUTTONUP => self.on_mouse_released(lparam),
            WM_CAPTURECHANGED => self.held_scroll_bar_at_dip = None,
            WM_MOUSEWHEEL => {
                let steps = f32::from((wparam.0 >> 16) as u16 as i16) / WHEEL_DELTA as f32;
                self.scroll_to(self.scroll_offset_dip - steps * WHEEL_STEP_DIP);
            }
            WM_KEYDOWN => {
                let is_repeated = lparam.0 & KEY_REPEAT_FLAG != 0;
                self.on_key_pressed(VIRTUAL_KEY(wparam.0 as u16), is_repeated);
            }
            WM_CHAR => {
                let character = char::from_u32(wparam.0 as u32).filter(|it| it.is_alphanumeric());
                if let Some(character) = character {
                    self.highlight_next(false, |entry| entry.starts_with(character));
                }
            }
            // The user has clicked somewhere else.
            WM_ACTIVATE if wparam.0 as u16 == WA_INACTIVE as u16 => {
                self.finish(MenuOutcome::Dismissed);
            }
            WM_CLOSE => self.finish(MenuOutcome::Dismissed),
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn paint(&mut self) {
        let MenuStyle { factories, colors, .. } = self.style;
        let scroll_bar = self.scroll_bar();
        self.painter.paint(factories, colors.card_background, |canvas| {
            for (index, (entry, row)) in self.entries.iter().zip(&self.layout.rows).enumerate() {
                let y = row.y - self.scroll_offset_dip;
                let bounds = LogicalRect::new(row.x, y, row.width, row.height);
                let is_highlighted = self.highlighted_index == Some(index);
                let indent = self.layout.text_indent_dip;
                draw_entry(canvas, entry, bounds, indent, is_highlighted, colors);
            }
            if let Some(bar) = scroll_bar {
                bar.draw(canvas, self.scroll_offset_dip, self.layout.width_dip, colors);
            }
        });
    }
}

fn draw_entry(
    canvas: &Direct2dCanvas<'_>,
    entry: &MenuEntry,
    bounds: LogicalRect,
    text_indent_dip: f32,
    is_highlighted: bool,
    colors: &ThemeColors,
) {
    if is_highlighted {
        let color = colors.hover_background;
        canvas.fill_rounded_rectangle(bounds, ROW_CORNER_RADIUS_DIP, color);
    }
    let left = bounds.x + ROW_PADDING_DIP;
    let icon = match entry {
        MenuEntry::Separator => {
            let y = bounds.y + (bounds.height - SEPARATOR_THICKNESS_DIP) * 0.5;
            let width = bounds.width - 2.0 * ROW_PADDING_DIP;
            let line = LogicalRect::new(left, y, width, SEPARATOR_THICKNESS_DIP);
            canvas.fill_rounded_rectangle(line, 0.0, colors.separator);
            return;
        }
        MenuEntry::IconItem(glyph, _) => Some((*glyph, colors.primary_text)),
        MenuEntry::Choice { is_selected: true, .. } => Some((GLYPH_CHECK_MARK, colors.accent)),
        MenuEntry::Item(_) | MenuEntry::Choice { .. } => None,
    };
    if let Some((glyph, color)) = icon {
        let icon_bounds = LogicalRect::new(left, bounds.y, ICON_WIDTH_DIP, bounds.height);
        canvas.draw_centered_icon(glyph, icon_bounds, ICON_FONT_SIZE_DIP, color);
    }
    let text_bounds = LogicalRect::new(
        left + text_indent_dip,
        bounds.y,
        bounds.width - 2.0 * ROW_PADDING_DIP - text_indent_dip,
        bounds.height,
    );
    let (text, trailing) = entry.text_parts();
    for (text, color, alignment) in [
        (text, colors.primary_text, TextAlignment::Leading),
        (trailing, colors.secondary_text, TextAlignment::Trailing),
    ] {
        canvas.draw_text(text, text_bounds, FONT_SIZE_DIP, false, color, alignment);
    }
}

fn create_native_window(owner: HWND) -> Result<HWND> {
    unsafe {
        let module_instance = GetModuleHandleW(None)?;
        let window_class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(popup_menu_procedure),
            hInstance: module_instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: POPUP_MENU_WINDOW_CLASS_NAME,
            ..Default::default()
        };
        // Fails harmlessly from the second time on.
        RegisterClassExW(&window_class);
        CreateWindowExW(
            // The taskbar is also topmost.
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            POPUP_MENU_WINDOW_CLASS_NAME,
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            Some(owner),
            None,
            Some(module_instance.into()),
            None,
        )
    }
}

unsafe extern "system" fn popup_menu_procedure(
    window: HWND,
    message_id: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        let menu = GetWindowLongPtrW(window, GWLP_USERDATA) as *const RefCell<PopupMenu<'_>>;
        if !menu.is_null()
            && let Ok(mut menu) = (*menu).try_borrow_mut()
            && let Some(result) = menu.handle_message(message_id, wparam, lparam)
        {
            return result;
        }
        DefWindowProcW(window, message_id, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_is_as_wide_as_its_longest_entry() {
        let factories = DrawingFactories::create().expect("drawing factories");
        let width = |entries: &[MenuEntry], minimum| {
            MenuLayout::build(&factories, entries, minimum).width_dip
        };
        let short = width(&[MenuEntry::Item("Quit")], 0.0);
        let with_trailing_text = width(&[MenuEntry::Item("Quit\tCtrl + Q")], 0.0);
        assert!(with_trailing_text > short + TRAILING_TEXT_GAP_DIP);
        assert_eq!(width(&[MenuEntry::IconItem('i', "Quit")], 0.0), short + ICON_COLUMN_WIDTH_DIP);
        assert_eq!(width(&[MenuEntry::Item("Quit")], 200.0), 200.0);
        assert_eq!(width(&[MenuEntry::Item(&"long ".repeat(100))], 0.0), MAXIMUM_WIDTH_DIP);
    }

    #[test]
    fn typing_a_letter_finds_entries_in_either_case() {
        assert!(MenuEntry::Item("YouTube").starts_with('y'));
        assert!(MenuEntry::Item("Русский").starts_with('р'));
        assert!(!MenuEntry::Item("YouTube").starts_with('t'));
        assert!(!MenuEntry::Separator.starts_with('y'));
    }
}
