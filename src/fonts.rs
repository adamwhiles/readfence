//! Typefaces bundled into the binary, so text looks the same on every
//! platform instead of depending on which system fonts are installed.
//! Both families are under the SIL Open Font License; see `assets/fonts`.

use iced::Font;
use std::borrow::Cow;

/// Body and interface text.
pub const BODY: Font = Font::with_name("Inter");

/// Code blocks, inline code, the source view, and keyboard hints.
pub const CODE: Font = Font::with_name("JetBrains Mono");

/// The font files to register at start-up.
pub fn bundled() -> Vec<Cow<'static, [u8]>> {
    [
        include_bytes!("../assets/fonts/Inter-Regular.ttf").as_slice(),
        include_bytes!("../assets/fonts/Inter-Italic.ttf").as_slice(),
        include_bytes!("../assets/fonts/Inter-Bold.ttf").as_slice(),
        include_bytes!("../assets/fonts/Inter-BoldItalic.ttf").as_slice(),
        include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf").as_slice(),
        include_bytes!("../assets/fonts/JetBrainsMono-Italic.ttf").as_slice(),
        include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf").as_slice(),
        include_bytes!("../assets/fonts/JetBrainsMono-BoldItalic.ttf").as_slice(),
    ]
    .into_iter()
    .map(Cow::Borrowed)
    .collect()
}
