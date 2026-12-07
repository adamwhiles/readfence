use crate::app::{
    App, DEFAULT_FONT_SIZE, LocalImage, NoticeTone, OpenFile, RemoteImage, SettingsSection,
    ViewMode, shortcut_label,
};
use crate::find::FindMatch;
use crate::fonts;
use crate::markdown_text::{
    CellAlign, ImageSource, RenderedBlock, RenderedBlockKind, RenderedSpan, SpanHighlighter,
    SpanKind, SpanStyle, TableCell, TableData, highlight_settings, styled_segments,
};
use crate::messages::Message;
use crate::selection_group::{DOCUMENT_SCROLL_ID, SelectionRegion, selection_group};
use crate::source_layout::LINE_HEIGHT as SOURCE_LINE_HEIGHT;
use crate::styles::{
    style_app_background, style_badge, style_btn_copy, style_btn_ghost_dim, style_btn_primary,
    style_btn_seg, style_btn_seg_active, style_code_block, style_divider, style_drop_overlay,
    style_prose_secondary, style_quote_bar, style_quote_inner, style_rule, style_scrollable,
    style_selectable_code, style_selectable_prose, style_source_editor, style_table,
    style_update_banner, text_accent, text_danger, text_secondary, text_tertiary,
};
use crate::tokens::Tokens;
use crate::updates::InstallState;
use crate::zoom_area::zoom_area;
use iced::{
    Border, Center, Color, Element, Fill, Font, Padding, Theme,
    advanced::text::{Span, highlighter},
    advanced::widget::Id,
    alignment::Horizontal,
    keyboard::Key,
    widget::{
        Space, Stack, button, column, container, image, rich_text, row, scrollable, span, svg,
        table::{column as table_column, table},
        text, text_editor,
    },
};
use std::path::Path;
use unicode_width::UnicodeWidthChar;

/// The find bar's text field, focused when the bar opens.
pub const FIND_INPUT_ID: Id = Id::new("readfence-find");
/// The source view's editor, focused for select-all so the selection shows.
pub const SOURCE_EDITOR_ID: Id = Id::new("readfence-source");
/// The source view's scrollable, for keeping a position and jumping to hits.
pub const SOURCE_SCROLL_ID: Id = Id::new("readfence-source-scroll");
/// The document switcher's filter field, focused when it opens.
pub const SWITCHER_INPUT_ID: Id = Id::new("readfence-switcher");

type ButtonStyle = fn(&Theme, button::Status) -> button::Style;
type EditorStyle = fn(&Theme, text_editor::Status) -> text_editor::Style;

/// One option of a segmented control.
pub(crate) fn segment_style(selected: bool) -> ButtonStyle {
    if selected {
        style_btn_seg_active
    } else {
        style_btn_seg
    }
}

pub(crate) const BOLD: Font = Font {
    weight: iced::font::Weight::Bold,
    ..fonts::BODY
};

impl App {
    pub fn view(&self) -> Element<'_, Message> {
        let banner = self.visible_update_notice();
        let find_pill = self.find.open && !self.files.is_empty() && !self.settings_open;
        // The banner keeps its slot when hidden, so the content below stays
        // in the same place in the tree and keeps its scroll position.
        let banner: Element<'_, Message> = match banner {
            Some(notice) => self.view_update_banner(notice),
            None => Space::new().into(),
        };
        let layout = column![self.view_toolbar(), banner];

        let content = if self.settings_open {
            self.view_settings()
        } else if self.files.is_empty() {
            self.view_welcome()
        } else {
            self.view_body()
        };

        // Things that float over the content area. Anchored here, under the
        // toolbar, they stay in place however tall the bars above get.
        let mut layers = vec![content];
        if find_pill {
            layers.push(self.view_find_pill());
        }
        if self.default_prompt_visible && !self.files.is_empty() && !self.settings_open {
            layers.push(
                container(self.view_default_prompt(false))
                    .align_right(Fill)
                    .align_bottom(Fill)
                    .padding(Padding {
                        right: 16.0,
                        bottom: 40.0,
                        ..Padding::ZERO
                    })
                    .into(),
            );
        }
        if self.drop_hover {
            layers.push(
                container(
                    container(text("Drop to open").size(17))
                        .center(Fill)
                        .style(style_drop_overlay),
                )
                .padding(14)
                .into(),
            );
        }

        let window = container(
            layout
                .push(Stack::with_children(layers).width(Fill).height(Fill))
                .height(Fill),
        )
        .width(Fill)
        .height(Fill)
        .style(style_app_background);

        // Toolbar panels open over everything. The window stays the first
        // layer either way, so opening a panel keeps every scroll position.
        let mut layers = vec![window.into()];
        if let Some(popover) = self.popover {
            layers.extend(self.view_popover_layers(popover));
        }
        Stack::with_children(layers).width(Fill).height(Fill).into()
    }

    fn view_update_banner<'a>(
        &self,
        notice: &'a crate::updates::UpdateInfo,
    ) -> Element<'a, Message> {
        // The banner walks the update through its lifecycle: offer the
        // install, report the download, then ask for the restart.
        let (label, action) = match &self.install_state {
            InstallState::Idle => (
                format!("Readfence {} is available", notice.version),
                Some(("Install", Message::InstallUpdate)),
            ),
            InstallState::Running => (format!("Downloading Readfence {}…", notice.version), None),
            InstallState::Done(_) => (
                format!(
                    "Readfence {} is installed — restart to finish",
                    notice.version
                ),
                Some(("Restart now", Message::RestartApp)),
            ),
            InstallState::Failed(_) => (
                "The update couldn't be installed".to_string(),
                Some(("Download page", Message::OpenUpdatePage)),
            ),
        };

        let mut items = row![text(label).size(13), Space::new().width(Fill)]
            .spacing(10)
            .align_y(Center);
        if let Some((label, message)) = action {
            items = items.push(
                button(text(label).size(12).wrapping(text::Wrapping::None))
                    .on_press(message)
                    .style(style_btn_primary)
                    .padding([5, 14]),
            );
        }
        if self.install_state != InstallState::Running {
            items = items.push(
                button(text("✕").size(11))
                    .on_press(Message::DismissUpdate)
                    .style(style_btn_ghost_dim)
                    .padding([5, 9]),
            );
        }

        column![
            container(items)
                .width(Fill)
                .padding([7, 18])
                .style(style_update_banner),
            divider_h(),
        ]
        .into()
    }

    /// Search hits inside a rendered text block, as highlight spans.
    fn block_marks(&self, block: usize) -> Vec<RenderedSpan> {
        if self.view_mode != ViewMode::Rendered {
            return Vec::new();
        }
        self.find_marks(|hit| hit.block == block && hit.cell.is_none())
    }

    /// Search hits inside one table cell, as highlight spans.
    fn cell_marks(&self, block: usize, row: usize, column: usize) -> Vec<RenderedSpan> {
        if self.view_mode != ViewMode::Rendered {
            return Vec::new();
        }
        self.find_marks(|hit| hit.block == block && hit.cell == Some((row, column)))
    }

    /// Search hits in the raw source, as highlight spans.
    fn source_marks(&self) -> Vec<RenderedSpan> {
        if self.view_mode != ViewMode::Source {
            return Vec::new();
        }
        self.find_marks(|_| true)
    }

    fn find_marks(&self, keep: impl Fn(&FindMatch) -> bool) -> Vec<RenderedSpan> {
        if !self.find.open {
            return Vec::new();
        }
        self.find
            .matches
            .iter()
            .enumerate()
            .filter(|(_, hit)| keep(hit))
            .map(|(index, hit)| RenderedSpan {
                range: hit.range.clone(),
                kind: if index == self.find.current {
                    SpanKind::CurrentMatch
                } else {
                    SpanKind::Match
                },
            })
            .collect()
    }

    fn view_body(&self) -> Element<'_, Message> {
        let main = match self.files.get(self.active) {
            Some(file) => match self.view_mode {
                ViewMode::Rendered => self.view_rendered(file),
                ViewMode::Source => self.view_source(file),
            },
            None => container(text("No file selected"))
                .center(Fill)
                .width(Fill)
                .height(Fill)
                .into(),
        };

        // One structure whether the sidebar is docked, a drawer or hidden,
        // so switching between them keeps the page's scroll position.
        column![self.with_sidebar(main), divider_h(), self.view_status_bar()]
            .height(Fill)
            .into()
    }

    fn view_rendered<'a>(&'a self, file: &'a OpenFile) -> Element<'a, Message> {
        let mut elements = Vec::with_capacity(file.rendered_blocks.len());
        let mut selection_regions = Vec::with_capacity(file.rendered_blocks.len());
        for (index, block) in file.rendered_blocks.iter().enumerate() {
            selection_regions.push(match block.kind {
                RenderedBlockKind::Code { .. } => SelectionRegion::code(index),
                // Tables are a cell grid rather than an editor; they still
                // take part in range copies through the block's text.
                RenderedBlockKind::Table(_)
                | RenderedBlockKind::Rule
                | RenderedBlockKind::Image { .. } => SelectionRegion::rule(),
                RenderedBlockKind::Quote => SelectionRegion::quote(index),
                _ => SelectionRegion::block(index),
            });
            elements.push(self.view_rendered_block(index, block));
        }
        let scale = self.font_size / DEFAULT_FONT_SIZE;
        let gaps = file
            .rendered_blocks
            .windows(2)
            .map(|pair| block_gap(&pair[0].kind, &pair[1].kind) * scale)
            .collect();
        let rendered_blocks = selection_group(elements, selection_regions, gaps);

        // The text column is centred at the reading width; the page around
        // it is the theme's own background.
        let padding = self.page_padding();
        let document = container(
            container(rendered_blocks)
                .width(Fill)
                .max_width(self.measure()),
        )
        .center_x(Fill)
        .padding(Padding {
            top: 32.0,
            right: padding,
            bottom: 64.0,
            left: padding,
        });

        let reading_view = scrollable(document)
            .id(DOCUMENT_SCROLL_ID)
            .on_scroll(Message::DocumentScrolled)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(8)
                    .margin(2)
                    .scroller_width(6),
            ))
            .style(style_scrollable)
            .width(Fill)
            .height(Fill);

        zoom_area(reading_view, Message::Zoom).into()
    }

    fn view_rendered_block<'a>(
        &'a self,
        index: usize,
        block: &'a RenderedBlock,
    ) -> Element<'a, Message> {
        match &block.kind {
            RenderedBlockKind::Code { language } => {
                self.view_selectable_code_block(index, language.as_deref(), block)
            }
            RenderedBlockKind::Table(data) => self.view_table_block(index, data),
            RenderedBlockKind::Image { source, alt } => self.view_image_block(source, alt),
            RenderedBlockKind::Rule => container(divider_h()).width(Fill).padding([8, 0]).into(),
            kind => {
                let base = self.font_size;
                let size = match kind {
                    RenderedBlockKind::Heading(1) => base * 1.75,
                    RenderedBlockKind::Heading(2) => base * 1.375,
                    RenderedBlockKind::Heading(3) => base * 1.125,
                    RenderedBlockKind::Heading(5 | 6) => base * 0.875,
                    _ => base,
                };
                let font = match kind {
                    RenderedBlockKind::Heading(_) => BOLD,
                    _ => fonts::BODY,
                };
                let line_height = match kind {
                    RenderedBlockKind::Heading(_) => 1.25,
                    RenderedBlockKind::ListItem => 1.5,
                    _ => 1.6,
                };
                let style: EditorStyle = match kind {
                    RenderedBlockKind::Heading(6) | RenderedBlockKind::Quote => {
                        style_prose_secondary
                    }
                    _ => style_selectable_prose,
                };

                let editor = text_editor(&block.content)
                    .on_action(move |action| Message::RenderedBlockAction(index, action))
                    .key_binding(rendered_key_binding)
                    .font(font)
                    .size(size)
                    .line_height(text::LineHeight::Relative(line_height))
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .padding([2, 0])
                    .style(style)
                    .highlight_with::<SpanHighlighter>(
                        block.span_highlights(&self.block_marks(index)),
                        span_highlight_format,
                    );

                match kind {
                    // Section headings get a hairline underline, like a
                    // well-set document's running heads.
                    RenderedBlockKind::Heading(1) | RenderedBlockKind::Heading(2) => column![
                        editor,
                        container(Space::new().width(Fill).height(1)).style(style_rule)
                    ]
                    .spacing(8)
                    .into(),
                    RenderedBlockKind::ListItem => self.view_list_item(block, editor.into()),
                    // A quiet bar beside the quote, one per nesting level.
                    // An opaque inner panel over a coloured outer one
                    // exposes a 3px strip as the bar; a Fill-height bar
                    // widget would blow up inside the scrollable's unbounded
                    // layout.
                    RenderedBlockKind::Quote => {
                        let mut quoted: Element<'_, Message> = container(editor)
                            .width(Fill)
                            .padding([2, 14])
                            .style(style_quote_inner)
                            .into();
                        for level in 0..block.quote_depth.max(1) {
                            if level > 0 {
                                quoted = container(quoted)
                                    .width(Fill)
                                    .padding(Padding {
                                        left: 11.0,
                                        ..Padding::ZERO
                                    })
                                    .style(style_quote_inner)
                                    .into();
                            }
                            quoted = container(quoted)
                                .width(Fill)
                                .padding(Padding {
                                    left: 3.0,
                                    ..Padding::ZERO
                                })
                                .style(style_quote_bar)
                                .into();
                        }
                        quoted
                    }
                    _ => editor.into(),
                }
            }
        }
    }

    /// A list item: the marker in its own column so wrapped lines hang
    /// under the text, indented 1.5em per nesting level.
    fn view_list_item<'a>(
        &'a self,
        block: &'a RenderedBlock,
        editor: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let Some(list) = &block.list else {
            return editor;
        };
        let base = self.font_size;
        let indent = Padding {
            left: list.depth as f32 * base * 1.5,
            ..Padding::ZERO
        };
        if list.marker.is_empty() {
            return container(editor).padding(indent).into();
        }

        let chars = list.marker.chars().count() as f32;
        let marker_width = if chars <= 1.0 {
            base * 1.3
        } else {
            base * (0.62 * chars + 0.6)
        };
        let checked = list.marker == "☑";
        let marker = text(list.marker.as_str())
            .size(base)
            .font(fonts::BODY)
            .line_height(text::LineHeight::Relative(1.5))
            .style(move |theme: &Theme| {
                if checked {
                    text_accent(theme)
                } else {
                    text_secondary(theme)
                }
            });

        row![
            container(marker).width(marker_width).padding([2, 0]),
            editor
        ]
        .padding(indent)
        .into()
    }

    fn view_selectable_code_block<'a>(
        &self,
        index: usize,
        language: Option<&'a str>,
        block: &'a RenderedBlock,
    ) -> Element<'a, Message> {
        let code_size = self.font_size * 0.85;
        // The language and Copy button float over the top-right corner. When
        // the first line would run underneath them, start the code below
        // them instead, so they never cover it (wide lines scroll sideways
        // under that corner).
        let tools_width = language.map_or(0.0, |language| {
            language.chars().count() as f32 * 11.0 * 0.62 + 8.0
        }) + 90.0;
        let first_line = block.text.lines().next().unwrap_or_default();
        let top =
            if monospace_block_width(first_line, code_size, 32.0) > self.measure() - tools_width {
                38.0
            } else {
                12.0
            };
        let code_view = text_editor(&block.content)
            .on_action(move |action| Message::RenderedBlockAction(index, action))
            .key_binding(rendered_key_binding)
            .font(fonts::CODE)
            .size(code_size)
            .line_height(text::LineHeight::Relative(1.5))
            .wrapping(text::Wrapping::None)
            .width(monospace_block_width(&block.text, code_size, 32.0))
            .padding(Padding {
                top,
                right: 16.0,
                bottom: 12.0,
                left: 16.0,
            })
            .style(style_selectable_code)
            .highlight_with::<SpanHighlighter>(
                block.span_highlights(&self.block_marks(index)),
                span_highlight_format,
            );

        // No header strip: the language and the Copy button sit over the
        // block's top-right corner, and the button itself confirms a copy.
        let copied = self.copied_block == Some(index);
        let mut tools = row![].spacing(8).align_y(Center);
        if let Some(language) = language {
            tools = tools.push(
                text(language)
                    .size(11)
                    .font(fonts::CODE)
                    .style(text_secondary),
            );
        }
        tools = tools.push(
            button(text(if copied { "Copied ✓" } else { "Copy" }).size(11))
                .on_press(Message::CopyCode(index))
                .style(style_btn_copy)
                .padding([2, 8]),
        );

        Stack::with_children([
            container(hscroll(code_view.into()))
                .width(Fill)
                .style(style_code_block)
                .into(),
            container(tools).align_right(Fill).padding([6, 8]).into(),
        ])
        .width(Fill)
        .into()
    }

    fn view_image_block<'a>(
        &'a self,
        source: &'a ImageSource,
        alt: &'a str,
    ) -> Element<'a, Message> {
        let max_width = self.measure();

        match source {
            ImageSource::Local(path) => match self.local_images.get(path) {
                Some(LocalImage::Raster(handle)) => {
                    container(image(handle.clone()).content_fit(iced::ContentFit::ScaleDown))
                        .width(Fill)
                        .into()
                }
                Some(LocalImage::Vector { handle, size }) => {
                    sized_svg(handle.clone(), *size, max_width)
                }
                Some(LocalImage::Missing) | None => image_placeholder(alt, false),
            },
            ImageSource::Remote(url) => match self.remote_images.get(url) {
                Some(RemoteImage::Raster(handle)) => {
                    container(image(handle.clone()).content_fit(iced::ContentFit::ScaleDown))
                        .width(Fill)
                        .into()
                }
                Some(RemoteImage::Vector {
                    handle,
                    width,
                    height,
                }) => sized_svg(handle.clone(), Some((*width, *height)), max_width),
                Some(RemoteImage::Loading) => image_placeholder(alt, true),
                Some(RemoteImage::Failed) | None => image_placeholder(alt, false),
            },
        }
    }

    /// Tables render as a grid of cells so columns line up regardless of
    /// which glyphs (emoji, symbols, fallback fonts) the cells contain. The
    /// first row is the header. Columns take the width of their content, and
    /// a table wider than the text column scrolls sideways.
    fn view_table_block<'a>(&'a self, index: usize, data: &'a TableData) -> Element<'a, Message> {
        let columns = data.alignments.len();
        if columns == 0 || data.rows.is_empty() {
            return Space::new().into();
        }

        let text_size = self.font_size * 0.94;
        // One cell may take at most a healthy share of the column, so a long
        // cell cannot starve the others.
        let cell_max_width = (self.measure() * 0.6).max(160.0);

        let cell = move |row: usize, column: usize| -> Element<'a, Message> {
            let marks = self.cell_marks(index, row, column);
            let spans = data
                .rows
                .get(row)
                .and_then(|cells| cells.get(column))
                .map(|cell| self.cell_spans(cell, &marks, row == 0, text_size))
                .unwrap_or_default();
            container(
                rich_text(spans)
                    .size(text_size)
                    .line_height(text::LineHeight::Relative(1.45))
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .on_link_click(Message::OpenLink),
            )
            .max_width(cell_max_width)
            .into()
        };

        let table_columns = (0..columns).map(|column| {
            let align = match data.alignments[column] {
                CellAlign::Left => Horizontal::Left,
                CellAlign::Center => Horizontal::Center,
                CellAlign::Right => Horizontal::Right,
            };
            table_column(cell(0, column), move |row: usize| cell(row, column)).align_x(align)
        });

        hscroll(
            container(
                table(table_columns, 1..data.rows.len())
                    .padding_x(12.0)
                    .padding_y(8.0)
                    .separator(1.0),
            )
            .style(style_table)
            .into(),
        )
    }

    /// The styled runs of one table cell: inline bold, italic, code chips,
    /// links, struck text, and any search hits laid over them.
    fn cell_spans(
        &self,
        cell: &TableCell,
        marks: &[RenderedSpan],
        header: bool,
        size: f32,
    ) -> Vec<Span<'static, String, Font>> {
        let palette = self.theme.extended_palette();
        let t = Tokens::of(&self.theme);
        let chip = Border {
            radius: 4.0.into(),
            ..Default::default()
        };

        styled_segments(&cell.text, &cell.spans, marks)
            .into_iter()
            .map(|segment| {
                let style = segment.style;
                let mut run = span(cell.text[segment.range.clone()].to_string()).font(Font {
                    family: if style.code {
                        fonts::CODE.family
                    } else {
                        fonts::BODY.family
                    },
                    weight: if style.strong || header {
                        iced::font::Weight::Bold
                    } else {
                        iced::font::Weight::Normal
                    },
                    style: if style.emphasis {
                        iced::font::Style::Italic
                    } else {
                        iced::font::Style::Normal
                    },
                    ..fonts::BODY
                });

                if style.code {
                    run = run
                        .size(size * 0.9)
                        .background(t.code)
                        .border(chip)
                        .padding(Padding::from([1.0, 4.0]));
                }
                if let Some(url) = segment.link {
                    run = run
                        .link(url.to_string())
                        .color(t.accent_text)
                        .underline(true);
                } else if style.marker || style.strike || style.dim {
                    run = run.color(t.ink_secondary);
                }
                if style.strike {
                    run = run.strikethrough(true);
                }
                if style.current {
                    run = run
                        .background(Color {
                            a: 0.45,
                            ..palette.primary.base.color
                        })
                        .border(chip);
                } else if style.search {
                    run = run
                        .background(Color {
                            a: 0.35,
                            ..palette.warning.base.color
                        })
                        .border(chip);
                }
                run
            })
            .collect()
    }

    /// The Markdown source with line numbers. The editor is as tall as its
    /// text and scrolls with the numbers beside it; the numbers stand on
    /// the rows measured by [`App::source_layout_for`].
    fn view_source<'a>(&'a self, file: &'a OpenFile) -> Element<'a, Message> {
        let size = self.source_size();
        let (gutter_width, text_width) = self.source_widths(file);
        let layout = self.source_layout_for(file);

        let marks = self.source_marks();
        let spans: Vec<&RenderedSpan> = file.source_spans.iter().chain(&marks).collect();
        let editor = text_editor(&file.editor_content)
            .id(SOURCE_EDITOR_ID)
            .on_action(Message::EditorAction)
            .font(fonts::CODE)
            .size(size)
            .line_height(text::LineHeight::Relative(SOURCE_LINE_HEIGHT))
            .width(text_width)
            .padding(0)
            .style(style_source_editor)
            .highlight_with::<SpanHighlighter>(
                highlight_settings(&file.content, &spans),
                span_highlight_format,
            );

        let gutter = container(
            text(layout.gutter.clone())
                .font(fonts::CODE)
                .size(size)
                .line_height(text::LineHeight::Relative(SOURCE_LINE_HEIGHT))
                .wrapping(text::Wrapping::None)
                .align_x(Horizontal::Right)
                .width(Fill)
                .style(text_tertiary),
        )
        .width(gutter_width)
        .padding(Padding {
            right: 16.0,
            ..Padding::ZERO
        });

        // The same centred column as the rendered view, on the bare page.
        let page = container(row![gutter, editor])
            .center_x(Fill)
            .padding(Padding {
                top: 28.0,
                right: self.page_padding(),
                bottom: 64.0,
                left: self.page_padding(),
            });

        zoom_area(
            scrollable(page)
                .id(SOURCE_SCROLL_ID)
                .on_scroll(Message::SourceScrolled)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(8)
                        .margin(2)
                        .scroller_width(6),
                ))
                .style(style_scrollable)
                .width(Fill)
                .height(Fill),
            Message::Zoom,
        )
        .into()
    }

    fn view_welcome(&self) -> Element<'_, Message> {
        // The bracketed mark from the website.
        let accent = Tokens::of(&self.theme).accent_text;
        let mark = rich_text(vec![
            span("[".to_string()).color(accent),
            span("readfence".to_string()),
            span("]".to_string()).color(accent),
        ] as Vec<Span<'static, String, Font>>)
        .size(26)
        .font(fonts::CODE);

        let open = row![
            button(text("Open a Markdown file").size(14))
                .on_press(Message::OpenDialog)
                .style(style_btn_primary)
                .padding([9, 18]),
            text(shortcut_label("Mod+O")).size(13).style(text_secondary),
        ]
        .spacing(14)
        .align_y(Center);

        let mut welcome = column![
            mark,
            open,
            text("or drop files anywhere in this window")
                .size(13)
                .style(text_secondary),
        ]
        .spacing(18)
        .max_width(440);

        // With no status bar on this screen, messages (a file that couldn't
        // be opened) show here.
        if let Some(notice) = &self.notice {
            let error = notice.tone == NoticeTone::Error;
            welcome = welcome.push(text(notice.text.as_str()).size(13).style(
                move |theme: &Theme| {
                    if error {
                        text_danger(theme)
                    } else {
                        text_secondary(theme)
                    }
                },
            ));
        }
        if self.default_prompt_visible {
            welcome = welcome.push(self.view_default_prompt(true));
        }
        welcome = welcome.push(
            button(text("Keyboard shortcuts").size(13))
                .on_press(Message::OpenSettingsAt(SettingsSection::Shortcuts))
                .style(style_btn_ghost_dim)
                .padding([4, 0]),
        );

        container(welcome).center(Fill).padding(24).into()
    }
}

/// A small uppercase section label.
pub(crate) fn caption(label: &str) -> Element<'_, Message> {
    text(label).size(11).font(BOLD).style(text_secondary).into()
}

/// A one-pixel line across the width, in the border colour.
pub(crate) fn divider_h<'a>() -> Element<'a, Message> {
    container(Space::new().width(Fill).height(1))
        .style(style_divider)
        .into()
}

pub fn shortcut_key<'a>(key: String) -> Element<'a, Message> {
    container(text(key).size(11).font(fonts::CODE))
        .padding([4, 9])
        .style(style_badge)
        .into()
}

/// Renders an SVG at its natural size, scaled down when it exceeds the
/// available measure. Without an intrinsic size the alt placeholder shows
/// instead, since an unsized SVG would stretch to fill the column.
// text_editor lays itself out at the maximum width of its limits, which is
// unbounded inside a horizontal scrollable — so monospace blocks get an
// explicit width measured from their longest line. The advance factor errs
// wide: overshoot only pads the scroll range, undershoot clips.
fn monospace_block_width(text: &str, font_size: f32, h_padding: f32) -> f32 {
    let columns = text
        .lines()
        .map(|line| {
            line.chars()
                .map(|c| match c {
                    '\t' => 4,
                    c => UnicodeWidthChar::width(c).unwrap_or(1),
                })
                .sum::<usize>()
        })
        .max()
        .unwrap_or(0);
    columns as f32 * font_size * 0.62 + h_padding + 12.0
}

fn hscroll(content: Element<'_, Message>) -> Element<'_, Message> {
    scrollable(content)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new()
                .width(8)
                .margin(2)
                .scroller_width(6),
        ))
        .style(style_scrollable)
        .width(Fill)
        .into()
}

fn sized_svg<'a>(
    handle: svg::Handle,
    size: Option<(f32, f32)>,
    max_width: f32,
) -> Element<'a, Message> {
    match size {
        Some((width, height)) if width > 0.0 && height > 0.0 => {
            let scale = (max_width / width).min(1.0);
            container(svg(handle).width(width * scale).height(height * scale))
                .width(Fill)
                .into()
        }
        _ => image_placeholder("SVG image", false),
    }
}

fn image_placeholder<'a>(alt: &str, loading: bool) -> Element<'a, Message> {
    let label = if loading {
        "Loading image…".to_string()
    } else if alt.is_empty() {
        "[image]".to_string()
    } else {
        format!("[{alt}]")
    };
    text(label)
        .size(14)
        .font(Font {
            style: iced::font::Style::Italic,
            ..fonts::BODY
        })
        .style(text_secondary)
        .into()
}

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Untitled")
        .to_string()
}

/// The name of the folder a file is in.
pub(crate) fn folder_name(path: &Path) -> String {
    path.parent()
        .and_then(|parent| parent.file_name())
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_string()
}

pub(crate) fn word_count(content: &str) -> usize {
    content.split_whitespace().count()
}

pub(crate) fn reading_time_minutes(content: &str) -> usize {
    word_count(content).div_ceil(225).max(1)
}

fn rendered_key_binding(key_press: text_editor::KeyPress) -> Option<text_editor::Binding<Message>> {
    if key_press.modifiers.command() {
        match key_press.key.as_ref() {
            Key::Character("c") => {
                return Some(text_editor::Binding::Custom(Message::CopyRenderedSelection));
            }
            Key::Character("a") => {
                return Some(text_editor::Binding::Custom(Message::SelectAllRendered));
            }
            _ => {}
        }
    }

    text_editor::Binding::from_key_press(key_press)
}

// Vertical rhythm: headings hug the section they introduce, list items and
// quote lines read as one unit, panels and rules get room to breathe.
fn block_gap(previous: &RenderedBlockKind, next: &RenderedBlockKind) -> f32 {
    use RenderedBlockKind::{Code, Heading, Image, ListItem, Quote, Rule, Table};
    match (previous, next) {
        (ListItem, ListItem) => 4.0,
        (Quote, Quote) => 6.0,
        (Image { .. }, Image { .. }) => 8.0,
        (Heading(_), Heading(_)) => 18.0,
        (Heading(_), _) => 14.0,
        (_, Heading(1) | Heading(2)) => 34.0,
        (_, Heading(_)) => 28.0,
        (Code { .. } | Table(_), _) | (_, Code { .. } | Table(_)) => 20.0,
        (Rule, _) | (_, Rule) => 22.0,
        _ => 18.0,
    }
}

fn span_highlight_format(style: &SpanStyle, theme: &Theme) -> highlighter::Format<Font> {
    let t = Tokens::of(theme);

    // The accent is for links; markers and struck text recede into the
    // secondary ink, content stays in ink. Search hits outrank all of it.
    // Editors can only recolour text, so hits are coloured rather than
    // highlighted, and never change weight, which would re-wrap the line.
    let color = if style.current {
        Some(t.danger_text)
    } else if style.search {
        Some(t.warning_text)
    } else if style.link {
        Some(t.accent_text)
    } else if style.marker || style.strike || style.dim {
        Some(t.ink_secondary)
    } else {
        None
    };

    // A `Some` font replaces the editor's base font entirely, so only emit
    // one when the span actually changes family, weight, or slant.
    let font = (style.strong || style.emphasis || style.code).then_some(Font {
        family: if style.code {
            fonts::CODE.family
        } else {
            fonts::BODY.family
        },
        weight: if style.strong {
            iced::font::Weight::Bold
        } else {
            iced::font::Weight::Normal
        },
        style: if style.emphasis {
            iced::font::Style::Italic
        } else {
            iced::font::Style::Normal
        },
        ..fonts::BODY
    });

    highlighter::Format { color, font }
}
