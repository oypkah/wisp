//! Recognizes CSS/hex color literals (`#RGB`, `#RRGGBB`, `rgb(r, g, b)`),
//! renders a live color swatch inside the pill, and copies the converted format.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, ActionPlacement, SelectionAction,
};
use crate::constants::action_constants::{
    ACTION_ID_COLOR_PREVIEW, HEX_COLOR_PREFIX, RGB_FUNCTION_PREFIX, RGBA_FUNCTION_PREFIX,
};
use crate::constants::theme_palette::{GLYPH_COLOR, RgbaColor};
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::selection_context::SelectionContext;
use crate::localization::ui_text::UiText;

#[derive(Clone, Debug, PartialEq, Eq)]
struct ParsedColorMatch {
    swatch_color: RgbaColor,
    complementary_representation: String,
}

pub struct ColorPreviewAction;

impl ColorPreviewAction {
    fn parse_color_literal(candidate: &str) -> Option<ParsedColorMatch> {
        let trimmed = candidate.trim().trim_end_matches(';').trim();
        if let Some(hex_body) = trimmed.strip_prefix(HEX_COLOR_PREFIX) {
            return Self::parse_hex_literal(hex_body);
        }

        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with(RGB_FUNCTION_PREFIX) || lower.starts_with(RGBA_FUNCTION_PREFIX) {
            return Self::parse_rgb_function(trimmed);
        }

        None
    }

    fn parse_hex_literal(hex_digits: &str) -> Option<ParsedColorMatch> {
        if !hex_digits.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return None;
        }

        let parse_pair = |start: usize| u8::from_str_radix(&hex_digits[start..start + 2], 16).ok();
        let expand_nibble = |index: usize| {
            let value = u8::from_str_radix(&hex_digits[index..index + 1], 16).ok()?;
            Some((value << 4) | value)
        };

        let (red, green, blue, alpha) = match hex_digits.len() {
            3 => (expand_nibble(0)?, expand_nibble(1)?, expand_nibble(2)?, 0xFF),
            6 => (parse_pair(0)?, parse_pair(2)?, parse_pair(4)?, 0xFF),
            8 => (parse_pair(0)?, parse_pair(2)?, parse_pair(4)?, parse_pair(6)?),
            _ => return None,
        };

        let swatch_color = RgbaColor::new(red, green, blue, alpha);
        let complementary_representation = format!("rgb({red}, {green}, {blue})");
        Some(ParsedColorMatch {
            swatch_color,
            complementary_representation,
        })
    }

    fn parse_rgb_function(input: &str) -> Option<ParsedColorMatch> {
        let open_paren = input.find('(')?;
        let close_paren = input.strip_suffix(')')?;
        let arguments = &close_paren[open_paren + 1..];
        let components: Vec<&str> = arguments.split(',').map(str::trim).collect();
        if components.len() != 3 && components.len() != 4 {
            return None;
        }

        let red: u8 = components[0].parse().ok()?;
        let green: u8 = components[1].parse().ok()?;
        let blue: u8 = components[2].parse().ok()?;

        let swatch_color = RgbaColor::new(red, green, blue, 0xFF);
        let complementary_representation = swatch_color.to_hex_code();
        Some(ParsedColorMatch {
            swatch_color,
            complementary_representation,
        })
    }
}

impl SelectionAction for ColorPreviewAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_COLOR_PREVIEW
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.settings_label_color
    }

    fn settings_hint(&self, text: &UiText) -> &'static str {
        text.settings_hint_color
    }

    fn settings_glyph(&self) -> char {
        GLYPH_COLOR
    }

    fn placement(&self) -> ActionPlacement {
        ActionPlacement::Result
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        let parsed = Self::parse_color_literal(context.trimmed_text())?;
        Some(ActionDescriptor::swatch_with_label(
            ACTION_ID_COLOR_PREVIEW,
            environment.text.tooltip_copy_color,
            parsed.swatch_color,
            parsed.complementary_representation,
        ))
    }

    fn execute(
        &self,
        context: &SelectionContext,
        _environment: &ActionEnvironment,
    ) -> ActionEffect {
        Self::parse_color_literal(context.trimmed_text())
            .map_or(ActionEffect::None, |parsed| {
                ActionEffect::CopyText(parsed.complementary_representation)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_short_and_full_hex_colors_and_offers_rgb() {
        let full = ColorPreviewAction::parse_color_literal("#2BE4EA").expect("valid hex");
        assert_eq!(full.swatch_color, RgbaColor::new(0x2B, 0xE4, 0xEA, 0xFF));
        assert_eq!(full.complementary_representation, "rgb(43, 228, 234)");

        let short = ColorPreviewAction::parse_color_literal("#0F8").expect("valid 3-digit hex");
        assert_eq!(short.swatch_color, RgbaColor::new(0x00, 0xFF, 0x88, 0xFF));
    }

    #[test]
    fn parses_rgb_function_and_offers_hex() {
        let rgb =
            ColorPreviewAction::parse_color_literal("rgb(43, 228, 234)").expect("valid rgb()");
        assert_eq!(rgb.complementary_representation, "#2BE4EA");
    }
}
