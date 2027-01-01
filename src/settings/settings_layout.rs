//! Places every element of the settings window and maps points to commands.

use std::borrow::Cow;

use crate::actions::action_registry::ActionSummary;
use crate::actions::selection_action::ActionPlacement;
use crate::constants::about_constants::APPLICATION_NAME;
use crate::constants::action_constants::{
    ACTION_ID_MATH_EVALUATION, CONTINUED_CALCULATION_EXAMPLE, REPLACED_CALCULATION_EXAMPLE,
};
use crate::constants::theme_palette::{ACCENT_PRESETS, GLYPH_APPLICATION, RgbaColor};
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::ai_assistant::AiAssistant;
use crate::domain::currency::Currency;
use crate::domain::geometry::{LogicalPoint, LogicalRect};
use crate::domain::keyboard_selection::KeyboardSelectionMode;
use crate::domain::paste_button::PasteButton;
use crate::domain::keyboard_shortcut::ShortcutPurpose;
use crate::domain::result_placement::ResultPlacement;
use crate::domain::update_mode::UpdateMode;
use crate::domain::web_button::WebButtonTarget;
use crate::localization::ui_language::LanguagePreference;
use crate::localization::ui_text::{UiText, insert_version};
use crate::platform::language_format::currency_name;
use crate::rendering::form_controls::{choice_area, control_bounds, split_evenly};
use crate::settings::about_link::AboutLink;
use crate::settings::settings_page::SettingsPage;
use crate::settings::user_settings::{AccentPreference, ThemePreference, UserSettings};
use crate::update::updater::UpdateState;

pub const WINDOW_WIDTH_DIP: f32 = 820.0;
pub const WINDOW_HEIGHT_DIP: f32 = 630.0;
/// The list of pages, which stays in place while the page scrolls.
pub const SIDEBAR_WIDTH_DIP: f32 = 204.0;
const SIDEBAR_PADDING_DIP: f32 = 12.0;
const PAGE_LINK_HEIGHT_DIP: f32 = 38.0;
const PAGE_LINK_GAP_DIP: f32 = 3.0;
const PAGE_PADDING_DIP: f32 = 24.0;
const PAGE_WIDTH_DIP: f32 = WINDOW_WIDTH_DIP - SIDEBAR_WIDTH_DIP - PAGE_PADDING_DIP;
const PAGE_TITLE_Y_DIP: f32 = 14.0;
const PAGE_TITLE_HEIGHT_DIP: f32 = 36.0;
const PAGE_HINT_HEIGHT_DIP: f32 = 20.0;
const PAGE_CONTENT_Y_DIP: f32 = 86.0;
const CARD_GAP_DIP: f32 = 5.0;
const SETTING_ROW_HEIGHT_DIP: f32 = 60.0;
const SETTING_LABEL_Y_DIP: f32 = 10.0;
const SETTING_LABEL_HEIGHT_DIP: f32 = 21.0;
const SETTING_HINT_HEIGHT_DIP: f32 = 18.0;
const LIST_ROW_HEIGHT_DIP: f32 = 36.0;
/// Above the button that adds a row to a list.
const ADD_BUTTON_GAP_DIP: f32 = 12.0;
const ROW_PADDING_DIP: f32 = 14.0;
const GRIP_WIDTH_DIP: f32 = 20.0;
const ACTION_LABEL_INDENT_DIP: f32 = 12.0;
/// The place of the glyph in front of a label.
pub const LABEL_GLYPH_WIDTH_DIP: f32 = 26.0;
const LOGO_SIZE_DIP: f32 = 34.0;
const SWATCH_WIDTH_DIP: f32 = 19.0;
const SWATCH_GROUP_GAP_DIP: f32 = 6.0;
const ICON_BUTTON_SIZE_DIP: f32 = 26.0;
/// Between the last icon button of a row and the end of the row.
const TOGGLE_AREA_WIDTH_DIP: f32 = 58.0;
const ADD_BUTTON_WIDTH_DIP: f32 = 190.0;
const ADD_BUTTON_HEIGHT_DIP: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsCommand {
    ShowPage(SettingsPage),
    InstallUpdate,
    ToggleStartup,
    SelectUpdates(UpdateMode),
    ToggleCopyOnSelection,
    SelectPasteButton(Option<PasteButton>),
    SelectCalculationPlacement(ResultPlacement),
    SelectKeyboardSelection(KeyboardSelectionMode),
    RecordShortcut(ShortcutPurpose),
    SelectAssistant(AiAssistant),
    ChooseLanguage,
    SelectTheme(ThemePreference),
    SelectAccent(AccentPreference),
    ChooseCustomAccent,
    ToggleResult(ActionIdentifier),
    ChooseCurrency,
    /// Belongs to a row that can be dragged to another place.
    ToggleAction(ActionIdentifier),
    AddWebButton,
    EditWebButton(u32),
    RemoveWebButton(u32),
    RemoveApplication(usize),
    AddApplication,
    OpenAboutLink(AboutLink),
}

/// What the window shows besides the settings of the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemState {
    pub starts_with_windows: bool,
    /// Used for conversions until the user chooses another one.
    pub regional_currency: Currency,
    pub update: UpdateState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutFieldState {
    Idle,
    /// Waits for the keys of a new shortcut.
    Waiting(ShortcutPurpose),
    /// Still waits, after keys that would get in the way of typing or that already
    /// belong to the other shortcut.
    Rejected(ShortcutPurpose),
}

impl ShortcutFieldState {
    /// The shortcut that is being replaced.
    pub const fn recorded_purpose(self) -> Option<ShortcutPurpose> {
        match self {
            Self::Idle => None,
            Self::Waiting(purpose) | Self::Rejected(purpose) => Some(purpose),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ElementVisual {
    PageLink { page: SettingsPage, title: &'static str, is_selected: bool },
    PageTitle(&'static str),
    Card,
    Label { glyph: Option<char>, text: String },
    /// Smaller text that explains the page or the label above it.
    Hint(Cow<'static, str>),
    /// Stands in a list that has no rows yet.
    EmptyList(&'static str),
    /// Covers its whole row, so clicking the label works too.
    Toggle { is_on: bool },
    /// Covers its whole row, which opens something outside of Wisp.
    LinkRow,
    Logo,
    /// Shows that the row can be dragged to another place.
    DragGrip,
    Dropdown(String),
    ShortcutField { text: String, is_recording: bool },
    /// Surrounds choices that belong together.
    ChoiceBox,
    Segment { text: &'static str, is_selected: bool },
    /// Without a color, it offers to pick one.
    Swatch { color: Option<RgbaColor>, is_selected: bool },
    EditButton,
    RemoveButton,
    AddButton(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsElement {
    pub bounds: LogicalRect,
    pub visual: ElementVisual,
    pub command: Option<SettingsCommand>,
}

impl SettingsElement {
    /// Stays in place while the page scrolls.
    pub fn is_in_sidebar(&self) -> bool {
        self.bounds.x < SIDEBAR_WIDTH_DIP
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsLayout {
    pub elements: Vec<SettingsElement>,
    pub content_height_dip: f32,
}

impl SettingsLayout {
    pub fn build(
        page: SettingsPage,
        settings: &UserSettings,
        actions: &[ActionSummary],
        system_state: SystemState,
        shortcut_field_state: ShortcutFieldState,
        text: &'static UiText,
    ) -> Self {
        let mut builder = LayoutBuilder::new(text);
        builder.add_application_heading();
        builder.add_page_links(page);
        builder.add_page_heading(page);
        match page {
            SettingsPage::General => {
                builder.add_general_page(settings, system_state, shortcut_field_state);
            }
            SettingsPage::Appearance => {
                builder.add_language_row(settings.language);
                builder.add_theme_row(settings.theme);
                builder.add_accent_row(settings.accent);
            }
            SettingsPage::Results => {
                builder.add_results_page(settings, actions, system_state.regional_currency);
            }
            SettingsPage::Buttons => builder.add_buttons_page(settings, actions),
            SettingsPage::Applications => {
                builder.add_applications_page(settings.excluded_applications());
            }
            SettingsPage::About => builder.add_about_page(system_state.update),
        }
        builder.finish()
    }

    /// The topmost control, because some rows are controls with others on them.
    pub fn interactive_index_at(&self, point: LogicalPoint) -> Option<usize> {
        self.elements
            .iter()
            .rposition(|element| element.command.is_some() && element.bounds.contains(point))
    }

    pub fn index_of(&self, command: SettingsCommand) -> Option<usize> {
        self.elements.iter().position(|element| element.command == Some(command))
    }

    /// Where an element appears in the window.
    pub fn visible_bounds(&self, index: usize, scroll_offset_dip: f32) -> LogicalRect {
        let element = &self.elements[index];
        let bounds = element.bounds;
        if element.is_in_sidebar() {
            bounds
        } else {
            let y = bounds.y - scroll_offset_dip;
            LogicalRect::new(bounds.x, y, bounds.width, bounds.height)
        }
    }

    fn action_rows(&self) -> impl Iterator<Item = (ActionIdentifier, LogicalRect)> {
        self.elements.iter().filter_map(|element| match element.command {
            Some(SettingsCommand::ToggleAction(identifier)) => Some((identifier, element.bounds)),
            _ => None,
        })
    }

    pub fn listed_actions(&self) -> Vec<ActionIdentifier> {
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

/// Such as `Turkish Lira (₺)`.
fn describe_currency(currency: Currency, text: &UiText) -> String {
    let name = currency_name(currency, text.locale_name).unwrap_or_default();
    match currency.symbol() {
        Some(symbol) => format!("{name} ({symbol})"),
        None => name,
    }
}

fn with_placement(actions: &[ActionSummary], placement: ActionPlacement) -> Vec<&ActionSummary> {
    actions.iter().filter(|action| action.placement == placement).collect()
}

struct LayoutBuilder {
    text: &'static UiText,
    elements: Vec<SettingsElement>,
    cursor_y_dip: f32,
    /// Belongs to the card begun last.
    row_height_dip: f32,
}

impl LayoutBuilder {
    fn new(text: &'static UiText) -> Self {
        Self {
            text,
            elements: Vec::new(),
            cursor_y_dip: PAGE_CONTENT_Y_DIP,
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

    /// Shows above the list of pages which version is running.
    fn add_application_heading(&mut self) {
        let row = LogicalRect::new(
            SIDEBAR_PADDING_DIP,
            PAGE_TITLE_Y_DIP,
            SIDEBAR_WIDTH_DIP - 2.0 * SIDEBAR_PADDING_DIP,
            SETTING_ROW_HEIGHT_DIP,
        );
        let version = insert_version(self.text.settings_version, env!("CARGO_PKG_VERSION"));
        self.add_logo_with_label(row, APPLICATION_NAME, version);
    }

    fn add_logo_with_label(
        &mut self,
        row: LogicalRect,
        label: &str,
        hint: impl Into<Cow<'static, str>>,
    ) {
        let logo = LogicalRect::new(
            row.x + ROW_PADDING_DIP,
            row.y + (row.height - LOGO_SIZE_DIP) * 0.5,
            LOGO_SIZE_DIP,
            LOGO_SIZE_DIP,
        );
        self.add(logo, ElementVisual::Logo, None);
        let label_row = LogicalRect::new(logo.right(), row.y, row.right() - logo.right(), row.height);
        self.add_label_with_hint(label_row, None, label, hint);
    }

    fn add_page_links(&mut self, selected: SettingsPage) {
        for (index, page) in SettingsPage::ALL.into_iter().enumerate() {
            let step = PAGE_LINK_HEIGHT_DIP + PAGE_LINK_GAP_DIP;
            let bounds = LogicalRect::new(
                SIDEBAR_PADDING_DIP,
                PAGE_CONTENT_Y_DIP + step * index as f32,
                SIDEBAR_WIDTH_DIP - 2.0 * SIDEBAR_PADDING_DIP,
                PAGE_LINK_HEIGHT_DIP,
            );
            let visual = ElementVisual::PageLink {
                page,
                title: page.title(self.text),
                is_selected: page == selected,
            };
            self.add(bounds, visual, Some(SettingsCommand::ShowPage(page)));
        }
    }

    fn add_page_heading(&mut self, page: SettingsPage) {
        let line = |y, height| LogicalRect::new(SIDEBAR_WIDTH_DIP, y, PAGE_WIDTH_DIP, height);
        let title = ElementVisual::PageTitle(page.title(self.text));
        self.add(line(PAGE_TITLE_Y_DIP, PAGE_TITLE_HEIGHT_DIP), title, None);
        let hint_y = PAGE_TITLE_Y_DIP + PAGE_TITLE_HEIGHT_DIP;
        let hint = ElementVisual::Hint(page.hint(self.text).into());
        self.add(line(hint_y, PAGE_HINT_HEIGHT_DIP), hint, None);
    }

    fn add_general_page(
        &mut self,
        settings: &UserSettings,
        system_state: SystemState,
        shortcut_field_state: ShortcutFieldState,
    ) {
        let text = self.text;
        self.add_update_card(system_state.update);
        self.add_toggle_row(
            text.settings_start_with_windows,
            text.settings_hint_start_with_windows,
            system_state.starts_with_windows,
            SettingsCommand::ToggleStartup,
        );
        self.add_updates_row(settings.updates);
        self.add_toggle_row(
            text.settings_copy_on_selection,
            text.settings_hint_copy_on_selection,
            settings.copies_selection,
            SettingsCommand::ToggleCopyOnSelection,
        );
        self.add_paste_button_row(settings.paste_button);
        self.add_keyboard_selection_row(settings.keyboard_selection);
        if settings.keyboard_selection != KeyboardSelectionMode::Off {
            self.add_shortcut_row(
                text.settings_selection_shortcut,
                text.settings_hint_selection_shortcut,
                ShortcutPurpose::OpenForSelection,
                settings,
                shortcut_field_state,
            );
        }
        self.add_shortcut_row(
            text.label_read_screen_text,
            text.settings_hint_read_screen_text,
            ShortcutPurpose::ReadScreenText,
            settings,
            shortcut_field_state,
        );
        self.add_assistant_row(settings.assistant);
    }

    fn add_about_page(&mut self, update: UpdateState) {
        self.add_update_card(update);
        let row = self.next_setting_card();
        let name = format!("{APPLICATION_NAME} {}", env!("CARGO_PKG_VERSION"));
        self.add_logo_with_label(row, &name, self.text.about_description);

        self.begin_card(AboutLink::ALL.len(), SETTING_ROW_HEIGHT_DIP);
        for link in AboutLink::ALL {
            let row = self.next_row();
            self.add(row, ElementVisual::LinkRow, Some(SettingsCommand::OpenAboutLink(link)));
            let (label, hint) = (link.label(self.text), link.hint(self.text));
            self.add_label_with_hint(row, Some(link.glyph()), label, hint);
        }
    }

    fn add_results_page(
        &mut self,
        settings: &UserSettings,
        actions: &[ActionSummary],
        regional_currency: Currency,
    ) {
        let results = with_placement(actions, ActionPlacement::Result);
        self.begin_card(results.len(), SETTING_ROW_HEIGHT_DIP);
        for result in results {
            let row = self.next_row();
            let is_on = settings.is_action_enabled(result.identifier);
            let command = SettingsCommand::ToggleResult(result.identifier);
            self.add(row, ElementVisual::Toggle { is_on }, Some(command));
            self.add_label_with_hint(row, Some(result.glyph), &result.label, result.hint);
        }
        self.cursor_y_dip += CARD_GAP_DIP;
        if settings.is_action_enabled(ACTION_ID_MATH_EVALUATION) {
            self.add_calculation_row(settings.calculation_placement);
        }
        self.add_currency_row(settings.target_currency, regional_currency);
    }

    fn add_calculation_row(&mut self, selected: ResultPlacement) {
        let text = self.text;
        let options = ResultPlacement::ALL.map(|placement| {
            let name = match placement {
                ResultPlacement::Replace => text.settings_replace_calculation,
                ResultPlacement::Append => text.settings_continue_calculation,
            };
            let command = SettingsCommand::SelectCalculationPlacement(placement);
            (name, placement == selected, command)
        });
        let hint = match selected {
            ResultPlacement::Replace => REPLACED_CALCULATION_EXAMPLE,
            ResultPlacement::Append => CONTINUED_CALCULATION_EXAMPLE,
        };
        self.add_segments_row(text.settings_write_calculation, hint, options);
    }

    fn add_currency_row(&mut self, preference: Option<Currency>, regional_currency: Currency) {
        let text = self.text;
        let description = describe_currency(preference.unwrap_or(regional_currency), text);
        let bounds = self.add_setting_row(text.settings_target_currency, description);
        let chosen = match preference {
            Some(currency) => currency.to_string(),
            None => format!("{} ({regional_currency})", text.settings_theme_system),
        };
        let visual = ElementVisual::Dropdown(chosen);
        self.add(bounds, visual, Some(SettingsCommand::ChooseCurrency));
    }

    fn add_buttons_page(&mut self, settings: &UserSettings, actions: &[ActionSummary]) {
        let buttons = with_placement(actions, ActionPlacement::Button);
        self.begin_card(buttons.len(), LIST_ROW_HEIGHT_DIP);
        for action in buttons {
            self.add_action_row(action, settings.is_action_enabled(action.identifier));
            if let ActionIdentifier::WebButton(number) = action.identifier {
                let is_custom = settings
                    .web_button(number)
                    .is_some_and(|button| matches!(button.target, WebButtonTarget::Custom(_)));
                self.add_web_button_controls(number, is_custom);
            }
        }
        self.add_button(self.text.settings_add_button, SettingsCommand::AddWebButton);
    }

    fn add_applications_page(&mut self, excluded: &[String]) {
        self.begin_card(excluded.len().max(1), LIST_ROW_HEIGHT_DIP);
        if excluded.is_empty() {
            let row = self.next_row();
            let note = ElementVisual::EmptyList(self.text.settings_no_excluded_applications);
            self.add(row, note, None);
        }
        for (index, name) in excluded.iter().enumerate() {
            self.add_application_row(index, name);
        }
        self.add_button(self.text.settings_add_application, SettingsCommand::AddApplication);
    }

    fn begin_card(&mut self, row_count: usize, row_height_dip: f32) {
        self.row_height_dip = row_height_dip;
        let card_bounds = LogicalRect::new(
            SIDEBAR_WIDTH_DIP,
            self.cursor_y_dip,
            PAGE_WIDTH_DIP,
            row_height_dip * row_count as f32,
        );
        self.add(card_bounds, ElementVisual::Card, None);
    }

    fn next_row(&mut self) -> LogicalRect {
        let row = LogicalRect::new(
            SIDEBAR_WIDTH_DIP,
            self.cursor_y_dip,
            PAGE_WIDTH_DIP,
            self.row_height_dip,
        );
        self.cursor_y_dip += self.row_height_dip;
        row
    }

    /// A single setting has a card of its own.
    fn next_setting_card(&mut self) -> LogicalRect {
        self.begin_card(1, SETTING_ROW_HEIGHT_DIP);
        let row = self.next_row();
        self.cursor_y_dip += CARD_GAP_DIP;
        row
    }

    /// Stands above everything else, but only while there is an update.
    fn add_update_card(&mut self, update: UpdateState) {
        if update == UpdateState::NoneKnown {
            return;
        }
        let row = self.next_setting_card();
        if let UpdateState::Available(version) = update {
            self.add_label(row, None, &insert_version(self.text.settings_update_available, version));
            let button = ElementVisual::Segment {
                text: self.text.settings_install_update,
                is_selected: true,
            };
            let bounds = control_bounds(row, row.right() - ROW_PADDING_DIP);
            self.add(bounds, button, Some(SettingsCommand::InstallUpdate));
        } else {
            self.add_label(row, None, self.text.settings_update_downloading);
        }
    }

    /// Adds a card with a label and returns the place of its control.
    fn add_setting_row(
        &mut self,
        label: &str,
        hint: impl Into<Cow<'static, str>>,
    ) -> LogicalRect {
        let row = self.next_setting_card();
        self.add_label_with_hint(row, None, label, hint);
        control_bounds(row, row.right() - ROW_PADDING_DIP)
    }

    fn add_label_with_hint(
        &mut self,
        row: LogicalRect,
        glyph: Option<char>,
        label: &str,
        hint: impl Into<Cow<'static, str>>,
    ) {
        let label_y = row.y + SETTING_LABEL_Y_DIP;
        let label_row = LogicalRect::new(row.x, label_y, row.width, SETTING_LABEL_HEIGHT_DIP);
        self.add_label(label_row, glyph, label);
        let indent = if glyph.is_some() { LABEL_GLYPH_WIDTH_DIP } else { 0.0 };
        let hint_bounds = LogicalRect::new(
            row.x + ROW_PADDING_DIP + indent,
            label_row.bottom(),
            row.width - 2.0 * ROW_PADDING_DIP - indent,
            SETTING_HINT_HEIGHT_DIP,
        );
        self.add(hint_bounds, ElementVisual::Hint(hint.into()), None);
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
        label: &str,
        hint: &'static str,
        is_on: bool,
        command: SettingsCommand,
    ) {
        let row = self.next_setting_card();
        self.add(row, ElementVisual::Toggle { is_on }, Some(command));
        self.add_label_with_hint(row, None, label, hint);
    }

    fn add_action_row(&mut self, action: &ActionSummary, is_on: bool) {
        let row = self.next_row();
        let command = SettingsCommand::ToggleAction(action.identifier);
        self.add(row, ElementVisual::Toggle { is_on }, Some(command));
        let grip = LogicalRect::new(row.x, row.y, GRIP_WIDTH_DIP, row.height);
        self.add(grip, ElementVisual::DragGrip, None);
        // The user chooses these names, so they can be too long.
        let controls_width = match action.identifier {
            ActionIdentifier::BuiltIn(_) => 0.0,
            ActionIdentifier::WebButton(_) => TOGGLE_AREA_WIDTH_DIP + 2.0 * ICON_BUTTON_SIZE_DIP,
        };
        let label_row = LogicalRect::new(
            row.x + ACTION_LABEL_INDENT_DIP,
            row.y,
            row.width - ACTION_LABEL_INDENT_DIP - controls_width,
            row.height,
        );
        self.add_label(label_row, Some(action.glyph), &action.label);
    }

    /// Placed on the row added last.
    fn add_web_button_controls(&mut self, number: u32, is_custom: bool) {
        let row_y = self.cursor_y_dip - self.row_height_dip;
        let mut right = SIDEBAR_WIDTH_DIP + PAGE_WIDTH_DIP - TOGGLE_AREA_WIDTH_DIP;
        let mut add_button = |visual, command| {
            right -= ICON_BUTTON_SIZE_DIP;
            let bounds = LogicalRect::new(
                right,
                row_y + (self.row_height_dip - ICON_BUTTON_SIZE_DIP) * 0.5,
                ICON_BUTTON_SIZE_DIP,
                ICON_BUTTON_SIZE_DIP,
            );
            self.add(bounds, visual, Some(command));
        };
        add_button(ElementVisual::RemoveButton, SettingsCommand::RemoveWebButton(number));
        if is_custom {
            add_button(ElementVisual::EditButton, SettingsCommand::EditWebButton(number));
        }
    }

    fn add_updates_row(&mut self, selected: UpdateMode) {
        let text = self.text;
        let options = UpdateMode::ALL.map(|mode| {
            let name = match mode {
                UpdateMode::Off => text.settings_off,
                UpdateMode::Ask => text.settings_updates_ask,
                UpdateMode::Automatic => text.settings_automatic,
            };
            (name, mode == selected, SettingsCommand::SelectUpdates(mode))
        });
        let hint = if selected == UpdateMode::Automatic {
            text.settings_hint_updates_automatic
        } else {
            text.settings_hint_updates_ask
        };
        self.add_segments_row(text.settings_updates, hint, options);
    }

    fn add_paste_button_row(&mut self, selected: Option<PasteButton>) {
        let text = self.text;
        let options = PasteButton::CHOICES.map(|choice| {
            let name = text.paste_button_name(choice);
            (name, choice == selected, SettingsCommand::SelectPasteButton(choice))
        });
        self.add_segments_row(text.settings_mouse_paste, text.mouse_paste_hint(selected), options);
    }

    fn add_keyboard_selection_row(&mut self, selected: KeyboardSelectionMode) {
        let text = self.text;
        let options = KeyboardSelectionMode::ALL.map(|mode| {
            let name = match mode {
                KeyboardSelectionMode::Off => text.settings_off,
                KeyboardSelectionMode::Shortcut => text.settings_keyboard_selection_shortcut,
                KeyboardSelectionMode::Automatic => text.settings_automatic,
            };
            (name, mode == selected, SettingsCommand::SelectKeyboardSelection(mode))
        });
        let hint = if selected == KeyboardSelectionMode::Automatic {
            text.settings_hint_keyboard_listening
        } else {
            text.settings_hint_keyboard_selection
        };
        self.add_segments_row(text.settings_keyboard_selection, hint, options);
    }

    fn add_shortcut_row(
        &mut self,
        label: &str,
        hint: &'static str,
        purpose: ShortcutPurpose,
        settings: &UserSettings,
        state: ShortcutFieldState,
    ) {
        let bounds = self.add_setting_row(label, hint);
        let is_recording = state.recorded_purpose() == Some(purpose);
        let text = match state {
            ShortcutFieldState::Waiting(_) if is_recording => {
                self.text.settings_shortcut_prompt.to_string()
            }
            ShortcutFieldState::Rejected(_) if is_recording => {
                self.text.settings_shortcut_rejected.to_string()
            }
            _ => settings.shortcuts.get(purpose).to_string(),
        };
        let visual = ElementVisual::ShortcutField { text, is_recording };
        self.add(bounds, visual, Some(SettingsCommand::RecordShortcut(purpose)));
    }

    fn add_language_row(&mut self, preference: LanguagePreference) {
        let bounds = self.add_setting_row(
            self.text.settings_language,
            self.text.settings_hint_language,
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

    /// Each option consists of its text, whether it is selected, and its command.
    fn add_segments_row<const COUNT: usize>(
        &mut self,
        label: &str,
        hint: &'static str,
        options: [(&'static str, bool, SettingsCommand); COUNT],
    ) {
        let control = self.add_setting_row(label, hint);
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
        self.add_segments_row(
            self.text.settings_assistant,
            self.text.settings_hint_assistant,
            options,
        );
    }

    fn add_theme_row(&mut self, selected: ThemePreference) {
        let options = [
            (self.text.settings_theme_system, ThemePreference::System),
            (self.text.settings_theme_light, ThemePreference::Light),
            (self.text.settings_theme_dark, ThemePreference::Dark),
        ]
        .map(|(text, theme)| (text, theme == selected, SettingsCommand::SelectTheme(theme)));
        self.add_segments_row(
            self.text.settings_theme,
            self.text.settings_hint_theme,
            options,
        );
    }

    fn add_accent_row(&mut self, selected: AccentPreference) {
        let control =
            self.add_setting_row(self.text.settings_accent, self.text.settings_hint_accent);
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
            row.right() - ROW_PADDING_DIP - ICON_BUTTON_SIZE_DIP,
            row.y + (row.height - ICON_BUTTON_SIZE_DIP) * 0.5,
            ICON_BUTTON_SIZE_DIP,
            ICON_BUTTON_SIZE_DIP,
        );
        let command = SettingsCommand::RemoveApplication(index);
        self.add(bounds, ElementVisual::RemoveButton, Some(command));
    }

    fn add_button(&mut self, label: &'static str, command: SettingsCommand) {
        self.cursor_y_dip += ADD_BUTTON_GAP_DIP;
        let bounds = LogicalRect::new(
            SIDEBAR_WIDTH_DIP,
            self.cursor_y_dip,
            ADD_BUTTON_WIDTH_DIP,
            ADD_BUTTON_HEIGHT_DIP,
        );
        self.add(bounds, ElementVisual::AddButton(label), Some(command));
        self.cursor_y_dip += ADD_BUTTON_HEIGHT_DIP;
    }

    fn finish(self) -> SettingsLayout {
        SettingsLayout {
            elements: self.elements,
            content_height_dip: self.cursor_y_dip + PAGE_PADDING_DIP,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::web_button::{ButtonCondition, CustomPage, WebSite};
    use crate::localization::english::ENGLISH;
    use crate::update::release::ReleaseVersion;

    const NOTHING_NEW: SystemState = SystemState {
        starts_with_windows: false,
        regional_currency: Currency::EURO,
        update: UpdateState::NoneKnown,
    };
    const COPY_TEXT: ActionIdentifier = ActionIdentifier::BuiltIn("copy_text");
    const MATH_RESULT: ActionIdentifier = ActionIdentifier::BuiltIn("math_evaluation");

    fn summary(identifier: ActionIdentifier) -> ActionSummary {
        ActionSummary {
            identifier,
            label: "Copy".to_string(),
            hint: "",
            glyph: 'c',
            placement: if identifier == MATH_RESULT {
                ActionPlacement::Result
            } else {
                ActionPlacement::Button
            },
        }
    }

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
    fn only_growing_lists_are_longer_than_the_window() {
        let settings = UserSettings::default();
        for page in [SettingsPage::General, SettingsPage::Appearance, SettingsPage::About] {
            let idle = ShortcutFieldState::Idle;
            let layout = SettingsLayout::build(page, &settings, &[], NOTHING_NEW, idle, &ENGLISH);
            assert!(layout.content_height_dip <= WINDOW_HEIGHT_DIP, "{page:?}");
        }
    }

    #[test]
    fn every_command_is_reachable_by_mouse() {
        let mut settings = UserSettings::default();
        settings.exclude_application("KeePass.exe");
        settings.exclude_application("Photoshop.exe");
        settings.add_web_button(WebButtonTarget::Site(WebSite::YouTube));
        let page = CustomPage::try_new("Orders", "a.com/{text}", ButtonCondition::AnyText);
        settings.add_web_button(WebButtonTarget::Custom(page.expect("a page")));
        let web_buttons = [1, 2].map(ActionIdentifier::WebButton);
        let actions = [MATH_RESULT, COPY_TEXT, web_buttons[0], web_buttons[1]].map(summary);
        let version = ReleaseVersion::parse("1.2.3").expect("a version");
        let system_state = SystemState {
            update: UpdateState::Available(version),
            ..NOTHING_NEW
        };
        let layouts = SettingsPage::ALL.map(|page| {
            let idle = ShortcutFieldState::Idle;
            SettingsLayout::build(page, &settings, &actions, system_state, idle, &ENGLISH)
        });
        for command in [
            SettingsCommand::InstallUpdate,
            SettingsCommand::ToggleStartup,
            SettingsCommand::SelectUpdates(UpdateMode::Ask),
            SettingsCommand::ToggleCopyOnSelection,
            SettingsCommand::SelectPasteButton(Some(PasteButton::Right)),
            SettingsCommand::SelectCalculationPlacement(ResultPlacement::Append),
            SettingsCommand::SelectKeyboardSelection(KeyboardSelectionMode::Automatic),
            SettingsCommand::RecordShortcut(ShortcutPurpose::ReadScreenText),
            SettingsCommand::RecordShortcut(ShortcutPurpose::OpenForSelection),
            SettingsCommand::SelectAssistant(AiAssistant::Claude),
            SettingsCommand::ChooseLanguage,
            SettingsCommand::SelectTheme(ThemePreference::Dark),
            SettingsCommand::SelectAccent(AccentPreference::System),
            SettingsCommand::SelectAccent(AccentPreference::Fixed(ACCENT_PRESETS[0])),
            SettingsCommand::ChooseCustomAccent,
            SettingsCommand::ToggleResult(MATH_RESULT),
            SettingsCommand::ChooseCurrency,
            SettingsCommand::ToggleAction(COPY_TEXT),
            SettingsCommand::ToggleAction(ActionIdentifier::WebButton(2)),
            SettingsCommand::RemoveWebButton(1),
            SettingsCommand::EditWebButton(2),
            SettingsCommand::RemoveWebButton(2),
            SettingsCommand::AddWebButton,
            SettingsCommand::RemoveApplication(1),
            SettingsCommand::AddApplication,
            SettingsCommand::OpenAboutLink(AboutLink::SourceCode),
            SettingsCommand::OpenAboutLink(AboutLink::SettingsFolder),
        ] {
            let mut reached = layouts.iter().map(|layout| command_at_center_of(layout, command));
            assert!(reached.any(|reached| reached == Some(command)), "{command:?}");
        }
        for page in SettingsPage::ALL {
            let show_page = Some(SettingsCommand::ShowPage(page));
            for layout in &layouts {
                assert_eq!(command_at_center_of(layout, SettingsCommand::ShowPage(page)), show_page);
            }
        }
    }

    #[test]
    fn an_update_that_is_downloaded_cannot_be_started_again() {
        let system_state = SystemState {
            update: UpdateState::Downloading,
            ..NOTHING_NEW
        };
        let settings = UserSettings::default();
        let layout = SettingsLayout::build(
            SettingsPage::General,
            &settings,
            &[],
            system_state,
            ShortcutFieldState::Idle,
            &ENGLISH,
        );
        assert_eq!(command_at_center_of(&layout, SettingsCommand::InstallUpdate), None);
    }

    #[test]
    fn dragging_reaches_every_position_and_stops_at_the_ends() {
        let identifiers = ["first", "second", "third"].map(ActionIdentifier::BuiltIn);
        // Results have a fixed place, so they are not among the buttons.
        let mut actions = identifiers.map(summary).to_vec();
        actions.insert(0, summary(MATH_RESULT));
        let layout = SettingsLayout::build(
            SettingsPage::Buttons,
            &UserSettings::default(),
            &actions,
            NOTHING_NEW,
            ShortcutFieldState::Idle,
            &ENGLISH,
        );
        assert_eq!(layout.listed_actions(), identifiers);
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
            let layout = SettingsLayout::build(
                SettingsPage::Appearance,
                &settings,
                &[],
                NOTHING_NEW,
                ShortcutFieldState::Idle,
                &ENGLISH,
            );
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
            SettingsPage::Buttons,
            &UserSettings::default(),
            &[summary(COPY_TEXT)],
            NOTHING_NEW,
            ShortcutFieldState::Idle,
            &ENGLISH,
        );
        let command = |index: Option<usize>| index.and_then(|index| layout.elements[index].command);

        let first = layout.next_focus(None, false);
        assert_eq!(command(first), Some(SettingsCommand::ShowPage(SettingsPage::General)));
        let last = layout.next_focus(first, true);
        assert_eq!(command(last), Some(SettingsCommand::AddWebButton));
        assert_eq!(layout.next_focus(last, false), first);
    }
}
