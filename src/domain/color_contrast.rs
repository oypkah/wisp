//! Keeps freely chosen colors readable, using the WCAG contrast formula.

use crate::constants::theme_palette::RgbaColor;

/// WCAG AA for normal text.
pub const MINIMUM_TEXT_CONTRAST: f32 = 4.5;
const BLENDING_STEP_COUNT: u8 = 20;

const BLACK: RgbaColor = RgbaColor::new(0x00, 0x00, 0x00, 0xFF);
const WHITE: RgbaColor = RgbaColor::new(0xFF, 0xFF, 0xFF, 0xFF);

/// Lightens or darkens `color` just enough to stand out from every background.
pub fn make_readable_on(color: RgbaColor, backgrounds: &[RgbaColor]) -> RgbaColor {
    let is_readable = |candidate: RgbaColor| {
        backgrounds
            .iter()
            .all(|&background| contrast_ratio(candidate, background) >= MINIMUM_TEXT_CONTRAST)
    };
    let is_on_dark = backgrounds
        .iter()
        .all(|&background| more_readable_on(background, BLACK, WHITE) == WHITE);
    let target = if is_on_dark { WHITE } else { BLACK };
    (0..=BLENDING_STEP_COUNT)
        .map(|step| blend(color, target, f32::from(step) / f32::from(BLENDING_STEP_COUNT)))
        .find(|&candidate| is_readable(candidate))
        .unwrap_or(target)
}

pub fn more_readable_on(background: RgbaColor, first: RgbaColor, second: RgbaColor) -> RgbaColor {
    if contrast_ratio(first, background) >= contrast_ratio(second, background) {
        first
    } else {
        second
    }
}

fn contrast_ratio(first: RgbaColor, second: RgbaColor) -> f32 {
    let (first, second) = (relative_luminance(first), relative_luminance(second));
    (first.max(second) + 0.05) / (first.min(second) + 0.05)
}

fn relative_luminance(color: RgbaColor) -> f32 {
    let linear = |channel: f32| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    let (red, green, blue, _) = color.normalized_channels();
    0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
}

fn blend(from: RgbaColor, to: RgbaColor, amount: f32) -> RgbaColor {
    let mix = |from: u8, to: u8| {
        (f32::from(from) + (f32::from(to) - f32::from(from)) * amount).round() as u8
    };
    RgbaColor::new(
        mix(from.red, to.red),
        mix(from.green, to.green),
        mix(from.blue, to.blue),
        from.alpha,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::theme_palette::{DARK_THEME, LIGHT_THEME};

    #[test]
    fn contrast_matches_the_wcag_reference_values() {
        assert!((contrast_ratio(BLACK, WHITE) - 21.0).abs() < 0.01);
        assert!((contrast_ratio(WHITE, WHITE) - 1.0).abs() < 0.01);
    }

    #[test]
    fn any_color_becomes_readable_in_both_themes() {
        for theme in [DARK_THEME, LIGHT_THEME] {
            let backgrounds = [theme.window_background, theme.card_background];
            for color in [BLACK, WHITE, RgbaColor::new(0x00, 0x00, 0xFF, 0xFF)] {
                let readable = make_readable_on(color, &backgrounds);
                for background in backgrounds {
                    assert!(contrast_ratio(readable, background) >= MINIMUM_TEXT_CONTRAST);
                }
            }
        }
    }

    #[test]
    fn readable_colors_stay_as_chosen() {
        let color = RgbaColor::new(0x5C, 0xE1, 0xE6, 0xFF);
        assert_eq!(make_readable_on(color, &[DARK_THEME.card_background]), color);
    }
}
