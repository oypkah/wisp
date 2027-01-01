//! Draws the welcome window.

use std::borrow::Cow;

use crate::constants::theme_palette::{
    GLYPH_ADD, GLYPH_CHECK_MARK, PICTURE_MEADOW, PICTURE_SKY, PICTURE_SUN, PICTURE_TEXT,
    RgbaColor, ThemeColors,
};
use crate::constants::update_constants::LATEST_NEWS_VERSION;
use crate::constants::window_identifiers::PICTURE_PRACTICE_TEXT;
use crate::domain::geometry::LogicalRect;
use crate::domain::keyboard_shortcut::{KeyboardShortcut, ShortcutPurpose};
use crate::domain::paste_button::PasteButton;
use crate::domain::result_placement::ResultPlacement;
use crate::domain::update_mode::UpdateMode;
use crate::domain::web_button::WebSite;
use crate::localization::ui_language::UiLanguage;
use crate::localization::ui_text::{SHORTCUT_PLACEHOLDER, UiText, insert_version};
use crate::rendering::direct2d_canvas::{Direct2dCanvas, TextAlignment};
use crate::rendering::form_controls::{
    draw_control_box, draw_focus_frame, draw_segment, draw_toggle, toggle_track_bounds,
};
use crate::settings::user_settings::UserSettings;
use crate::welcome::welcome_layout::{
    WelcomeCommand, WelcomeStep, assistant_card_bounds, assistant_control_bounds,
    calculation_card_bounds, choice_control_bounds, controls_of, paste_card_bounds,
};

pub const HEADER_ICON_BOUNDS: LogicalRect = LogicalRect::new(24.0, 22.0, 36.0, 36.0);
const TITLE_BOUNDS: LogicalRect = LogicalRect::new(72.0, 18.0, 324.0, 24.0);
const SUBTITLE_BOUNDS: LogicalRect = LogicalRect::new(72.0, 41.0, 324.0, 20.0);
/// The space above the practice text is where the bar opens.
const PRACTICE_CARD_BOUNDS: LogicalRect = LogicalRect::new(24.0, 76.0, 372.0, 146.0);
pub const PRACTICE_BOUNDS: LogicalRect = LogicalRect::new(36.0, 146.0, 348.0, 32.0);
const PRACTICE_HINT_BOUNDS: LogicalRect = LogicalRect::new(32.0, 186.0, 356.0, 22.0);
pub const PICTURE_CARD_BOUNDS: LogicalRect = LogicalRect::new(24.0, 234.0, 372.0, 146.0);
const PICTURE_BOUNDS: LogicalRect = LogicalRect::new(36.0, 246.0, 150.0, 122.0);
const PICTURE_SUN_BOUNDS: LogicalRect = LogicalRect::new(154.0, 256.0, 20.0, 20.0);
const PICTURE_MEADOW_BOUNDS: LogicalRect = LogicalRect::new(36.0, 338.0, 150.0, 30.0);
const PICTURE_TEXT_BOUNDS: LogicalRect = LogicalRect::new(36.0, 290.0, 150.0, 32.0);
const PICTURE_HINT_BOUNDS: LogicalRect = LogicalRect::new(200.0, 246.0, 186.0, 122.0);
/// Leaves space for five rows of websites.
const BUTTONS_NOTE_BOUNDS: LogicalRect = LogicalRect::new(24.0, 292.0, 372.0, 36.0);
pub const LOCATION_ICON_BOUNDS: LogicalRect = LogicalRect::new(24.0, 349.0, 24.0, 24.0);
const LOCATION_BOUNDS: LogicalRect = LogicalRect::new(60.0, 332.0, 336.0, 58.0);
const SETTING_PADDING_DIP: f32 = 14.0;
const SETTING_LABEL_Y_DIP: f32 = 13.0;
const SETTING_LABEL_HEIGHT_DIP: f32 = 20.0;
const SETTING_HINT_HEIGHT_DIP: f32 = 20.0;
const SETTING_TEXT_GAP_DIP: f32 = 12.0;
const SITE_ICON_WIDTH_DIP: f32 = 34.0;
const SITE_STATE_WIDTH_DIP: f32 = 30.0;
const SITE_ICON_SIZE_DIP: f32 = 15.0;
const SITE_STATE_ICON_SIZE_DIP: f32 = 12.0;
const STEP_DOT_SIZE_DIP: f32 = 7.0;
const STEP_DOT_STEP_DIP: f32 = 15.0;
const TITLE_FONT_SIZE_DIP: f32 = 17.0;
pub const PRACTICE_FONT_SIZE_DIP: f32 = 22.0;
const TEXT_FONT_SIZE_DIP: f32 = 13.0;
const HINT_FONT_SIZE_DIP: f32 = 12.0;
const CARD_CORNER_RADIUS_DIP: f32 = 8.0;
const BUTTON_CORNER_RADIUS_DIP: f32 = 6.0;

/// What the window shows besides the settings of the user.
pub struct WelcomeView {
    pub step: WelcomeStep,
    pub has_practiced: bool,
    pub has_read_screen_text: bool,
    pub hovered_command: Option<WelcomeCommand>,
    /// Set once the keyboard is used, so mouse users never see a focus frame.
    pub focused_command: Option<WelcomeCommand>,
}

impl WelcomeView {
    pub fn draw(
        &self,
        canvas: &Direct2dCanvas<'_>,
        settings: &UserSettings,
        language: UiLanguage,
        colors: &ThemeColors,
    ) {
        let text = language.text();
        let (title, subtitle) = heading_of(self.step, text);
        draw_line(canvas, title, TITLE_BOUNDS, TITLE_FONT_SIZE_DIP, true, colors.primary_text);
        draw_text_line(canvas, &subtitle, SUBTITLE_BOUNDS, colors.secondary_text);
        match self.step {
            WelcomeStep::Practice => self.draw_practice(canvas, settings, text, colors),
            WelcomeStep::Personalize => {
                draw_paste_card(canvas, settings.paste_button, text, colors);
                draw_assistant_card(canvas, text, colors);
            }
            WelcomeStep::Buttons => {
                let draw_note = |note, bounds, color| {
                    canvas.draw_wrapped_text(note, bounds, TEXT_FONT_SIZE_DIP, color);
                };
                draw_note(text.welcome_buttons_note, BUTTONS_NOTE_BOUNDS, colors.secondary_text);
                draw_note(text.welcome_location, LOCATION_BOUNDS, colors.primary_text);
            }
            WelcomeStep::News => {
                draw_paste_card(canvas, settings.paste_button, text, colors);
                draw_calculation_card(canvas, settings.calculation_placement, text, colors);
            }
        }
        for (command, bounds) in controls_of(self.step, language) {
            self.draw_control(canvas, command, bounds, settings, text, colors);
            if command == WelcomeCommand::Continue {
                self.draw_progress(canvas, bounds, colors);
            }
            if self.focused_command == Some(command) {
                draw_focus_frame(canvas, bounds, colors);
            }
        }
    }

    fn draw_practice(
        &self,
        canvas: &Direct2dCanvas<'_>,
        settings: &UserSettings,
        text: &UiText,
        colors: &ThemeColors,
    ) {
        draw_card(canvas, PRACTICE_CARD_BOUNDS, colors);
        let (hint, color) = if self.has_practiced {
            (text.welcome_practice_done, colors.primary_text)
        } else {
            (text.welcome_practice_hint, colors.secondary_text)
        };
        let alignment = TextAlignment::Center;
        canvas.draw_text(hint, PRACTICE_HINT_BOUNDS, TEXT_FONT_SIZE_DIP, false, color, alignment);

        draw_card(canvas, PICTURE_CARD_BOUNDS, colors);
        draw_picture(canvas);
        let (hint, color) = if self.has_read_screen_text {
            (text.welcome_screen_text_done.to_string(), colors.primary_text)
        } else {
            let shortcut = settings.shortcuts.get(ShortcutPurpose::ReadScreenText);
            (screen_text_hint(text, shortcut), colors.secondary_text)
        };
        canvas.draw_wrapped_text(&hint, PICTURE_HINT_BOUNDS, TEXT_FONT_SIZE_DIP, color);
    }

    fn draw_control(
        &self,
        canvas: &Direct2dCanvas<'_>,
        command: WelcomeCommand,
        bounds: LogicalRect,
        settings: &UserSettings,
        text: &UiText,
        colors: &ThemeColors,
    ) {
        let is_hovered = self.hovered_command == Some(command);
        let draw_switch = |label, hint, is_on| {
            draw_card(canvas, bounds, colors);
            draw_hover(canvas, bounds, is_hovered, colors);
            draw_setting(canvas, bounds, label, hint, is_on, colors);
        };
        match command {
            WelcomeCommand::ToggleCopyOnSelection => draw_switch(
                text.settings_copy_on_selection,
                text.settings_hint_copy_on_selection,
                settings.copies_selection,
            ),
            WelcomeCommand::SelectPasteButton(choice) => {
                let is_selected = settings.paste_button == choice;
                let name = text.paste_button_name(choice);
                draw_choice(canvas, bounds, name, is_selected, is_hovered, colors);
            }
            WelcomeCommand::SelectCalculationPlacement(placement) => {
                let is_selected = settings.calculation_placement == placement;
                let name = text.result_placement_name(placement);
                draw_choice(canvas, bounds, name, is_selected, is_hovered, colors);
            }
            WelcomeCommand::ToggleAutomaticUpdates => draw_switch(
                text.welcome_update_automatically,
                text.settings_hint_updates_automatic,
                settings.updates == UpdateMode::Automatic,
            ),
            WelcomeCommand::SelectAssistant(assistant) => {
                let is_selected = settings.assistant == assistant;
                let name = assistant.display_name();
                draw_choice(canvas, bounds, name, is_selected, is_hovered, colors);
            }
            WelcomeCommand::ToggleSite(site) => {
                draw_card(canvas, bounds, colors);
                draw_hover(canvas, bounds, is_hovered, colors);
                draw_site(canvas, bounds, site, settings.has_site_button(site), text, colors);
            }
            WelcomeCommand::GoBack => {
                draw_card(canvas, bounds, colors);
                draw_hover(canvas, bounds, is_hovered, colors);
                draw_button_label(canvas, bounds, text.welcome_back, colors.primary_text);
            }
            WelcomeCommand::Continue => {
                canvas.fill_rounded_rectangle(bounds, BUTTON_CORNER_RADIUS_DIP, colors.accent);
                draw_hover(canvas, bounds, is_hovered, colors);
                let label = continue_label(self.step, text);
                draw_button_label(canvas, bounds, label, colors.text_on_accent);
            }
        }
    }

    /// One dot for each step of the tour.
    fn draw_progress(
        &self,
        canvas: &Direct2dCanvas<'_>,
        button: LogicalRect,
        colors: &ThemeColors,
    ) {
        let Some(position) = self.step.position_in_tour() else {
            return;
        };
        for index in 0..WelcomeStep::TOUR.len() {
            let bounds = LogicalRect::new(
                HEADER_ICON_BOUNDS.x + STEP_DOT_STEP_DIP * index as f32,
                button.y + (button.height - STEP_DOT_SIZE_DIP) * 0.5,
                STEP_DOT_SIZE_DIP,
                STEP_DOT_SIZE_DIP,
            );
            let color = if index == position { colors.accent } else { colors.toggle_off };
            canvas.fill_rounded_rectangle(bounds, STEP_DOT_SIZE_DIP * 0.5, color);
        }
    }
}

fn heading_of(step: WelcomeStep, text: &UiText) -> (&'static str, Cow<'static, str>) {
    match step {
        WelcomeStep::Practice => (text.welcome_title, text.welcome_subtitle.into()),
        WelcomeStep::Personalize => {
            (text.welcome_personalize_title, text.welcome_personalize_subtitle.into())
        }
        WelcomeStep::Buttons => (text.welcome_buttons_title, text.welcome_buttons_subtitle.into()),
        WelcomeStep::News => {
            let subtitle = insert_version(text.news_subtitle, LATEST_NEWS_VERSION);
            (text.about_release_notes, subtitle.into())
        }
    }
}

fn continue_label(step: WelcomeStep, text: &UiText) -> &'static str {
    if step.next().is_some() { text.welcome_next } else { text.welcome_close }
}

fn screen_text_hint(text: &UiText, shortcut: KeyboardShortcut) -> String {
    text.welcome_screen_text_hint
        .replace(SHORTCUT_PLACEHOLDER, &shortcut.to_string())
}

fn draw_line(
    canvas: &Direct2dCanvas<'_>,
    text: &str,
    bounds: LogicalRect,
    font_size_dip: f32,
    is_bold: bool,
    color: RgbaColor,
) {
    canvas.draw_text(text, bounds, font_size_dip, is_bold, color, TextAlignment::Leading);
}

fn draw_text_line(
    canvas: &Direct2dCanvas<'_>,
    text: &str,
    bounds: LogicalRect,
    color: RgbaColor,
) {
    draw_line(canvas, text, bounds, TEXT_FONT_SIZE_DIP, false, color);
}

fn draw_button_label(
    canvas: &Direct2dCanvas<'_>,
    bounds: LogicalRect,
    text: &str,
    color: RgbaColor,
) {
    canvas.draw_text(text, bounds, TEXT_FONT_SIZE_DIP, false, color, TextAlignment::Center);
}

fn draw_card(canvas: &Direct2dCanvas<'_>, bounds: LogicalRect, colors: &ThemeColors) {
    canvas.fill_rounded_rectangle(bounds, CARD_CORNER_RADIUS_DIP, colors.card_background);
}

fn draw_hover(
    canvas: &Direct2dCanvas<'_>,
    bounds: LogicalRect,
    is_hovered: bool,
    colors: &ThemeColors,
) {
    if is_hovered {
        canvas.fill_rounded_rectangle(bounds, BUTTON_CORNER_RADIUS_DIP, colors.hover_background);
    }
}

/// The label and the line below it, which end before the switch.
fn switch_text_bounds(card: LogicalRect) -> (LogicalRect, LogicalRect) {
    setting_text_bounds(card, toggle_track_bounds(card).x - SETTING_TEXT_GAP_DIP)
}

/// The label and the line below it, which have the whole width.
fn choice_text_bounds(card: LogicalRect) -> (LogicalRect, LogicalRect) {
    setting_text_bounds(card, card.right() - SETTING_PADDING_DIP)
}

fn setting_text_bounds(card: LogicalRect, right_dip: f32) -> (LogicalRect, LogicalRect) {
    let x = card.x + SETTING_PADDING_DIP;
    let y = card.y + SETTING_LABEL_Y_DIP;
    let width = right_dip - x;
    let label = LogicalRect::new(x, y, width, SETTING_LABEL_HEIGHT_DIP);
    (label, LogicalRect::new(x, label.bottom(), width, SETTING_HINT_HEIGHT_DIP))
}

fn draw_setting(
    canvas: &Direct2dCanvas<'_>,
    card: LogicalRect,
    label: &str,
    hint: &str,
    is_on: bool,
    colors: &ThemeColors,
) {
    draw_setting_text(canvas, switch_text_bounds(card), label, hint, colors);
    draw_toggle(canvas, card, is_on, colors);
}

fn draw_setting_text(
    canvas: &Direct2dCanvas<'_>,
    (label_bounds, hint_bounds): (LogicalRect, LogicalRect),
    label: &str,
    hint: &str,
    colors: &ThemeColors,
) {
    draw_text_line(canvas, label, label_bounds, colors.primary_text);
    canvas.draw_wrapped_text(hint, hint_bounds, HINT_FONT_SIZE_DIP, colors.secondary_text);
}

fn draw_paste_card(
    canvas: &Direct2dCanvas<'_>,
    selected: Option<PasteButton>,
    text: &UiText,
    colors: &ThemeColors,
) {
    let hint = text.mouse_paste_hint(selected);
    draw_choice_card(canvas, paste_card_bounds(), text.settings_mouse_paste, hint, colors);
}

fn draw_calculation_card(
    canvas: &Direct2dCanvas<'_>,
    selected: ResultPlacement,
    text: &UiText,
    colors: &ThemeColors,
) {
    let label = text.settings_write_calculation;
    draw_choice_card(canvas, calculation_card_bounds(), label, selected.example(), colors);
}

fn draw_choice_card(
    canvas: &Direct2dCanvas<'_>,
    card: LogicalRect,
    label: &str,
    hint: &str,
    colors: &ThemeColors,
) {
    draw_card(canvas, card, colors);
    draw_setting_text(canvas, choice_text_bounds(card), label, hint, colors);
    draw_control_box(canvas, choice_control_bounds(card), false, colors);
}

fn assistant_label_bounds() -> LogicalRect {
    let card = assistant_card_bounds();
    let x = card.x + SETTING_PADDING_DIP;
    let width = assistant_control_bounds().x - SETTING_TEXT_GAP_DIP * 0.5 - x;
    LogicalRect::new(x, card.y, width, card.height)
}

fn draw_assistant_card(canvas: &Direct2dCanvas<'_>, text: &UiText, colors: &ThemeColors) {
    draw_card(canvas, assistant_card_bounds(), colors);
    let label_bounds = assistant_label_bounds();
    draw_text_line(canvas, text.settings_assistant, label_bounds, colors.primary_text);
    draw_control_box(canvas, assistant_control_bounds(), false, colors);
}

fn draw_choice(
    canvas: &Direct2dCanvas<'_>,
    bounds: LogicalRect,
    name: &str,
    is_selected: bool,
    is_hovered: bool,
    colors: &ThemeColors,
) {
    draw_segment(canvas, bounds, name, TEXT_FONT_SIZE_DIP, is_selected, is_hovered, colors);
}

fn site_name_bounds(card: LogicalRect) -> LogicalRect {
    let width = card.width - SITE_ICON_WIDTH_DIP - SITE_STATE_WIDTH_DIP;
    LogicalRect::new(card.x + SITE_ICON_WIDTH_DIP, card.y, width, card.height)
}

fn draw_site(
    canvas: &Direct2dCanvas<'_>,
    card: LogicalRect,
    site: WebSite,
    is_added: bool,
    text: &UiText,
    colors: &ThemeColors,
) {
    let icon_bounds = LogicalRect::new(card.x, card.y, SITE_ICON_WIDTH_DIP, card.height);
    canvas.draw_centered_icon(site.icon(), icon_bounds, SITE_ICON_SIZE_DIP, colors.primary_text);
    let name_bounds = site_name_bounds(card);
    draw_text_line(canvas, site.name(text), name_bounds, colors.primary_text);
    let state_bounds =
        LogicalRect::new(name_bounds.right(), card.y, SITE_STATE_WIDTH_DIP, card.height);
    let (glyph, color) = if is_added {
        (GLYPH_CHECK_MARK, colors.accent)
    } else {
        (GLYPH_ADD, colors.secondary_text)
    };
    canvas.draw_centered_icon(glyph, state_bounds, SITE_STATE_ICON_SIZE_DIP, color);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::keyboard_shortcut::ShortcutAssignments;
    use crate::rendering::direct2d_canvas::{
        measure_single_line_text_width_dip, measure_wrapped_text_height_dip,
    };
    use crate::rendering::graphics_device::DrawingFactories;

    #[test]
    fn every_hint_names_the_shortcut() {
        let shortcut = ShortcutAssignments::default().get(ShortcutPurpose::ReadScreenText);
        for language in UiLanguage::ALL {
            let hint = screen_text_hint(language.text(), shortcut);
            assert!(hint.contains(&shortcut.to_string()), "{language:?}: {hint}");
        }
    }

    #[test]
    fn the_websites_end_above_the_note() {
        for (command, bounds) in controls_of(WelcomeStep::Buttons, UiLanguage::Turkish) {
            let is_site = matches!(command, WelcomeCommand::ToggleSite(_));
            assert!(!is_site || bounds.bottom() < BUTTONS_NOTE_BOUNDS.y, "{command:?}");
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
            let (label_bounds, hint_bounds) = switch_text_bounds(assistant_card_bounds());
            let (paste_label_bounds, paste_hint_bounds) =
                choice_text_bounds(paste_card_bounds());
            let mut lines = vec![
                (text.welcome_practice_hint, PRACTICE_HINT_BOUNDS.width),
                (text.welcome_practice_done, PRACTICE_HINT_BOUNDS.width),
                (text.settings_copy_on_selection, label_bounds.width),
                (text.settings_mouse_paste, paste_label_bounds.width),
                (text.settings_write_calculation, paste_label_bounds.width),
                (text.welcome_update_automatically, label_bounds.width),
                (text.settings_assistant, assistant_label_bounds().width),
            ];
            let mut titles = Vec::new();
            for step in
                [WelcomeStep::Practice, WelcomeStep::Personalize, WelcomeStep::Buttons, WelcomeStep::News]
            {
                titles.push(heading_of(step, text));
                for (command, bounds) in controls_of(step, *language) {
                    match command {
                        WelcomeCommand::GoBack => lines.push((text.welcome_back, bounds.width)),
                        WelcomeCommand::Continue => {
                            lines.push((continue_label(step, text), bounds.width));
                        }
                        WelcomeCommand::SelectPasteButton(choice) => {
                            lines.push((text.paste_button_name(choice), bounds.width));
                        }
                        WelcomeCommand::SelectCalculationPlacement(placement) => {
                            lines.push((text.result_placement_name(placement), bounds.width));
                        }
                        WelcomeCommand::ToggleSite(site) => {
                            lines.push((site.name(text), site_name_bounds(bounds).width));
                        }
                        _ => {}
                    }
                }
            }
            lines.extend(titles.iter().map(|(_, subtitle)| (&**subtitle, SUBTITLE_BOUNDS.width)));
            let measured = lines
                .into_iter()
                .map(|(label, width)| (label, width, TEXT_FONT_SIZE_DIP, false))
                .chain(titles.iter().map(|(title, _)| {
                    (*title, TITLE_BOUNDS.width, TITLE_FONT_SIZE_DIP, true)
                }));
            for (label, available, font_size, is_bold) in measured {
                let width =
                    measure_single_line_text_width_dip(&factories, label, font_size, is_bold);
                if width > available {
                    overflows.push(format!("{language:?}: {label:?} {width} > {available}"));
                }
            }
            for (label, bounds, font_size) in [
                (text.welcome_location.to_string(), LOCATION_BOUNDS, TEXT_FONT_SIZE_DIP),
                (text.welcome_buttons_note.to_string(), BUTTONS_NOTE_BOUNDS, TEXT_FONT_SIZE_DIP),
                (screen_text_hint(text, longest_shortcut), PICTURE_HINT_BOUNDS, TEXT_FONT_SIZE_DIP),
                (text.welcome_screen_text_done.to_string(), PICTURE_HINT_BOUNDS, TEXT_FONT_SIZE_DIP),
                (text.settings_hint_copy_on_selection.to_string(), hint_bounds, HINT_FONT_SIZE_DIP),
                (text.settings_hint_mouse_paste.to_string(), paste_hint_bounds, HINT_FONT_SIZE_DIP),
                (text.settings_hint_right_button_paste.to_string(), paste_hint_bounds, HINT_FONT_SIZE_DIP),
                (text.settings_hint_updates_automatic.to_string(), hint_bounds, HINT_FONT_SIZE_DIP),
            ] {
                let height =
                    measure_wrapped_text_height_dip(&factories, &label, font_size, bounds.width);
                if height > bounds.height {
                    overflows.push(format!("{language:?}: {label:?} {height} > {}", bounds.height));
                }
            }
        }
        assert!(overflows.is_empty(), "{}", overflows.join("\n"));
    }
}
