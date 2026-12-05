//! Where each line of the source view sits once it has wrapped, so line
//! numbers can stand beside the right visual row and a source position can
//! be scrolled to exactly.
//!
//! The editor cannot report its wrapped layout, so each line is laid out
//! here with the same text engine, font, size and width. Lines that are
//! clearly short enough skip that and count as one row.

use crate::fonts;
use iced::advanced::graphics::text::Paragraph;
use iced::advanced::text::{self, Paragraph as _};
use iced::{Pixels, Size, alignment};
use unicode_width::UnicodeWidthChar;

/// The source view's line height, relative to its text size.
pub const LINE_HEIGHT: f32 = 1.5;

/// JetBrains Mono's advance width, as a share of the text size.
const ADVANCE: f32 = 0.6;

#[derive(Debug, Clone, PartialEq)]
pub struct SourceLayout {
    /// Identifies the text, width and size this layout was made for.
    pub key: (usize, u64, u32, u32),
    /// Visual rows before each line; one more entry than there are lines,
    /// the last being the total.
    starts: Vec<u32>,
    pub line_height: f32,
    /// The line numbers, one per visual row, blank on wrapped rows.
    pub gutter: String,
}

impl SourceLayout {
    pub fn new(key: (usize, u64, u32, u32), text: &str, width: f32, size: f32) -> Self {
        let line_height = size * LINE_HEIGHT;
        let mut starts = Vec::with_capacity(text.len() / 40 + 2);
        let mut gutter = String::with_capacity(text.len() / 8);
        let mut total = 0u32;
        for (index, line) in text.split('\n').enumerate() {
            starts.push(total);
            let rows = rows_for(line.strip_suffix('\r').unwrap_or(line), width, size);
            if index > 0 {
                gutter.push('\n');
            }
            gutter.push_str(&(index + 1).to_string());
            for _ in 1..rows {
                gutter.push('\n');
            }
            total += rows;
        }
        starts.push(total);
        Self {
            key,
            starts,
            line_height,
            gutter,
        }
    }

    pub fn line_count(&self) -> usize {
        self.starts.len() - 1
    }

    /// Distance from the top of the text to the top of `line`.
    pub fn line_top(&self, line: usize) -> f32 {
        let line = line.min(self.line_count());
        self.starts[line] as f32 * self.line_height
    }

    /// The line at `y` from the top of the text.
    pub fn line_at(&self, y: f32) -> usize {
        let row = (y.max(0.0) / self.line_height) as u32;
        self.starts
            .partition_point(|&start| start <= row)
            .saturating_sub(1)
            .min(self.line_count().saturating_sub(1))
    }
}

/// How many visual rows `line` takes at `width`.
fn rows_for(line: &str, width: f32, size: f32) -> u32 {
    // Plain monospace text that fits with room to spare needs no shaping.
    let simple = line.chars().all(|c| c.is_ascii() && c != '\t');
    let columns: usize = line
        .chars()
        .map(|c| UnicodeWidthChar::width(c).unwrap_or(1))
        .sum();
    if simple && (columns as f32) * size * ADVANCE <= width - size {
        return 1;
    }
    if line.is_empty() {
        return 1;
    }

    let line_height = text::LineHeight::Relative(LINE_HEIGHT);
    let paragraph = Paragraph::with_text(text::Text {
        content: line,
        bounds: Size::new(width, f32::INFINITY),
        size: Pixels(size),
        line_height,
        font: fonts::CODE,
        align_x: text::Alignment::Default,
        align_y: alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::Word,
    });
    let height = paragraph.min_bounds().height;
    let absolute = line_height.to_absolute(Pixels(size)).0;
    ((height / absolute).round() as u32).max(1)
}

#[cfg(test)]
mod tests {
    use super::SourceLayout;

    #[test]
    fn short_lines_take_one_row_each() {
        let layout = SourceLayout::new((0, 0, 0, 0), "# Title\n\nSome text\n", 600.0, 14.0);
        assert_eq!(layout.line_count(), 4);
        assert_eq!(layout.gutter, "1\n2\n3\n4");
        assert_eq!(layout.line_top(2), 2.0 * 21.0);
        assert_eq!(layout.line_at(0.0), 0);
        assert_eq!(layout.line_at(2.5 * 21.0), 2);
        assert_eq!(layout.line_at(1_000.0), 3);
    }
}
