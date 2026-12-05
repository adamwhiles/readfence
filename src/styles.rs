//! Widget styles, all built from [`Tokens`] so every theme gets the same
//! hierarchy: the page in the theme's own background, chrome a slight tint
//! of it, and text in contrast-checked inks.

use crate::tokens::Tokens;
use iced::widget::{
    button, container, pick_list, scrollable, text, text_editor, text_input, toggler,
};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

/// Buttons, inputs, rows and code blocks.
pub const RADIUS: f32 = 6.0;
/// Chips and key caps.
pub const RADIUS_SMALL: f32 = 4.0;
/// Popovers, dialogs and cards.
pub const RADIUS_LARGE: f32 = 10.0;

fn border(color: Color) -> Border {
    Border {
        radius: RADIUS.into(),
        color,
        width: 1.0,
    }
}

fn rounded(radius: f32) -> Border {
    Border {
        radius: radius.into(),
        ..Default::default()
    }
}

// ---- Text --------------------------------------------------------------

pub fn text_secondary(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(Tokens::of(theme).ink_secondary),
    }
}

pub fn text_accent(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(Tokens::of(theme).accent_text),
    }
}

pub fn text_danger(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(Tokens::of(theme).danger_text),
    }
}

// ---- Surfaces ----------------------------------------------------------

pub fn style_app_background(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    container::Style {
        background: Some(t.page.into()),
        text_color: Some(t.ink),
        ..Default::default()
    }
}

/// Toolbar, sidebar, status bar and find bar.
pub fn style_chrome(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    container::Style {
        background: Some(t.chrome.into()),
        text_color: Some(t.ink),
        ..Default::default()
    }
}

pub fn style_status_bar(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    container::Style {
        background: Some(t.chrome.into()),
        text_color: Some(t.ink_secondary),
        ..Default::default()
    }
}

/// Anything that floats above the page: menus, the prompt card, Settings.
pub fn style_panel(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    container::Style {
        background: Some(t.raised.into()),
        text_color: Some(t.ink),
        border: Border {
            radius: RADIUS_LARGE.into(),
            color: t.border,
            width: 1.0,
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if t.is_dark { 0.28 } else { 0.14 }),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        ..Default::default()
    }
}

/// A recessed box inside chrome or a panel: the segmented control's track,
/// the welcome screen's shortcut list.
pub fn style_subtle_panel(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    container::Style {
        background: Some(t.code.into()),
        border: border(t.border),
        ..Default::default()
    }
}

pub fn style_code_block(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    container::Style {
        background: Some(t.code.into()),
        border: rounded(RADIUS),
        ..Default::default()
    }
}

pub fn style_table(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    container::Style {
        border: border(t.border),
        ..Default::default()
    }
}

pub fn style_rule(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Tokens::of(theme).hairline.into()),
        ..Default::default()
    }
}

/// Key caps and small labels.
pub fn style_badge(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    container::Style {
        background: Some(t.code.into()),
        text_color: Some(t.ink_secondary),
        border: Border {
            radius: RADIUS_SMALL.into(),
            color: t.border,
            width: 1.0,
        },
        ..Default::default()
    }
}

/// The accent-outlined target shown while files are dragged over the window.
pub fn style_drop_overlay(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    container::Style {
        background: Some(Color { a: 0.88, ..t.page }.into()),
        text_color: Some(t.accent_text),
        border: Border {
            radius: RADIUS_LARGE.into(),
            color: t.accent,
            width: 2.0,
        },
        ..Default::default()
    }
}

pub fn style_update_banner(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    container::Style {
        background: Some(crate::tokens::mix(t.chrome, t.accent, 0.12).into()),
        text_color: Some(t.ink),
        ..Default::default()
    }
}

// ---- Text areas ----------------------------------------------------------

pub fn style_selectable_prose(theme: &Theme, _status: text_editor::Status) -> text_editor::Style {
    let t = Tokens::of(theme);
    text_editor::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border {
            width: 0.0,
            ..Default::default()
        },
        placeholder: t.ink_tertiary,
        value: t.ink,
        selection: Color {
            a: 0.38,
            ..t.accent
        },
    }
}

/// Code inside a code block; the block's container paints the background.
pub fn style_selectable_code(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    style_selectable_prose(theme, status)
}

pub fn style_source_editor(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    style_selectable_prose(theme, status)
}

pub fn style_picker(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let t = Tokens::of(theme);
    let hovered = !matches!(status, pick_list::Status::Active);
    pick_list::Style {
        text_color: t.ink,
        placeholder_color: t.ink_tertiary,
        handle_color: t.ink_secondary,
        background: Background::Color(if hovered { t.hover } else { Color::TRANSPARENT }),
        border: border(t.border),
    }
}

pub fn style_scrollable(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let t = Tokens::of(theme);
    let hovered = !matches!(status, scrollable::Status::Active { .. });
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: Background::Color(Color {
                a: if hovered { 0.35 } else { 0.18 },
                ..t.ink
            }),
            border: rounded(RADIUS_SMALL),
        },
    };

    let mut style = scrollable::default(theme, status);
    style.vertical_rail = rail;
    style.horizontal_rail = rail;
    style
}

pub fn style_toggler(theme: &Theme, status: toggler::Status) -> toggler::Style {
    let t = Tokens::of(theme);
    let (on, hovered, disabled) = match status {
        toggler::Status::Active { is_toggled } => (is_toggled, false, false),
        toggler::Status::Hovered { is_toggled } => (is_toggled, true, false),
        toggler::Status::Disabled { is_toggled } => (is_toggled, false, true),
    };
    let fade = |color: Color, a: f32| Color {
        a: color.a * a,
        ..color
    };
    let dim = if disabled { 0.45 } else { 1.0 };
    // An off switch keeps a light knob and an outlined track; iced's
    // default draws a dark knob in a dark track that disappears.
    let (track, knob, outline) = if on {
        let track = if hovered {
            crate::tokens::mix(t.accent, t.ink, 0.12)
        } else {
            t.accent
        };
        (track, t.on_accent, Color::TRANSPARENT)
    } else {
        (
            t.code,
            if hovered { t.ink } else { t.ink_secondary },
            t.border,
        )
    };
    toggler::Style {
        background: fade(track, dim).into(),
        background_border_width: 1.0,
        background_border_color: fade(outline, dim),
        foreground: fade(knob, dim).into(),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: None,
        border_radius: None,
        padding_ratio: 0.1,
    }
}

// ---- Buttons ---------------------------------------------------------------

fn overlay(t: &Tokens, status: button::Status) -> Color {
    match status {
        button::Status::Hovered => t.hover,
        button::Status::Pressed => t.pressed,
        button::Status::Active | button::Status::Disabled => Color::TRANSPARENT,
    }
}

/// The one filled, accent button on a screen.
pub fn style_btn_primary(theme: &Theme, status: button::Status) -> button::Style {
    let t = Tokens::of(theme);
    let background = match status {
        button::Status::Hovered => crate::tokens::mix(t.accent, t.ink, 0.12),
        button::Status::Pressed => crate::tokens::mix(t.accent, t.ink, 0.22),
        button::Status::Active => t.accent,
        button::Status::Disabled => Color { a: 0.4, ..t.accent },
    };
    button::Style {
        background: Some(background.into()),
        text_color: t.on_accent,
        border: rounded(RADIUS),
        ..Default::default()
    }
}

/// A borderless button: text that lights up under the pointer.
pub fn style_btn_ghost(theme: &Theme, status: button::Status) -> button::Style {
    let t = Tokens::of(theme);
    button::Style {
        background: Some(overlay(&t, status).into()),
        text_color: if status == button::Status::Disabled {
            t.ink_tertiary
        } else {
            t.ink
        },
        border: rounded(RADIUS),
        ..Default::default()
    }
}

/// Like [`style_btn_ghost`] in secondary ink: close buttons and other
/// controls that should not compete with the content.
pub fn style_btn_ghost_dim(theme: &Theme, status: button::Status) -> button::Style {
    let t = Tokens::of(theme);
    button::Style {
        background: Some(overlay(&t, status).into()),
        text_color: match status {
            button::Status::Hovered | button::Status::Pressed => t.ink,
            button::Status::Active => t.ink_secondary,
            button::Status::Disabled => t.ink_tertiary,
        },
        border: rounded(RADIUS),
        ..Default::default()
    }
}

/// A quiet button that still reads as a button: outlined.
pub fn style_btn_secondary(theme: &Theme, status: button::Status) -> button::Style {
    let t = Tokens::of(theme);
    button::Style {
        background: Some(overlay(&t, status).into()),
        text_color: if status == button::Status::Disabled {
            t.ink_tertiary
        } else {
            t.ink
        },
        border: border(t.border),
        ..Default::default()
    }
}

/// An unselected segment, or a toolbar toggle that is off.
pub fn style_btn_seg(theme: &Theme, status: button::Status) -> button::Style {
    let t = Tokens::of(theme);
    button::Style {
        background: Some(overlay(&t, status).into()),
        text_color: match status {
            button::Status::Hovered | button::Status::Pressed => t.ink,
            button::Status::Active => t.ink_secondary,
            button::Status::Disabled => t.ink_tertiary,
        },
        border: rounded(RADIUS),
        ..Default::default()
    }
}

/// The selected segment, or a toolbar toggle that is on.
pub fn style_btn_seg_active(theme: &Theme, status: button::Status) -> button::Style {
    let t = Tokens::of(theme);
    button::Style {
        background: Some(t.page.into()),
        text_color: if status == button::Status::Disabled {
            t.ink_tertiary
        } else {
            t.ink
        },
        border: border(t.border),
        ..Default::default()
    }
}

/// The sidebar row being read: a tint, same weight and ink as the others.
pub fn style_file_active(theme: &Theme, status: button::Status) -> button::Style {
    let t = Tokens::of(theme);
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => {
            crate::tokens::mix(t.selected, t.ink, 0.05)
        }
        _ => t.selected,
    };
    button::Style {
        background: Some(background.into()),
        text_color: t.ink,
        border: rounded(RADIUS),
        ..Default::default()
    }
}

pub fn style_file_inactive(theme: &Theme, status: button::Status) -> button::Style {
    let t = Tokens::of(theme);
    button::Style {
        background: Some(overlay(&t, status).into()),
        text_color: t.ink,
        border: rounded(RADIUS),
        ..Default::default()
    }
}

/// An outline entry: secondary ink until pointed at.
pub fn style_outline_entry(theme: &Theme, status: button::Status) -> button::Style {
    style_btn_seg(theme, status)
}

/// A code block's Copy button, over the code.
pub fn style_btn_copy(theme: &Theme, status: button::Status) -> button::Style {
    let t = Tokens::of(theme);
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => t.raised,
        _ => t.code,
    };
    button::Style {
        background: Some(background.into()),
        text_color: match status {
            button::Status::Hovered | button::Status::Pressed => t.ink,
            _ => t.ink_secondary,
        },
        border: border(t.border),
        ..Default::default()
    }
}

/// Dividers between regions: under the toolbar, beside the sidebar.
pub fn style_divider(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Tokens::of(theme).border.into()),
        ..Default::default()
    }
}

/// A block quote's bar.
pub fn style_quote_bar(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Tokens::of(theme).ink_tertiary.into()),
        border: rounded(1.5),
        ..Default::default()
    }
}

/// Covers the quote bar's container except for the bar's own strip.
pub fn style_quote_inner(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Tokens::of(theme).page.into()),
        ..Default::default()
    }
}

/// Quotes and the smallest headings, in secondary ink.
pub fn style_prose_secondary(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    text_editor::Style {
        value: Tokens::of(theme).ink_secondary,
        ..style_selectable_prose(theme, status)
    }
}

// ---- 0.6 layout: toolbar, panels, find, drawer ----------------------------

/// Placeholders and line numbers: at least 3:1.
pub fn text_tertiary(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(Tokens::of(theme).ink_tertiary),
    }
}

/// A toolbar button whose panel or mode is on.
pub fn style_btn_toggled(theme: &Theme, status: button::Status) -> button::Style {
    let t = Tokens::of(theme);
    button::Style {
        background: Some(
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    crate::tokens::mix(t.selected, t.ink, 0.06)
                }
                _ => t.selected,
            }
            .into(),
        ),
        text_color: t.ink,
        border: rounded(RADIUS),
        ..Default::default()
    }
}

/// The section being read, in the outline.
pub fn style_outline_current(theme: &Theme, status: button::Status) -> button::Style {
    let t = Tokens::of(theme);
    button::Style {
        background: Some(
            match status {
                button::Status::Hovered | button::Status::Pressed => t.hover,
                _ => Color { a: 0.05, ..t.ink },
            }
            .into(),
        ),
        text_color: t.accent_text,
        border: rounded(RADIUS),
        ..Default::default()
    }
}

/// A text field drawn inside its own box (the find pill, the switcher).
pub fn style_input_bare(theme: &Theme, _status: text_input::Status) -> text_input::Style {
    let t = Tokens::of(theme);
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border::default(),
        icon: t.ink_secondary,
        placeholder: t.ink_tertiary,
        value: t.ink,
        selection: Color {
            a: 0.38,
            ..t.accent
        },
    }
}

/// The box around the switcher's filter field.
pub fn style_input_box(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    container::Style {
        background: Some(t.page.into()),
        border: border(t.accent),
        ..Default::default()
    }
}

fn find_pill(t: &Tokens, edge: Color) -> container::Style {
    container::Style {
        background: Some(t.raised.into()),
        text_color: Some(t.ink),
        border: Border {
            radius: RADIUS_LARGE.into(),
            color: edge,
            width: 1.0,
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if t.is_dark { 0.28 } else { 0.14 }),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        ..Default::default()
    }
}

pub fn style_find_pill(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    find_pill(&t, t.border)
}

/// The find pill when nothing matches.
pub fn style_find_pill_miss(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    find_pill(&t, t.danger_text)
}

/// Dims the page behind the drawer.
pub fn style_scrim(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.4).into()),
        ..Default::default()
    }
}

/// The sidebar as a drawer over the page.
pub fn style_drawer(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    container::Style {
        background: Some(t.chrome.into()),
        text_color: Some(t.ink),
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if t.is_dark { 0.35 } else { 0.16 }),
            offset: Vector::new(8.0, 0.0),
            blur_radius: 24.0,
        },
        ..Default::default()
    }
}

/// The line in the sidebar's resize handle, accented while dragged.
pub fn style_handle(theme: &Theme) -> container::Style {
    style_divider(theme)
}

pub fn style_handle_active(theme: &Theme) -> container::Style {
    let t = Tokens::of(theme);
    container::Style {
        background: Some(t.accent.into()),
        ..Default::default()
    }
}
