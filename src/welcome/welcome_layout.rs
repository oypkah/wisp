//! The steps of the welcome window and the places of their controls.

use crate::domain::ai_assistant::AiAssistant;
use crate::domain::geometry::{LogicalPoint, LogicalRect};
use crate::domain::paste_button::PasteButton;
use crate::domain::result_placement::ResultPlacement;
use crate::domain::web_button::WebSite;
use crate::localization::ui_language::UiLanguage;
use crate::rendering::form_controls::{
    CONTROL_HEIGHT_DIP, choice_area, control_bounds, split_evenly,
};

pub const WINDOW_WIDTH_DIP: f32 = 420.0;
const MARGIN_DIP: f32 = 24.0;
const CONTENT_WIDTH_DIP: f32 = WINDOW_WIDTH_DIP - 2.0 * MARGIN_DIP;
const CONTENT_Y_DIP: f32 = 76.0;
const TOUR_BUTTONS_Y_DIP: f32 = 402.0;
const BUTTON_HEIGHT_DIP: f32 = 32.0;
const BUTTON_WIDTH_DIP: f32 = 120.0;
const BUTTON_GAP_DIP: f32 = 8.0;
const BOTTOM_MARGIN_DIP: f32 = 18.0;
const SETTING_HEIGHT_DIP: f32 = 66.0;
/// The choices are below the text instead of next to it.
const CHOICE_CARD_HEIGHT_DIP: f32 = 102.0;
const CARD_GAP_DIP: f32 = 8.0;
const ASSISTANT_CARD_HEIGHT_DIP: f32 = 48.0;
const CARD_PADDING_DIP: f32 = 12.0;
const SITE_COLUMN_COUNT: usize = 2;
const SITE_HEIGHT_DIP: f32 = 38.0;
const SITE_GAP_DIP: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WelcomeStep {
    /// The user tries both ways to open the bar.
    Practice,
    /// The settings that change most about working with Wisp.
    Personalize,
    /// Buttons for websites, and where to find Wisp.
    Buttons,
    /// Stands alone after an update.
    News,
}

impl WelcomeStep {
    pub const TOUR: [Self; 3] = [Self::Practice, Self::Personalize, Self::Buttons];

    /// `None` for a step outside the tour.
    pub fn position_in_tour(self) -> Option<usize> {
        Self::TOUR.iter().position(|step| *step == self)
    }

    pub fn next(self) -> Option<Self> {
        Self::TOUR.get(self.position_in_tour()? + 1).copied()
    }

    pub fn previous(self) -> Option<Self> {
        Self::TOUR.get(self.position_in_tour()?.checked_sub(1)?).copied()
    }

    fn buttons_y_dip(self) -> f32 {
        match self {
            Self::News => calculation_card_bounds().bottom() + BOTTOM_MARGIN_DIP,
            _ => TOUR_BUTTONS_Y_DIP,
        }
    }

    pub fn window_height_dip(self) -> f32 {
        self.buttons_y_dip() + BUTTON_HEIGHT_DIP + BOTTOM_MARGIN_DIP
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WelcomeCommand {
    ToggleCopyOnSelection,
    SelectPasteButton(Option<PasteButton>),
    SelectCalculationPlacement(ResultPlacement),
    ToggleAutomaticUpdates,
    SelectAssistant(AiAssistant),
    ToggleSite(WebSite),
    GoBack,
    /// Closes the window at the last step.
    Continue,
}

/// Every control of a step in the order of the `Tab` key.
pub fn controls_of(
    step: WelcomeStep,
    language: UiLanguage,
) -> Vec<(WelcomeCommand, LogicalRect)> {
    let mut controls = Vec::new();
    if matches!(step, WelcomeStep::Personalize | WelcomeStep::News) {
        let places: [LogicalRect; PasteButton::CHOICES.len()] =
            split_evenly(choice_area(choice_control_bounds(paste_card_bounds())));
        let choices = PasteButton::CHOICES.map(WelcomeCommand::SelectPasteButton);
        controls.push((WelcomeCommand::ToggleCopyOnSelection, copy_card_bounds()));
        controls.extend(choices.into_iter().zip(places));
    }
    if step == WelcomeStep::News {
        let places: [LogicalRect; ResultPlacement::ALL.len()] =
            split_evenly(choice_area(choice_control_bounds(calculation_card_bounds())));
        let placements = ResultPlacement::ALL.map(WelcomeCommand::SelectCalculationPlacement);
        controls.extend(placements.into_iter().zip(places));
    }
    if step == WelcomeStep::Personalize {
        controls.push((WelcomeCommand::ToggleAutomaticUpdates, updates_card_bounds()));
        let places: [LogicalRect; AiAssistant::ALL.len()] =
            split_evenly(choice_area(assistant_control_bounds()));
        let assistants = AiAssistant::ALL.map(WelcomeCommand::SelectAssistant);
        controls.extend(assistants.into_iter().zip(places));
    }
    if step == WelcomeStep::Buttons {
        let sites = WebSite::ALL.into_iter().filter(|site| site.is_offered_in(language));
        controls.extend(
            sites
                .enumerate()
                .map(|(index, site)| (WelcomeCommand::ToggleSite(site), site_bounds(index))),
        );
    }
    let continue_bounds = LogicalRect::new(
        WINDOW_WIDTH_DIP - MARGIN_DIP - BUTTON_WIDTH_DIP,
        step.buttons_y_dip(),
        BUTTON_WIDTH_DIP,
        BUTTON_HEIGHT_DIP,
    );
    if step.previous().is_some() {
        let x = continue_bounds.x - BUTTON_GAP_DIP - BUTTON_WIDTH_DIP;
        let bounds = LogicalRect::new(x, continue_bounds.y, BUTTON_WIDTH_DIP, BUTTON_HEIGHT_DIP);
        controls.push((WelcomeCommand::GoBack, bounds));
    }
    controls.push((WelcomeCommand::Continue, continue_bounds));
    controls
}

pub fn command_at(
    step: WelcomeStep,
    language: UiLanguage,
    point: LogicalPoint,
) -> Option<WelcomeCommand> {
    controls_of(step, language)
        .into_iter()
        .find(|(_, bounds)| bounds.contains(point))
        .map(|(command, _)| command)
}

/// The control that `Tab` leads to, wrapping around at the ends.
pub fn next_focus(
    step: WelcomeStep,
    language: UiLanguage,
    current: Option<WelcomeCommand>,
    is_backwards: bool,
) -> WelcomeCommand {
    let controls = controls_of(step, language);
    let count = controls.len();
    let position = controls.iter().position(|(command, _)| Some(*command) == current);
    let next = match (position, is_backwards) {
        (Some(position), false) => (position + 1) % count,
        (Some(position), true) => (position + count - 1) % count,
        (None, false) => 0,
        (None, true) => count - 1,
    };
    controls[next].0
}

fn copy_card_bounds() -> LogicalRect {
    LogicalRect::new(MARGIN_DIP, CONTENT_Y_DIP, CONTENT_WIDTH_DIP, SETTING_HEIGHT_DIP)
}

pub fn paste_card_bounds() -> LogicalRect {
    card_below(copy_card_bounds(), CHOICE_CARD_HEIGHT_DIP)
}

pub fn calculation_card_bounds() -> LogicalRect {
    card_below(paste_card_bounds(), CHOICE_CARD_HEIGHT_DIP)
}

/// Along the lower edge of its card.
pub fn choice_control_bounds(card: LogicalRect) -> LogicalRect {
    LogicalRect::new(
        card.x + CARD_PADDING_DIP,
        card.bottom() - CARD_PADDING_DIP - CONTROL_HEIGHT_DIP,
        card.width - 2.0 * CARD_PADDING_DIP,
        CONTROL_HEIGHT_DIP,
    )
}

pub fn updates_card_bounds() -> LogicalRect {
    card_below(paste_card_bounds(), SETTING_HEIGHT_DIP)
}

pub fn assistant_card_bounds() -> LogicalRect {
    card_below(updates_card_bounds(), ASSISTANT_CARD_HEIGHT_DIP)
}

fn card_below(card: LogicalRect, height_dip: f32) -> LogicalRect {
    LogicalRect::new(card.x, card.bottom() + CARD_GAP_DIP, card.width, height_dip)
}

pub fn assistant_control_bounds() -> LogicalRect {
    let card = assistant_card_bounds();
    control_bounds(card, card.right() - CARD_PADDING_DIP)
}

fn site_bounds(index: usize) -> LogicalRect {
    let columns: [LogicalRect; SITE_COLUMN_COUNT] = split_evenly(LogicalRect::new(
        MARGIN_DIP,
        CONTENT_Y_DIP + (SITE_HEIGHT_DIP + SITE_GAP_DIP) * (index / SITE_COLUMN_COUNT) as f32,
        CONTENT_WIDTH_DIP + SITE_GAP_DIP,
        SITE_HEIGHT_DIP,
    ));
    let place = columns[index % SITE_COLUMN_COUNT];
    LogicalRect::new(place.x, place.y, place.width - SITE_GAP_DIP, place.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERY_STEP: [WelcomeStep; 4] = [
        WelcomeStep::Practice,
        WelcomeStep::Personalize,
        WelcomeStep::Buttons,
        WelcomeStep::News,
    ];

    #[test]
    fn the_tour_leads_forward_and_back() {
        assert_eq!(WelcomeStep::Practice.previous(), None);
        assert_eq!(WelcomeStep::Practice.next(), Some(WelcomeStep::Personalize));
        assert_eq!(WelcomeStep::Personalize.next(), Some(WelcomeStep::Buttons));
        assert_eq!(WelcomeStep::Buttons.previous(), Some(WelcomeStep::Personalize));
        assert_eq!(WelcomeStep::Buttons.next(), None);
        assert_eq!(WelcomeStep::News.next(), None);
        assert_eq!(WelcomeStep::News.previous(), None);
    }

    #[test]
    fn controls_neither_overlap_nor_leave_the_window() {
        for language in UiLanguage::ALL.iter().copied() {
            for step in EVERY_STEP {
                let controls = controls_of(step, language);
                for (index, (command, bounds)) in controls.iter().enumerate() {
                    assert!(bounds.right() <= WINDOW_WIDTH_DIP - MARGIN_DIP + 0.01, "{command:?}");
                    assert!(bounds.bottom() < step.window_height_dip(), "{command:?}");
                    for (other, other_bounds) in &controls[index + 1..] {
                        let is_apart = bounds.right() <= other_bounds.x + 0.01
                            || other_bounds.right() <= bounds.x + 0.01
                            || bounds.bottom() <= other_bounds.y
                            || other_bounds.bottom() <= bounds.y;
                        assert!(is_apart, "{command:?} and {other:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_keyboard_reaches_every_control() {
        for step in EVERY_STEP {
            let controls = controls_of(step, UiLanguage::Turkish);
            let mut focused = None;
            for (command, _) in &controls {
                focused = Some(next_focus(step, UiLanguage::Turkish, focused, false));
                assert_eq!(focused, Some(*command));
            }
            let last = controls.last().map(|(command, _)| *command);
            assert_eq!(Some(next_focus(step, UiLanguage::Turkish, None, true)), last);
        }
    }
}
