//! Colors for writing and signs that can be read in every theme.

use rsing_render::{active_palette, Color, PANEL, TEXT};

pub(crate) fn luminance(color: Color) -> f32 {
    let [r, g, b] = [0, 1, 2].map(|i| {
        let v = color.resolved().0[i];
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub(crate) fn contrast(a: Color, b: Color) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `color` for writing on a card, moved toward the text color only as far as
/// light themes need it. Text needs a contrast of 4.5, large text and signs 3.
pub fn ink(color: Color, ratio: f32) -> Color {
    (0..=10)
        .map(|step| color.lerp(TEXT, step as f32 / 10.0))
        .find(|c| contrast(*c, PANEL) >= ratio)
        .unwrap_or(TEXT)
}

/// The color for what works, is connected or done.
pub fn good() -> Color {
    active_palette().good()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_render::{palette_for, set_active_palette, BUILTIN_THEME_NAMES, DANGER, GOLD};

    #[test]
    fn gold_can_be_read_and_good_never_looks_like_a_warning() {
        let previous = active_palette();
        for theme in BUILTIN_THEME_NAMES {
            set_active_palette(palette_for(theme, "main_menu"));
            assert!(contrast(ink(GOLD, 4.5), PANEL) >= 4.5, "{theme}");
            // Dark themes keep their gold.
            if luminance(PANEL) < 0.2 {
                assert_eq!(ink(GOLD, 4.5).0, GOLD.resolved().0, "{theme}");
            }
            let [red, green, _, _] = good().resolved().0;
            assert!(green > red, "{theme}: good is a warm color");
            let [red, green, _, _] = DANGER.resolved().0;
            assert!(red > green, "{theme}");
        }
        set_active_palette(previous);
    }
}
