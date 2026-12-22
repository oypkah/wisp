//! Places every element of the settings window and maps points to commands.

use crate::actions::action_registry::ActionSummary;
use crate::constants::theme_palette::{ACCENT_PRESETS, GLYPH_APPLICATION, RgbaColor};
use crate::domain::ai_assistant::AiAssistant;
use crate::domain::geometry::{LogicalPoint, LogicalRect};
use crate::domain::keyboard_shortcut::KeyboardShortcut;
use crate::localization::ui_language::LanguagePreference;
use crate::localization::ui_text::{UiText, insert_version};
use crate::rendering::form_controls::{choice_area, control_bounds, split_evenly};
use crate::settings::user_settings::{AccentPreference, ThemePreference, UserSettings};
use crate::update::updater::UpdateState;

pub const WINDOW_WIDTH_DIP: f32 = 460.0;
const OUTER_PADDING_DIP: f32 = 18.0;
const SECTION_TITLE_HEIGHT_DIP: f32 = 28.0;
const SECTION_GAP_DIP: f32 = 12.0;
/// Rows with a boxed control need more space than the rows of a list.
const SETTING_ROW_HEIGHT_DIP: f32 = 46.0;
const LIST_ROW_HEIGHT_DIP: f32 = 36.0;
const ROW_PADDING_DIP: f32 = 14.0;
const GRIP_WIDTH_DIP: f32 = 20.0;
const ACTION_LABEL_INDENT_DIP: f32 = 12.0;
const SWATCH_WIDTH_DIP: f32 = 19.0;
const SWATCH_GROUP_GAP_DIP: f32 = 6.0;
const REMOVE_BUTTON_SIZE_DIP: f32 = 26.0;
const ADD_BUTTON_WIDTH_DIP: f32 = 190.0;
const ADD_BUTTON_HEIGHT_DIP: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsCommand {
    InstallUpdate,
    ToggleStartup,
    ToggleUpdateCheck,
    RecordShortcut,
    SelectAssistant(AiAssistant),
    ChooseLanguage,
    SelectTheme(ThemePreference),
    SelectAccent(AccentPreference),
    ChooseCustomAccent,
    ToggleAction(&'static str),
    RemoveApplication(usize),
    AddApplication,
}

/// What the window shows besides the settings of the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemState {
    pub starts_with_windows: bool,
    pub update: UpdateState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutFieldState {
    Idle,
    /// Waits for the keys of a new shortcut.
    Waiting,
    /// Still waits, after keys that would get in the way of typing.
    Rejected,
}

impl ShortcutFieldState {
    pub const fn is_recording(self) -> bool {
        matches!(self, Self::Waiting | Self::Rejected)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ElementVisual {
    SectionTitle(&'static str),
    Card,
    Label { glyph: Option<char>, text: String },
    Hint(&'static str),
    /// Covers its whole row, so clicking the label works too.
    Toggle { is_on: bool },
    /// Shows that the row can be dragged to another place.
    DragGrip,
    Dropdown(String),
    ShortcutField { text: String, is_recording: bool },
    /// Surrounds choices that belong together.
    ChoiceBox,
    Segment { text: &'static str, is_selected: bool },
    /// Without a color, it offers to pick one.
    Swatch { color: Option<RgbaColor>, is_selected: bool },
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
        system_state: SystemState,
        shortcut_field_state: ShortcutFieldState,
        text: &'static UiText,
    ) -> Self {
        let mut builder = LayoutBuilder::new(text);

        builder.add_update_card(system_state.update);

        builder.begin_section(text.settings_section_general, 4, SETTING_ROW_HEIGHT_DIP);
        builder.add_toggle_row(
            text.settings_start_with_windows,
            system_state.starts_with_windows,
            SettingsCommand::ToggleStartup,
        );
        builder.add_toggle_row(
            text.settings_check_for_updates,
            !settings.is_update_check_disabled,
            SettingsCommand::ToggleUpdateCheck,
        );
        builder.add_shortcut_row(settings.screen_text_shortcut, shortcut_field_state);
        builder.add_assistant_row(settings.assistant);

        builder.begin_section(text.settings_section_appearance, 3, SETTING_ROW_HEIGHT_DIP);
        builder.add_language_row(settings.language);
        builder.add_theme_row(settings.theme);
        builder.add_accent_row(settings.accent);

        builder.begin_section(text.settings_section_buttons, actions.len(), LIST_ROW_HEIGHT_DIP);
        for action in actions {
            builder.add_action_row(action, settings.is_action_enabled(action.identifier));
        }

        let excluded = settings.excluded_applications();
        let excluded_row_count = excluded.len().max(1);
        builder.begin_section(
            text.settings_section_excluded,
            excluded_row_count,
            LIST_ROW_HEIGHT_DIP,
        );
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

    fn action_rows(&self) -> impl Iterator<Item = (&'static str, LogicalRect)> {
        self.elements.iter().filter_map(|element| match element.command {
            Some(SettingsCommand::ToggleAction(identifier)) => Some((identifier, element.bounds)),
            _ => None,
        })
    }

    pub fn listed_actions(&self) -> Vec<&'static str> {
        self.action_rows().map(|(identifier, _)| identifier).collect()
    }

    pub fn is_drag_grip_at(&self, point: LogicalPoint) -> bool {
        self.elements
            .iter()
            .any(|element| element.visual == ElementVisual::DragGrip && element.bounds.contains(point))
    }

    /// Position in the list of actions, limited to its first and last row.
    pub fn action_position_at(&self, y_dip: f32) -> usize {
        self.action_rows()
            .skip(1)
            .take_while(|(_, bounds)| bounds.y <= y_dip)
            .count()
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
    /// Belongs to the section begun last.
    row_height_dip: f32,
}

impl LayoutBuilder {
    fn new(text: &'static UiText) -> Self {
        Self {
            text,
            elements: Vec::new(),
            cursor_y_dip: 0.0,
            row_height_dip: LIST_ROW_HEIGHT_DIP,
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

    fn begin_section(&mut self, title: &'static str, row_count: usize, row_height_dip: f32) {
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
        self.begin_card(row_count, row_height_dip);
    }

    fn begin_card(&mut self, row_count: usize, row_height_dip: f32) {
        self.row_height_dip = row_height_dip;
        let width = WINDOW_WIDTH_DIP - 2.0 * OUTER_PADDING_DIP;
        let card_height = row_height_dip * row_count as f32;
        let card_bounds =
            LogicalRect::new(OUTER_PADDING_DIP, self.cursor_y_dip, width, card_height);
        self.add(card_bounds, ElementVisual::Card, None);
    }

    fn next_row(&mut self) -> LogicalRect {
        let row = LogicalRect::new(
            OUTER_PADDING_DIP,
            self.cursor_y_dip,
            WINDOW_WIDTH_DIP - 2.0 * OUTER_PADDING_DIP,
            self.row_height_dip,
        );
        self.cursor_y_dip += self.row_height_dip;
        row
    }

    /// Stands above everything else, but only while there is an update.
    fn add_update_card(&mut self, update: UpdateState) {
        if update == UpdateState::NoneKnown {
            return;
        }
        self.cursor_y_dip += OUTER_PADDING_DIP;
        self.begin_card(1, SETTING_ROW_HEIGHT_DIP);
        if let UpdateState::Available(version) = update {
            let label = insert_version(self.text.settings_update_available, version);
            let bounds = self.add_setting_row(&label);
            let button = ElementVisual::Segment {
                text: self.text.settings_install_update,
                is_selected: true,
            };
            self.add(bounds, button, Some(SettingsCommand::InstallUpdate));
        } else {
            let row = self.next_row();
            self.add_label(row, None, self.text.settings_update_downloading);
        }
    }

    /// Adds a row with a label and returns the place of its control.
    fn add_setting_row(&mut self, label: &str) -> LogicalRect {
        let row = self.next_row();
        self.add_label(row, None, label);
        control_bounds(row, row.right() - ROW_PADDING_DIP)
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

    fn add_toggle_row(&mut self, label: &str, is_on: bool, command: SettingsCommand) {
        let row = self.next_row();
        self.add(row, ElementVisual::Toggle { is_on }, Some(command));
        self.add_label(row, None, label);
    }

    fn add_action_row(&mut self, action: &ActionSummary, is_on: bool) {
        let row = self.next_row();
        let command = SettingsCommand::ToggleAction(action.identifier);
        self.add(row, ElementVisual::Toggle { is_on }, Some(command));
        let grip = LogicalRect::new(row.x, row.y, GRIP_WIDTH_DIP, row.height);
        self.add(grip, ElementVisual::DragGrip, None);
        let label_row = LogicalRect::new(
            row.x + ACTION_LABEL_INDENT_DIP,
            row.y,
            row.width - ACTION_LABEL_INDENT_DIP,
            row.height,
        );
        self.add_label(label_row, Some(action.glyph), action.label);
    }

    fn add_shortcut_row(&mut self, shortcut: KeyboardShortcut, state: ShortcutFieldState) {
        let bounds = self.add_setting_row(self.text.label_read_screen_text);
        let visual = ElementVisual::ShortcutField {
            text: match state {
                ShortcutFieldState::Idle => shortcut.to_string(),
                ShortcutFieldState::Waiting => self.text.settings_shortcut_prompt.to_string(),
                ShortcutFieldState::Rejected => self.text.settings_shortcut_rejected.to_string(),
            },
            is_recording: state.is_recording(),
        };
        self.add(bounds, visual, Some(SettingsCommand::RecordShortcut));
    }

    fn add_language_row(&mut self, preference: LanguagePreference) {
        let bounds = self.add_setting_row(self.text.settings_language);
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

    /// Each option consists of its text, whether it is selected, and its command.
    fn add_segments_row<const COUNT: usize>(
        &mut self,
        label: &str,
        options: [(&'static str, bool, SettingsCommand); COUNT],
    ) {
        let control = self.add_setting_row(label);
        self.add(control, ElementVisual::ChoiceBox, None);
        let places = split_evenly::<COUNT>(choice_area(control));
        for ((text, is_selected, command), bounds) in options.into_iter().zip(places) {
            self.add(bounds, ElementVisual::Segment { text, is_selected }, Some(command));
        }
    }

    fn add_assistant_row(&mut self, selected: AiAssistant) {
        let options = AiAssistant::ALL.map(|assistant| {
            let command = SettingsCommand::SelectAssistant(assistant);
            (assistant.display_name(), assistant == selected, command)
        });
        self.add_segments_row(self.text.settings_assistant, options);
    }

    fn add_theme_row(&mut self, selected: ThemePreference) {
        let options = [
            (self.text.settings_theme_system, ThemePreference::System),
            (self.text.settings_theme_light, ThemePreference::Light),
            (self.text.settings_theme_dark, ThemePreference::Dark),
        ]
        .map(|(text, theme)| (text, theme == selected, SettingsCommand::SelectTheme(theme)));
        self.add_segments_row(self.text.settings_theme, options);
    }

    fn add_accent_row(&mut self, selected: AccentPreference) {
        let control = self.add_setting_row(self.text.settings_accent);
        self.add(control, ElementVisual::ChoiceBox, None);
        let area = choice_area(control);

        let presets = ACCENT_PRESETS.map(AccentPreference::Fixed);
        let custom_color = match selected {
            AccentPreference::Fixed(color) if !presets.contains(&selected) => Some(color),
            _ => None,
        };
        let swatch_count = presets.len() + 1;
        let first_swatch_x = area.right() - SWATCH_WIDTH_DIP * swatch_count as f32;
        let segment_width = first_swatch_x - SWATCH_GROUP_GAP_DIP - area.x;
        let segment_bounds = LogicalRect::new(area.x, area.y, segment_width, area.height);
        let segment = ElementVisual::Segment {
            text: self.text.settings_theme_system,
            is_selected: selected == AccentPreference::System,
        };
        let follow_windows = SettingsCommand::SelectAccent(AccentPreference::System);
        self.add(segment_bounds, segment, Some(follow_windows));

        let preset_swatches = ACCENT_PRESETS.map(|color| {
            let preference = AccentPreference::Fixed(color);
            let visual = ElementVisual::Swatch {
                color: Some(color),
                is_selected: preference == selected,
            };
            (visual, SettingsCommand::SelectAccent(preference))
        });
        let custom_swatch = ElementVisual::Swatch {
            color: custom_color,
            is_selected: custom_color.is_some(),
        };
        let swatches = preset_swatches
            .into_iter()
            .chain([(custom_swatch, SettingsCommand::ChooseCustomAccent)]);
        for (index, (visual, command)) in swatches.enumerate() {
            let bounds = LogicalRect::new(
                first_swatch_x + SWATCH_WIDTH_DIP * index as f32,
                area.y,
                SWATCH_WIDTH_DIP,
                area.height,
            );
            self.add(bounds, visual, Some(command));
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
    use crate::update::release::ReleaseVersion;

    const NOTHING_NEW: SystemState = SystemState {
        starts_with_windows: false,
        update: UpdateState::NoneKnown,
    };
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
        let version = ReleaseVersion::parse("1.2.3").expect("a version");
        let system_state = SystemState {
            update: UpdateState::Available(version),
            ..NOTHING_NEW
        };
        let layout = SettingsLayout::build(&settings, &ACTIONS, system_state, ShortcutFieldState::Idle, &ENGLISH);
        for command in [
            SettingsCommand::InstallUpdate,
            SettingsCommand::ToggleStartup,
            SettingsCommand::ToggleUpdateCheck,
            SettingsCommand::RecordShortcut,
            SettingsCommand::SelectAssistant(AiAssistant::Claude),
            SettingsCommand::ChooseLanguage,
            SettingsCommand::SelectTheme(ThemePreference::Dark),
            SettingsCommand::SelectAccent(AccentPreference::System),
            SettingsCommand::SelectAccent(AccentPreference::Fixed(ACCENT_PRESETS[0])),
            SettingsCommand::ChooseCustomAccent,
            SettingsCommand::ToggleAction("copy_text"),
            SettingsCommand::RemoveApplication(1),
            SettingsCommand::AddApplication,
        ] {
            assert_eq!(command_at_center_of(&layout, command), Some(command));
        }
    }

    #[test]
    fn an_update_that_is_downloaded_cannot_be_started_again() {
        let system_state = SystemState {
            update: UpdateState::Downloading,
            ..NOTHING_NEW
        };
        let settings = UserSettings::default();
        let layout = SettingsLayout::build(&settings, &ACTIONS, system_state, ShortcutFieldState::Idle, &ENGLISH);
        assert_eq!(command_at_center_of(&layout, SettingsCommand::InstallUpdate), None);
    }

    #[test]
    fn dragging_reaches_every_position_and_stops_at_the_ends() {
        let actions = ["first", "second", "third"].map(|identifier| ActionSummary {
            identifier,
            ..ACTIONS[0]
        });
        let layout = SettingsLayout::build(
            &UserSettings::default(),
            &actions,
            NOTHING_NEW,
            ShortcutFieldState::Idle,
            &ENGLISH,
        );
        assert_eq!(layout.listed_actions(), ["first", "second", "third"]);
        for (position, (_, bounds)) in layout.action_rows().enumerate() {
            let center_y = bounds.y + bounds.height * 0.5;
            assert_eq!(layout.action_position_at(center_y), position);
        }
        let (_, first_row) = layout.action_rows().next().expect("an action row");
        let center_y = first_row.y + first_row.height * 0.5;
        assert!(layout.is_drag_grip_at(LogicalPoint::new(first_row.x + 1.0, center_y)));
        assert!(!layout.is_drag_grip_at(LogicalPoint::new(first_row.right() - 1.0, center_y)));
        assert_eq!(layout.action_position_at(0.0), 0);
        assert_eq!(layout.action_position_at(layout.content_height_dip), 2);
    }

    #[test]
    fn exactly_one_accent_choice_is_selected() {
        let custom = RgbaColor::new(0x12, 0x34, 0x56, 0xFF);
        for accent in [
            AccentPreference::System,
            AccentPreference::Fixed(ACCENT_PRESETS[1]),
            AccentPreference::Fixed(custom),
        ] {
            let mut settings = UserSettings::default();
            settings.accent = accent;
            let layout = SettingsLayout::build(&settings, &ACTIONS, NOTHING_NEW, ShortcutFieldState::Idle, &ENGLISH);
            let selected: Vec<Option<SettingsCommand>> = layout
                .elements
                .iter()
                .filter(|element| match element.visual {
                    ElementVisual::Swatch { is_selected, .. } => is_selected,
                    ElementVisual::Segment { is_selected, .. } => {
                        is_selected
                            && matches!(element.command, Some(SettingsCommand::SelectAccent(_)))
                    }
                    _ => false,
                })
                .map(|element| element.command)
                .collect();
            let expected = if accent == AccentPreference::Fixed(custom) {
                SettingsCommand::ChooseCustomAccent
            } else {
                SettingsCommand::SelectAccent(accent)
            };
            assert_eq!(selected, [Some(expected)]);
        }
    }

    #[test]
    fn tab_visits_every_control_and_wraps_around() {
        let layout = SettingsLayout::build(
            &UserSettings::default(),
            &ACTIONS,
            NOTHING_NEW,
            ShortcutFieldState::Idle,
            &ENGLISH,
        );
        let command = |index: Option<usize>| index.and_then(|index| layout.elements[index].command);

        let first = layout.next_focus(None, false);
        assert_eq!(command(first), Some(SettingsCommand::ToggleStartup));
        let last = layout.next_focus(first, true);
        assert_eq!(command(last), Some(SettingsCommand::AddApplication));
        assert_eq!(layout.next_focus(last, false), first);
    }
}
