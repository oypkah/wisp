//! Places every element of the settings window and maps points to commands.

use crate::actions::action_registry::ActionSummary;
use crate::constants::theme_palette::GLYPH_APPLICATION;
use crate::domain::geometry::{LogicalPoint, LogicalRect};
use crate::localization::ui_language::LanguagePreference;
use crate::localization::ui_text::UiText;
use crate::settings::user_settings::{ThemePreference, UserSettings};

pub const WINDOW_WIDTH_DIP: f32 = 420.0;
const OUTER_PADDING_DIP: f32 = 18.0;
const SECTION_TITLE_HEIGHT_DIP: f32 = 28.0;
const SECTION_GAP_DIP: f32 = 12.0;
const ROW_HEIGHT_DIP: f32 = 38.0;
const ROW_PADDING_DIP: f32 = 14.0;
const SEGMENT_WIDTH_DIP: f32 = 68.0;
const SEGMENT_HEIGHT_DIP: f32 = 26.0;
const DROPDOWN_WIDTH_DIP: f32 = 232.0;
const DROPDOWN_HEIGHT_DIP: f32 = 28.0;
const REMOVE_BUTTON_SIZE_DIP: f32 = 26.0;
const ADD_BUTTON_WIDTH_DIP: f32 = 190.0;
const ADD_BUTTON_HEIGHT_DIP: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsCommand {
    ToggleStartup,
    ChooseLanguage,
    SelectTheme(ThemePreference),
    ToggleAction(&'static str),
    RemoveApplication(usize),
    AddApplication,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ElementVisual {
    SectionTitle(&'static str),
    Card,
    Label { glyph: Option<char>, text: String },
    Hint(&'static str),
    /// Covers its whole row, so clicking the label works too.
    Toggle { is_on: bool },
    Dropdown(String),
    Segment { text: &'static str, is_selected: bool },
    RemoveButton,
    AddButton(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsElement {
    pub bounds: LogicalRect,
    pub visual: ElementVisual,
    pub command: Option<SettingsCommand>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsLayout {
    pub elements: Vec<SettingsElement>,
    pub content_height_dip: f32,
}

impl SettingsLayout {
    pub fn build(
        settings: &UserSettings,
        actions: &[ActionSummary],
        starts_with_windows: bool,
        text: &'static UiText,
    ) -> Self {
        let mut builder = LayoutBuilder::new(text);

        builder.begin_section(text.settings_section_general, 3);
        builder.add_toggle_row(
            None,
            text.settings_start_with_windows,
            starts_with_windows,
            SettingsCommand::ToggleStartup,
        );
        builder.add_language_row(settings.language);
        builder.add_theme_row(settings.theme);

        builder.begin_section(text.settings_section_buttons, actions.len());
        for action in actions {
            builder.add_toggle_row(
                Some(action.glyph),
                action.label,
                settings.is_action_enabled(action.identifier),
                SettingsCommand::ToggleAction(action.identifier),
            );
        }

        let excluded = settings.excluded_applications();
        builder.begin_section(text.settings_section_excluded, excluded.len().max(1));
        if excluded.is_empty() {
            let row = builder.next_row();
            let hint = ElementVisual::Hint(text.settings_no_excluded_applications);
            builder.add(row, hint, None);
        }
        for (index, name) in excluded.iter().enumerate() {
            builder.add_application_row(index, name);
        }
        builder.add_application_button();
        builder.finish()
    }

    pub fn interactive_index_at(&self, point: LogicalPoint) -> Option<usize> {
        self.elements
            .iter()
            .position(|element| element.command.is_some() && element.bounds.contains(point))
    }

    /// Next element for the `Tab` key, wrapping around at the ends.
    pub fn next_focus(&self, current: Option<usize>, is_backwards: bool) -> Option<usize> {
        let interactive: Vec<usize> = (0..self.elements.len())
            .filter(|&index| self.elements[index].command.is_some())
            .collect();
        let position = current.and_then(|current| interactive.iter().position(|&i| i == current));
        let count = interactive.len();
        let next = match (position, is_backwards) {
            (Some(position), false) => (position + 1) % count,
            (Some(position), true) => (position + count - 1) % count,
            (None, false) => 0,
            (None, true) => count.checked_sub(1)?,
        };
        interactive.get(next).copied()
    }
}

struct LayoutBuilder {
    text: &'static UiText,
    elements: Vec<SettingsElement>,
    cursor_y_dip: f32,
}

impl LayoutBuilder {
    fn new(text: &'static UiText) -> Self {
        Self {
            text,
            elements: Vec::new(),
            cursor_y_dip: 0.0,
        }
    }

    fn add(
        &mut self,
        bounds: LogicalRect,
        visual: ElementVisual,
        command: Option<SettingsCommand>,
    ) {
        self.elements.push(SettingsElement {
            bounds,
            visual,
            command,
        });
    }

    fn begin_section(&mut self, title: &'static str, row_count: usize) {
        self.cursor_y_dip += SECTION_GAP_DIP;
        let width = WINDOW_WIDTH_DIP - 2.0 * OUTER_PADDING_DIP;
        let title_bounds = LogicalRect::new(
            OUTER_PADDING_DIP,
            self.cursor_y_dip,
            width,
            SECTION_TITLE_HEIGHT_DIP,
        );
        self.add(title_bounds, ElementVisual::SectionTitle(title), None);
        self.cursor_y_dip += SECTION_TITLE_HEIGHT_DIP;

        let card_height = ROW_HEIGHT_DIP * row_count as f32;
        let card_bounds =
            LogicalRect::new(OUTER_PADDING_DIP, self.cursor_y_dip, width, card_height);
        self.add(card_bounds, ElementVisual::Card, None);
    }

    fn next_row(&mut self) -> LogicalRect {
        let row = LogicalRect::new(
            OUTER_PADDING_DIP,
            self.cursor_y_dip,
            WINDOW_WIDTH_DIP - 2.0 * OUTER_PADDING_DIP,
            ROW_HEIGHT_DIP,
        );
        self.cursor_y_dip += ROW_HEIGHT_DIP;
        row
    }

    fn add_label(&mut self, row: LogicalRect, glyph: Option<char>, text: &str) {
        let bounds = LogicalRect::new(
            row.x + ROW_PADDING_DIP,
            row.y,
            row.width - 2.0 * ROW_PADDING_DIP,
            row.height,
        );
        let text = text.to_string();
        self.add(bounds, ElementVisual::Label { glyph, text }, None);
    }

    fn add_toggle_row(
        &mut self,
        glyph: Option<char>,
        label: &str,
        is_on: bool,
        command: SettingsCommand,
    ) {
        let row = self.next_row();
        self.add(row, ElementVisual::Toggle { is_on }, Some(command));
        self.add_label(row, glyph, label);
    }

    fn add_language_row(&mut self, preference: LanguagePreference) {
        let row = self.next_row();
        self.add_label(row, None, self.text.settings_language);
        let bounds = LogicalRect::new(
            row.right() - ROW_PADDING_DIP - DROPDOWN_WIDTH_DIP,
            row.y + (row.height - DROPDOWN_HEIGHT_DIP) * 0.5,
            DROPDOWN_WIDTH_DIP,
            DROPDOWN_HEIGHT_DIP,
        );
        let language_name = self.text.language_name;
        let chosen = match preference {
            LanguagePreference::System => {
                format!("{} ({language_name})", self.text.settings_language_system)
            }
            LanguagePreference::Fixed(_) => language_name.to_string(),
        };
        let visual = ElementVisual::Dropdown(chosen);
        self.add(bounds, visual, Some(SettingsCommand::ChooseLanguage));
    }

    fn add_theme_row(&mut self, selected: ThemePreference) {
        let row = self.next_row();
        self.add_label(row, None, self.text.settings_theme);
        let options = [
            (self.text.settings_theme_system, ThemePreference::System),
            (self.text.settings_theme_light, ThemePreference::Light),
            (self.text.settings_theme_dark, ThemePreference::Dark),
        ];
        let first_x =
            row.right() - ROW_PADDING_DIP - SEGMENT_WIDTH_DIP * options.len() as f32;
        for (index, (text, preference)) in options.into_iter().enumerate() {
            let bounds = LogicalRect::new(
                first_x + SEGMENT_WIDTH_DIP * index as f32,
                row.y + (row.height - SEGMENT_HEIGHT_DIP) * 0.5,
                SEGMENT_WIDTH_DIP,
                SEGMENT_HEIGHT_DIP,
            );
            let visual = ElementVisual::Segment {
                text,
                is_selected: preference == selected,
            };
            self.add(bounds, visual, Some(SettingsCommand::SelectTheme(preference)));
        }
    }

    fn add_application_row(&mut self, index: usize, name: &str) {
        let row = self.next_row();
        self.add_label(row, Some(GLYPH_APPLICATION), name);
        let bounds = LogicalRect::new(
            row.right() - ROW_PADDING_DIP - REMOVE_BUTTON_SIZE_DIP,
            row.y + (row.height - REMOVE_BUTTON_SIZE_DIP) * 0.5,
            REMOVE_BUTTON_SIZE_DIP,
            REMOVE_BUTTON_SIZE_DIP,
        );
        let command = SettingsCommand::RemoveApplication(index);
        self.add(bounds, ElementVisual::RemoveButton, Some(command));
    }

    fn add_application_button(&mut self) {
        self.cursor_y_dip += SECTION_GAP_DIP;
        let bounds = LogicalRect::new(
            OUTER_PADDING_DIP,
            self.cursor_y_dip,
            ADD_BUTTON_WIDTH_DIP,
            ADD_BUTTON_HEIGHT_DIP,
        );
        let visual = ElementVisual::AddButton(self.text.settings_add_application);
        self.add(bounds, visual, Some(SettingsCommand::AddApplication));
        self.cursor_y_dip += ADD_BUTTON_HEIGHT_DIP;
    }

    fn finish(self) -> SettingsLayout {
        SettingsLayout {
            elements: self.elements,
            content_height_dip: self.cursor_y_dip + OUTER_PADDING_DIP,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::localization::english::ENGLISH;

    const ACTIONS: [ActionSummary; 1] = [ActionSummary {
        identifier: "copy_text",
        label: "Copy",
        glyph: 'c',
    }];

    fn command_at_center_of(
        layout: &SettingsLayout,
        command: SettingsCommand,
    ) -> Option<SettingsCommand> {
        let bounds = layout
            .elements
            .iter()
            .find(|element| element.command == Some(command))?
            .bounds;
        let center = LogicalPoint::new(
            bounds.x + bounds.width * 0.5,
            bounds.y + bounds.height * 0.5,
        );
        layout.elements[layout.interactive_index_at(center)?].command
    }

    #[test]
    fn every_command_is_reachable_by_mouse() {
        let mut settings = UserSettings::default();
        settings.exclude_application("KeePass.exe");
        settings.exclude_application("Photoshop.exe");
        let layout = SettingsLayout::build(&settings, &ACTIONS, false, &ENGLISH);
        for command in [
            SettingsCommand::ToggleStartup,
            SettingsCommand::ChooseLanguage,
            SettingsCommand::SelectTheme(ThemePreference::Dark),
            SettingsCommand::ToggleAction("copy_text"),
            SettingsCommand::RemoveApplication(1),
            SettingsCommand::AddApplication,
        ] {
            assert_eq!(command_at_center_of(&layout, command), Some(command));
        }
    }

    #[test]
    fn tab_visits_every_control_and_wraps_around() {
        let layout = SettingsLayout::build(&UserSettings::default(), &ACTIONS, false, &ENGLISH);
        let command = |index: Option<usize>| index.and_then(|index| layout.elements[index].command);

        let first = layout.next_focus(None, false);
        assert_eq!(command(first), Some(SettingsCommand::ToggleStartup));
        let last = layout.next_focus(first, true);
        assert_eq!(command(last), Some(SettingsCommand::AddApplication));
        assert_eq!(layout.next_focus(last, false), first);
    }
}
