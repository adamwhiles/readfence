//! Colour tokens: every colour the chrome and documents use, derived from
//! the theme's palette. Text colours are solved for a contrast ratio instead
//! of being dimmed with a guessed alpha, so secondary text stays readable in
//! light, dark, and low-contrast themes alike.

use iced::theme::Palette;
use iced::{Color, Theme};
use std::cell::Cell;

/// WCAG AA for body text.
pub const AA: f32 = 4.5;
/// WCAG AA for large text and essential non-text marks.
pub const AA_LARGE: f32 = 3.0;

#[derive(Debug, Clone, Copy)]
pub struct Tokens {
    pub is_dark: bool,
    /// The reading surface: the theme's own background.
    pub page: Color,
    /// Toolbar, sidebar and status bar: a slight tint of the page.
    pub chrome: Color,
    /// Popovers, cards and panels that float above the page.
    pub raised: Color,
    /// Code blocks and inline-code chips.
    pub code: Color,
    pub border: Color,
    /// Heading underlines and other quiet rules.
    pub hairline: Color,
    /// Overlays for hovered and pressed controls, drawn over any surface.
    pub hover: Color,
    pub pressed: Color,
    /// The selected row or segment.
    pub selected: Color,
    /// Body text, at least 7:1 on the page.
    pub ink: Color,
    /// Paths, metadata, captions, inactive labels: at least 4.5:1.
    pub ink_secondary: Color,
    /// Placeholders and disabled labels only: at least 3:1.
    pub ink_tertiary: Color,
    /// Fills: primary buttons, toggles, selection.
    pub accent: Color,
    /// Text on an accent fill.
    pub on_accent: Color,
    /// Links and accent-coloured text, at least 4.5:1 on the page.
    pub accent_text: Color,
    pub warning_text: Color,
    pub danger_text: Color,
}

impl Tokens {
    /// The tokens for `theme`. Styles ask for them for every widget on
    /// every frame, so the last theme's tokens are kept.
    pub fn of(theme: &Theme) -> Self {
        thread_local! {
            static LAST: Cell<Option<(Palette, Tokens)>> = const { Cell::new(None) };
        }
        let palette = theme.palette();
        LAST.with(|last| match last.get() {
            Some((key, tokens)) if key == palette => tokens,
            _ => {
                let tokens = Self::derive(theme);
                last.set(Some((palette, tokens)));
                tokens
            }
        })
    }

    /// The tokens for a theme other than the current one (theme swatches),
    /// without disturbing the cache.
    pub fn of_uncached(theme: &Theme) -> Self {
        Self::derive(theme)
    }

    fn derive(theme: &Theme) -> Self {
        let p = theme.extended_palette();
        let page = opaque(p.background.base.color);
        let text = opaque(p.background.base.text);
        let chrome = mix(page, text, 0.04);
        let raised = mix(page, text, 0.07);
        let code = mix(page, text, 0.06);

        let ink = solve(text, page, 7.0);
        // Secondary text sits on every surface, so it is solved against the
        // one closest to the text colour, which is the hardest case.
        let ink_secondary = solve(mix(ink, page, 0.35), raised, AA);
        let ink_tertiary = solve(mix(ink, page, 0.55), raised, AA_LARGE);

        let accent = opaque(p.primary.base.color);
        let semantic = |color: Color| solve(opaque(color), page, AA);

        Self {
            is_dark: p.is_dark,
            page,
            chrome,
            raised,
            code,
            border: mix(page, text, 0.14),
            hairline: mix(page, text, 0.10),
            hover: Color { a: 0.07, ..text },
            pressed: Color { a: 0.12, ..text },
            selected: mix(chrome, accent, 0.18),
            ink,
            ink_secondary,
            ink_tertiary,
            accent,
            on_accent: opaque(p.primary.base.text),
            accent_text: semantic(accent),
            warning_text: semantic(p.warning.base.color),
            danger_text: semantic(p.danger.base.color),
        }
    }
}

/// Opaque blend: `amount` 0 is `base`, 1 is `tint`.
pub fn mix(base: Color, tint: Color, amount: f32) -> Color {
    Color {
        r: base.r + (tint.r - base.r) * amount,
        g: base.g + (tint.g - base.g) * amount,
        b: base.b + (tint.b - base.b) * amount,
        a: 1.0,
    }
}

fn opaque(color: Color) -> Color {
    Color { a: 1.0, ..color }
}

/// Relative luminance per WCAG 2.
pub fn luminance(color: Color) -> f32 {
    let channel = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

pub fn contrast(a: Color, b: Color) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The colour closest to `fg` that reaches `ratio` against `bg`, found by
/// moving `fg` towards white or black, whichever `bg` contrasts with more.
/// Returns that extreme if even it falls short.
pub fn solve(fg: Color, bg: Color, ratio: f32) -> Color {
    let fg = opaque(fg);
    if contrast(fg, bg) >= ratio {
        return fg;
    }
    let target = if contrast(Color::WHITE, bg) >= contrast(Color::BLACK, bg) {
        Color::WHITE
    } else {
        Color::BLACK
    };
    if contrast(target, bg) < ratio {
        return target;
    }
    // Contrast falls and then rises along the path to the extreme, so the
    // mixes that pass form one interval ending at the extreme.
    let (mut fails, mut passes) = (0.0_f32, 1.0_f32);
    for _ in 0..18 {
        let middle = (fails + passes) / 2.0;
        if contrast(mix(fg, target, middle), bg) >= ratio {
            passes = middle;
        } else {
            fails = middle;
        }
    }
    mix(fg, target, passes)
}

#[cfg(test)]
mod tests {
    use super::{AA, AA_LARGE, Tokens, contrast, solve};
    use crate::app::App;
    use iced::Color;

    #[test]
    fn solve_reaches_the_ratio_and_keeps_good_colours() {
        let page = Color::from_rgb8(0x28, 0x2a, 0x36);
        let dim = Color::from_rgb8(0x50, 0x52, 0x60);
        assert!(contrast(solve(dim, page, AA), page) >= AA);
        // A colour on the wrong side of the background still gets there.
        let light_page = Color::from_rgb8(0xee, 0xee, 0xee);
        let pale = Color::from_rgb8(0xf8, 0xf8, 0xf8);
        assert!(contrast(solve(pale, light_page, AA), light_page) >= AA);
        // Already readable: unchanged.
        assert_eq!(solve(Color::WHITE, page, AA), Color::WHITE);
    }

    #[test]
    fn every_theme_meets_the_contrast_targets() {
        for theme in App::available_themes() {
            let t = Tokens::of(&theme);
            let check = |name: &str, fg: Color, bg: Color, ratio: f32| {
                let actual = contrast(fg, bg);
                assert!(
                    actual >= ratio - 0.01,
                    "{theme}: {name} is {actual:.2}:1, needs {ratio}:1"
                );
            };
            check("ink on page", t.ink, t.page, 7.0);
            check("ink on chrome", t.ink, t.chrome, AA);
            check("ink on code", t.ink, t.code, AA);
            check("ink on selected", t.ink, t.selected, AA);
            for (surface, bg) in [("page", t.page), ("chrome", t.chrome), ("raised", t.raised)] {
                check(&format!("secondary on {surface}"), t.ink_secondary, bg, AA);
                check(
                    &format!("tertiary on {surface}"),
                    t.ink_tertiary,
                    bg,
                    AA_LARGE,
                );
            }
            check("links on page", t.accent_text, t.page, AA);
            check("warning on page", t.warning_text, t.page, AA);
            check("danger on page", t.danger_text, t.page, AA);
            check("text on accent", t.on_accent, t.accent, AA_LARGE);
        }
    }
}
