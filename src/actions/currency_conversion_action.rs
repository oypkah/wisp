//! Converts a selected amount of money into the user's currency.

use std::borrow::Cow;

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, ActionPlacement, SelectionAction,
};
use crate::constants::action_constants::ACTION_ID_CURRENCY_CONVERSION;
use crate::constants::currency_constants::{
    APPROXIMATE_RESULT_PREFIX, PENDING_RESULT_FACTOR, PENDING_RESULT_LABEL, RATE_DATE_SEPARATOR,
};
use crate::constants::theme_palette::GLYPH_MONEY;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::currency::MoneyAmount;
use crate::domain::selection_context::SelectionContext;
use crate::domain::written_number::NumberNotation;
use crate::exchange_rates::exchange_rate_provider::RateAvailability;
use crate::localization::english::ENGLISH;
use crate::localization::ui_text::{DATE_PLACEHOLDER, UiText};
use crate::platform::language_format::month_and_day;

pub struct CurrencyConversionAction;

impl CurrencyConversionAction {
    fn parse(
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<(MoneyAmount, NumberNotation)> {
        let mut notation = NumberNotation::new(environment.region.separators);
        let amount = MoneyAmount::parse(
            context.trimmed_text(),
            &mut notation,
            environment.region.currency,
            &[environment.text.currency_names, ENGLISH.currency_names],
        )?;
        (amount.currency != environment.target_currency).then_some((amount, notation))
    }

    fn convert(context: &SelectionContext, environment: &ActionEnvironment) -> Option<String> {
        let RateAvailability::Available { rates, .. } = &environment.exchange_rates else {
            return None;
        };
        let (amount, notation) = Self::parse(context, environment)?;
        let converted = rates.convert(amount, environment.target_currency)?;
        Some(converted.write(&notation, environment.region.separators))
    }
}

impl SelectionAction for CurrencyConversionAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_CURRENCY_CONVERSION
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.settings_label_currency
    }

    fn settings_hint(&self, text: &UiText) -> &'static str {
        text.settings_hint_currency
    }

    fn settings_glyph(&self) -> char {
        GLYPH_MONEY
    }

    fn placement(&self) -> ActionPlacement {
        ActionPlacement::Result
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        let text = environment.text;
        let (amount, notation) = Self::parse(context, environment)?;
        let describe = |label, tooltip: Cow<'static, str>| {
            ActionDescriptor::accented_label(
                ACTION_ID_CURRENCY_CONVERSION,
                tooltip,
                GLYPH_MONEY,
                label,
            )
        };
        match &environment.exchange_rates {
            RateAvailability::Missing => {
                let expected = MoneyAmount {
                    value: amount.value * PENDING_RESULT_FACTOR,
                    currency: environment.target_currency,
                }
                .write(&notation, environment.region.separators);
                Some(ActionDescriptor {
                    width_sample: Some(format!("{APPROXIMATE_RESULT_PREFIX}{expected}")),
                    needs_exchange_rates: true,
                    ..describe(PENDING_RESULT_LABEL.to_string(), Cow::default())
                })
            }
            RateAvailability::Available { rates, is_outdated } => {
                let result = Self::convert(context, environment)?;
                let date = month_and_day(rates.date, text.locale_name);
                let tooltip = text.tooltip_rate_date.replace(DATE_PLACEHOLDER, &date);
                let mut label = format!("{APPROXIMATE_RESULT_PREFIX}{result}");
                if *is_outdated {
                    label = format!("{label}{RATE_DATE_SEPARATOR}{date}");
                }
                Some(describe(label, tooltip.into()))
            }
            RateAvailability::Unavailable => {
                Some(describe(text.label_rates_unavailable.to_string(), Cow::default()))
            }
        }
    }

    fn execute(&self, context: &SelectionContext, environment: &ActionEnvironment) -> ActionEffect {
        Self::convert(context, environment).map_or(ActionEffect::None, |result| {
            ActionEffect::replace_or_copy(context, &result)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::domain::currency::tests::DESCRIPTION;
    use crate::domain::currency::{Currency, ExchangeRates};
    use crate::domain::geometry::PhysicalPoint;
    use crate::domain::regional_format::RegionalFormat;
    use crate::domain::selection_context::SelectionEditability;
    use crate::domain::written_number::NumberSeparators;
    use crate::localization::turkish::TURKISH;

    fn environment(exchange_rates: RateAvailability) -> ActionEnvironment {
        let lira = Currency::from_code("TRY").expect("a currency");
        ActionEnvironment {
            region: RegionalFormat {
                separators: NumberSeparators::with_decimal(','),
                currency: lira,
                ..RegionalFormat::default()
            },
            target_currency: lira,
            exchange_rates,
            ..ActionEnvironment::with_text(&TURKISH)
        }
    }

    fn available(is_outdated: bool) -> RateAvailability {
        let rates = Rc::new(ExchangeRates::parse(DESCRIPTION).expect("rates"));
        RateAvailability::Available { rates, is_outdated }
    }

    fn select(text: &str) -> SelectionContext {
        SelectionContext::try_new(text.to_string(), PhysicalPoint::new(0, 0))
            .expect("a selection")
            .with_editability(SelectionEditability::ReadOnly)
    }

    #[test]
    fn amounts_are_converted_with_the_rate_of_the_day() {
        let environment = environment(available(false));
        let action = CurrencyConversionAction;
        let descriptor = action.evaluate(&select("$50"), &environment).expect("a result");
        assert_eq!(descriptor.display_label.as_deref(), Some("≈ 2.000,00 ₺"));
        assert!(descriptor.tooltip.contains("22 Aralık"));
        assert_eq!(
            action.execute(&select("$50"), &environment),
            ActionEffect::CopyText("2.000,00 ₺".to_string())
        );
        assert_eq!(action.evaluate(&select("50 TL"), &environment), None);
    }

    #[test]
    fn an_old_rate_shows_its_date_but_does_not_copy_it() {
        let environment = environment(available(true));
        let action = CurrencyConversionAction;
        let descriptor = action.evaluate(&select("50 dolar"), &environment).expect("a result");
        assert_eq!(descriptor.display_label.as_deref(), Some("≈ 2.000,00 ₺ · 22 Aralık"));
        assert_eq!(
            action.execute(&select("50 dolar"), &environment),
            ActionEffect::CopyText("2.000,00 ₺".to_string())
        );
    }

    #[test]
    fn missing_rates_are_asked_for_only_when_an_amount_is_selected() {
        let environment = environment(RateAvailability::Missing);
        let action = CurrencyConversionAction;
        let descriptor = action.evaluate(&select("$50"), &environment).expect("a placeholder");
        assert!(descriptor.needs_exchange_rates);
        assert_eq!(descriptor.width_sample.as_deref(), Some("≈ 2.500,00 ₺"));
        assert_eq!(action.execute(&select("$50"), &environment), ActionEffect::None);
        assert_eq!(action.evaluate(&select("50 apples"), &environment), None);
    }
}
