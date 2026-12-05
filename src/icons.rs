//! The interface's icons: small stroke drawings bundled as SVG and tinted
//! with the theme's text colours, so they follow every theme.

use crate::tokens::Tokens;
use iced::widget::{Svg, svg};
use iced::{Color, Theme};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Sidebar,
    ChevronDown,
    ChevronUp,
    Search,
    More,
    Close,
    File,
    Folder,
    Code,
    Check,
    WidthNarrow,
    WidthComfortable,
    WidthWide,
    WidthFull,
}

impl Icon {
    const ALL: [Icon; 14] = [
        Self::Sidebar,
        Self::ChevronDown,
        Self::ChevronUp,
        Self::Search,
        Self::More,
        Self::Close,
        Self::File,
        Self::Folder,
        Self::Code,
        Self::Check,
        Self::WidthNarrow,
        Self::WidthComfortable,
        Self::WidthWide,
        Self::WidthFull,
    ];

    /// The drawing, in a 16×16 box (20×16 for the reading widths).
    fn body(self) -> &'static str {
        match self {
            Self::Sidebar => {
                r#"<rect x="2.5" y="3" width="11" height="10" rx="2"/><path d="M6.5 3v10"/>"#
            }
            Self::ChevronDown => r#"<path d="M4.5 6.5 8 10l3.5-3.5"/>"#,
            Self::ChevronUp => r#"<path d="M4.5 9.5 8 6l3.5 3.5"/>"#,
            Self::Search => r#"<circle cx="7" cy="7" r="4.5"/><path d="m10.5 10.5 3 3"/>"#,
            Self::More => {
                r#"<circle cx="3.5" cy="8" r="1.2" fill="black" stroke="none"/><circle cx="8" cy="8" r="1.2" fill="black" stroke="none"/><circle cx="12.5" cy="8" r="1.2" fill="black" stroke="none"/>"#
            }
            Self::Close => r#"<path d="m4.5 4.5 7 7m0-7-7 7"/>"#,
            Self::File => r#"<path d="M4 2.5h5l3 3v8H4z"/><path d="M9 2.5v3h3"/>"#,
            Self::Folder => {
                r#"<path d="M2.5 4.5a1 1 0 0 1 1-1h3L8 5h4.5a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1z"/>"#
            }
            Self::Code => r#"<path d="M5.5 4.5 2 8l3.5 3.5M10.5 4.5 14 8l-3.5 3.5"/>"#,
            Self::Check => r#"<path d="m3.5 8.5 3 3 6-7"/>"#,
            Self::WidthNarrow => {
                r#"<rect x="1.5" y="2" width="17" height="12" rx="2"/><path d="M8 6h4M8 9h4M8 12h3"/>"#
            }
            Self::WidthComfortable => {
                r#"<rect x="1.5" y="2" width="17" height="12" rx="2"/><path d="M6.5 6h7M6.5 9h7M6.5 12h5"/>"#
            }
            Self::WidthWide => {
                r#"<rect x="1.5" y="2" width="17" height="12" rx="2"/><path d="M5 6h10M5 9h10M5 12h7"/>"#
            }
            Self::WidthFull => {
                r#"<rect x="1.5" y="2" width="17" height="12" rx="2"/><path d="M4 6h12M4 9h12M4 12h9"/>"#
            }
        }
    }

    fn view_width(self) -> u32 {
        match self {
            Self::WidthNarrow | Self::WidthComfortable | Self::WidthWide | Self::WidthFull => 20,
            _ => 16,
        }
    }
}

/// Handles are made once; a handle made per frame would be hashed again
/// every time it is drawn.
static HANDLES: LazyLock<Vec<svg::Handle>> = LazyLock::new(|| {
    Icon::ALL
        .iter()
        .map(|icon| {
            let width = icon.view_width();
            svg::Handle::from_memory(format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} 16" fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
                icon.body()
            ).into_bytes())
        })
        .collect()
});

/// Which text colour an icon takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Ink,
    Secondary,
    Tertiary,
    Accent,
}

impl Tone {
    fn color(self, tokens: &Tokens) -> Color {
        match self {
            Self::Ink => tokens.ink,
            Self::Secondary => tokens.ink_secondary,
            Self::Tertiary => tokens.ink_tertiary,
            Self::Accent => tokens.accent_text,
        }
    }
}

/// `icon` drawn `size` points tall in the given tone.
pub fn icon<'a>(icon: Icon, size: f32, tone: Tone) -> Svg<'a> {
    let index = Icon::ALL
        .iter()
        .position(|candidate| *candidate == icon)
        .unwrap_or(0);
    let width = size * icon.view_width() as f32 / 16.0;
    svg(HANDLES[index].clone())
        .width(width)
        .height(size)
        .style(move |theme: &Theme, _status| svg::Style {
            color: Some(tone.color(&Tokens::of(theme))),
        })
}

/// A theme swatch: the theme's page colour with its accent in the lower
/// right half, as a small circle.
pub fn swatch<'a>(theme: &Theme, size: f32) -> Svg<'a> {
    let tokens = Tokens::of_uncached(theme);
    let hex = |color: Color| {
        let [r, g, b, _] = color.into_rgba8();
        format!("#{r:02x}{g:02x}{b:02x}")
    };
    let source = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18"><defs><clipPath id="c"><circle cx="9" cy="9" r="8.5"/></clipPath></defs><g clip-path="url(#c)"><rect width="18" height="18" fill="{page}"/><path d="M18 0V18H0z" fill="{accent}"/></g><circle cx="9" cy="9" r="8.5" fill="none" stroke="{border}"/></svg>"#,
        page = hex(tokens.page),
        accent = hex(tokens.accent),
        border = hex(tokens.border),
    );
    svg(svg::Handle::from_memory(source.into_bytes()))
        .width(size)
        .height(size)
}
