//! Shows the weekday of a selected date and how far away it is, and converts a
//! time in another time zone.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, ActionPlacement, SelectionAction,
};
use crate::constants::action_constants::{ACTION_ID_DATE_AND_TIME, RESULT_LABEL_PREFIX};
use crate::constants::theme_palette::{GLYPH_CALENDAR, GLYPH_CLOCK};
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::calendar_date::CalendarDate;
use crate::domain::selection_context::SelectionContext;
use crate::domain::zoned_time::ZonedTime;
use crate::localization::ui_text::UiText;
use crate::platform::language_format::{relative_day, weekday_name};
use crate::platform::local_time::{local_time_of, write_time};
use crate::platform::user_locale::known_date_words;

pub struct DateAndTimeAction;

impl DateAndTimeAction {
    /// Such as `Monday, in 82 days`.
    fn describe_date(text: &str, environment: &ActionEnvironment) -> Option<String> {
        // Spares every other selection the search for the names of the months.
        if !text.contains(|character: char| character.is_ascii_digit()) {
            return None;
        }
        let locale_name = environment.text.locale_name;
        let order = environment.region.date_order;
        let date = CalendarDate::parse(text, order, &known_date_words(locale_name))?;
        let distance = relative_day(date.days() - environment.today.days(), locale_name)?;
        let weekday = weekday_name(date, locale_name);
        Some(format!("{weekday}, {distance}"))
    }

    /// The time, and the day if it is another one.
    fn convert_time(
        text: &str,
        environment: &ActionEnvironment,
    ) -> Option<(String, Option<String>)> {
        let zoned = ZonedTime::parse(text)?;
        let local = local_time_of(zoned)?;
        let days = local.date.days() - environment.today.days();
        if days == 0 && local.minutes_of_day == zoned.minutes_of_day {
            return None;
        }
        let day = if days == 0 {
            None
        } else {
            Some(relative_day(days, environment.text.locale_name)?)
        };
        Some((write_time(local), day))
    }
}

impl SelectionAction for DateAndTimeAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_DATE_AND_TIME
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.settings_label_dates
    }

    fn settings_hint(&self, text: &UiText) -> &'static str {
        text.settings_hint_dates
    }

    fn settings_glyph(&self) -> char {
        GLYPH_CALENDAR
    }

    fn placement(&self) -> ActionPlacement {
        ActionPlacement::Result
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        let text = context.trimmed_text();
        let (label, tooltip, glyph) = match Self::convert_time(text, environment) {
            Some((time, day)) => {
                let day = day.map(|day| format!(" ({day})")).unwrap_or_default();
                let label = format!("{RESULT_LABEL_PREFIX}{time}{day}");
                (label, environment.result_tooltip(context), GLYPH_CLOCK)
            }
            None => {
                let description = Self::describe_date(text, environment)?;
                (description, environment.text.tooltip_result_copy, GLYPH_CALENDAR)
            }
        };
        Some(ActionDescriptor::accented_label(ACTION_ID_DATE_AND_TIME, tooltip, glyph, label))
    }

    fn execute(&self, context: &SelectionContext, environment: &ActionEnvironment) -> ActionEffect {
        let text = context.trimmed_text();
        if let Some((time, _)) = Self::convert_time(text, environment) {
            return ActionEffect::replace_or_copy(context, &time);
        }
        Self::describe_date(text, environment).map_or(ActionEffect::None, ActionEffect::CopyText)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::PhysicalPoint;
    use crate::localization::turkish::TURKISH;

    #[test]
    fn a_date_shows_its_weekday_and_distance() {
        let today = CalendarDate::try_new(2026, 12, 23).expect("a date");
        let environment = ActionEnvironment { today, ..ActionEnvironment::with_text(&TURKISH) };
        for (text, expected) in [
            ("15 Mart 2027", "Pazartesi, 82 gün sonra"),
            ("23.12.2026", "Çarşamba, bugün"),
            ("20.12.2026", "Pazar, 3 gün önce"),
        ] {
            let context = SelectionContext::try_new(text.to_string(), PhysicalPoint::new(0, 0))
                .expect("a selection");
            let descriptor = DateAndTimeAction.evaluate(&context, &environment).expect("a result");
            assert_eq!(descriptor.display_label.as_deref(), Some(expected));
            // A date is never replaced, because it says more than the result.
            assert_eq!(
                DateAndTimeAction.execute(&context, &environment),
                ActionEffect::CopyText(expected.to_string())
            );
        }
    }
}
