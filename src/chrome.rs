//! The window's chrome: the toolbar and the panels it opens (document
//! switcher, "Aa", "⋯"), the find pill, the sidebar and the status bar.

use crate::app::{
    App, DEFAULT_FONT_SIZE, DRAWER_WIDTH, NoticeTone, Popover, SIDEBAR_HANDLE, SettingsSection,
    TOOLBAR_HEIGHT, ViewMode, shortcut_label,
};
use crate::icons::{Icon, Tone, icon, swatch};
use crate::markdown_text::RenderedBlockKind;
use crate::messages::Message;
use crate::settings::{ReadingWidth, ThemeMode};
use crate::styles::{
    style_btn_ghost, style_btn_ghost_dim, style_btn_toggled, style_chrome, style_drawer,
    style_file_active, style_file_inactive, style_find_pill, style_find_pill_miss, style_handle,
    style_handle_active, style_input_bare, style_input_box, style_outline_current,
    style_outline_entry, style_panel, style_scrim, style_scrollable, style_status_bar,
    style_subtle_panel, text_danger, text_secondary,
};
use crate::tokens::Tokens;
use crate::updates::{InstallState, UpdateStatus};
use crate::view::{
    BOLD, FIND_INPUT_ID, SWITCHER_INPUT_ID, caption, divider_h, file_name, folder_name,
    reading_time_minutes, segment_style, word_count,
};
use iced::widget::{
    Space, Stack, button, column, container, mouse_area, row, scrollable, text, text_input, tooltip,
};
use iced::{Border, Center, Element, Fill, Padding, Theme, mouse};
use std::collections::HashMap;
use std::time::Duration;

type ButtonStyle = fn(&Theme, button::Status) -> button::Style;

fn toggle(on: bool) -> ButtonStyle {
    if on {
        style_btn_toggled
    } else {
        style_btn_ghost
    }
}

/// `content` with a short label that appears when the pointer rests on it.
fn tip<'a>(content: impl Into<Element<'a, Message>>, label: String) -> Element<'a, Message> {
    tooltip(
        content,
        container(text(label).size(12))
            .padding([4, 8])
            .style(style_panel),
        tooltip::Position::Bottom,
    )
    .delay(Duration::from_millis(600))
    .into()
}

/// A square toolbar button showing an icon, pressed while `on`.
fn icon_button<'a>(
    glyph: Icon,
    label: String,
    message: Option<Message>,
    on: bool,
) -> Element<'a, Message> {
    let tone = if message.is_some() {
        Tone::Ink
    } else {
        Tone::Tertiary
    };
    tip(
        button(container(icon(glyph, 16.0, tone)).center(Fill))
            .width(30)
            .height(30)
            .padding(0)
            .on_press_maybe(message)
            .style(toggle(on)),
        label,
    )
}

/// One line of a menu: a label, and the shortcut that does the same.
fn menu_item<'a>(
    glyph: Option<Icon>,
    label: impl text::IntoFragment<'a>,
    shortcut: Option<String>,
    message: Option<Message>,
) -> Element<'a, Message> {
    let mut content = row![].spacing(8).align_y(Center);
    if let Some(glyph) = glyph {
        content = content.push(icon(glyph, 15.0, Tone::Secondary));
    }
    content = content
        .push(text(label).size(13).wrapping(text::Wrapping::None))
        .push(Space::new().width(Fill));
    if let Some(shortcut) = shortcut {
        content = content.push(text(shortcut).size(12).style(text_secondary));
    }
    button(container(content).center_y(Fill))
        .on_press_maybe(message)
        .width(Fill)
        .height(30)
        .padding([0, 10])
        .style(style_btn_ghost)
        .into()
}

fn menu_separator<'a>() -> Element<'a, Message> {
    container(divider_h()).padding([6, 4]).into()
}

fn menu_caption<'a>(label: &'a str) -> Element<'a, Message> {
    container(caption(label))
        .padding(Padding {
            top: 8.0,
            right: 10.0,
            bottom: 4.0,
            left: 10.0,
        })
        .into()
}

/// A document in the switcher: a tick for the one being read, its name,
/// and its folder.
fn document_row<'a>(
    name: String,
    folder: String,
    active: bool,
    message: Message,
) -> Element<'a, Message> {
    let lead: Element<'a, Message> = if active {
        icon(Icon::Check, 15.0, Tone::Accent).into()
    } else {
        Space::new().width(15).into()
    };
    button(
        container(
            row![
                lead,
                text(name).size(13).wrapping(text::Wrapping::None),
                Space::new().width(Fill),
                text(folder)
                    .size(12)
                    .wrapping(text::Wrapping::None)
                    .style(text_secondary),
            ]
            .spacing(8)
            .align_y(Center),
        )
        .center_y(Fill)
        .clip(true),
    )
    .on_press(message)
    .width(Fill)
    .height(32)
    .padding([0, 10])
    .style(if active {
        style_file_active
    } else {
        style_file_inactive
    })
    .into()
}

/// A panel's contents: clicks on its empty parts stay in it rather than
/// reaching the backdrop, which would close it.
fn panel<'a>(
    content: impl Into<Element<'a, Message>>,
    width: f32,
    padding: f32,
) -> Element<'a, Message> {
    mouse_area(
        container(content)
            .width(width)
            .padding(padding)
            .style(style_panel),
    )
    // Reporting an interaction over the whole panel tells the layers below
    // that the pointer is taken, so a click on its padding does not reach
    // the backdrop and close it.
    .interaction(mouse::Interaction::Idle)
    .on_press(Message::NoOp)
    .into()
}

impl App {
    pub fn view_toolbar(&self) -> Element<'_, Message> {
        let has_document = !self.files.is_empty() && !self.settings_open;
        let narrow = self.is_narrow();

        let mut bar = row![].spacing(4).align_y(Center);
        let inset = self.toolbar_inset();
        if inset > 0.0 {
            bar = bar.push(Space::new().width(inset));
        }
        if has_document {
            bar = bar.push(icon_button(
                Icon::Sidebar,
                format!("Sidebar  {}", shortcut_label("Mod+B")),
                Some(Message::ToggleSidebar),
                self.sidebar_shown(),
            ));
            bar = bar.push(self.view_switcher_button(narrow));
        }
        bar = bar.push(Space::new().width(Fill));

        if has_document {
            if narrow {
                // One button stands in for the segmented control.
                let source = self.view_mode == ViewMode::Source;
                bar = bar.push(icon_button(
                    Icon::Code,
                    format!(
                        "{}  {}",
                        if source {
                            "Show rendered"
                        } else {
                            "Show source"
                        },
                        shortcut_label("Mod+U")
                    ),
                    Some(Message::ToggleViewMode),
                    source,
                ));
            } else {
                let segment = |label: &'static str, mode: ViewMode| {
                    button(container(text(label).size(12)).center_y(Fill))
                        .on_press(Message::SetViewMode(mode))
                        .style(segment_style(self.view_mode == mode))
                        .height(24)
                        .padding([0, 10])
                };
                bar = bar.push(
                    container(
                        row![
                            segment("Rendered", ViewMode::Rendered),
                            segment("Source", ViewMode::Source)
                        ]
                        .spacing(2),
                    )
                    .style(style_subtle_panel)
                    .padding(2),
                );
                bar = bar.push(Space::new().width(4));
            }
            bar = bar.push(icon_button(
                Icon::Search,
                format!("Find  {}", shortcut_label("Mod+F")),
                Some(if self.find.open {
                    Message::CloseFind
                } else {
                    Message::OpenFind
                }),
                self.find.open,
            ));
        }

        // Below the narrow width, "Aa" moves into the ⋯ menu.
        if !narrow {
            bar = bar.push(tip(
                button(container(text("Aa").size(13).font(BOLD)).center(Fill))
                    .width(30)
                    .height(30)
                    .padding(0)
                    .on_press(Message::TogglePopover(Popover::Appearance))
                    .style(toggle(self.popover == Some(Popover::Appearance))),
                "Text and theme".to_string(),
            ));
        }

        // A dot on ⋯ says an update is waiting in its menu.
        let more_icon: Element<'_, Message> = if self.update_notice.is_some() {
            Stack::with_children([
                container(icon(Icon::More, 16.0, Tone::Ink))
                    .center(Fill)
                    .into(),
                container(
                    container(Space::new().width(6).height(6)).style(|theme: &Theme| {
                        container::Style {
                            background: Some(Tokens::of(theme).accent.into()),
                            border: Border {
                                radius: 3.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }
                    }),
                )
                .align_right(Fill)
                .padding([5, 5])
                .into(),
            ])
            .width(Fill)
            .height(Fill)
            .into()
        } else {
            container(icon(Icon::More, 16.0, Tone::Ink))
                .center(Fill)
                .into()
        };
        bar = bar.push(tip(
            button(more_icon)
                .width(30)
                .height(30)
                .padding(0)
                .on_press(Message::TogglePopover(Popover::More))
                .style(toggle(self.popover == Some(Popover::More))),
            "More".to_string(),
        ));

        let bar = container(bar)
            .width(Fill)
            .center_y(TOOLBAR_HEIGHT)
            .padding([0, 10])
            .style(style_chrome);

        // On macOS the toolbar is the title bar: its empty parts move the
        // window, and a double click zooms it.
        let bar: Element<'_, Message> = if cfg!(target_os = "macos") {
            mouse_area(bar)
                .on_press(Message::DragWindow)
                .on_double_click(Message::ToggleMaximize)
                .into()
        } else {
            mouse_area(bar).on_press(Message::ClosePopover).into()
        };

        column![bar, divider_h()].into()
    }

    /// The document switcher's button: the document's name and folder.
    fn view_switcher_button(&self, narrow: bool) -> Element<'_, Message> {
        let Some(file) = self.files.get(self.active) else {
            return Space::new().into();
        };
        let mut label = row![].spacing(6).align_y(Center);
        if !narrow {
            label = label.push(icon(Icon::File, 15.0, Tone::Secondary));
        }
        label = label.push(
            text(file_name(&file.path))
                .size(13)
                .wrapping(text::Wrapping::None),
        );
        if !narrow && self.window_width >= 900.0 {
            label = label.push(
                text(folder_name(&file.path))
                    .size(13)
                    .wrapping(text::Wrapping::None)
                    .style(text_secondary),
            );
        }
        label = label.push(icon(Icon::ChevronDown, 13.0, Tone::Secondary));

        let open = self.popover == Some(Popover::Switcher);
        let button = button(container(label).center_y(Fill))
            .on_press(Message::TogglePopover(Popover::Switcher))
            .height(30)
            .padding([0, 8])
            .style(toggle(open));
        if open {
            button.into()
        } else {
            tip(button, file.path.display().to_string())
        }
    }

    /// The open panel, over everything, with a backdrop that closes it.
    pub fn view_popover_layers(&self, popover: Popover) -> [Element<'_, Message>; 2] {
        let content = match popover {
            Popover::Switcher => self.view_switcher(),
            Popover::Appearance => self.view_appearance(),
            Popover::More => self.view_more_menu(),
        };
        let top = TOOLBAR_HEIGHT + 6.0;
        let placed = match popover {
            // Under the switcher's button.
            Popover::Switcher => container(content).padding(Padding {
                top,
                left: 10.0 + self.toolbar_inset() + 34.0,
                ..Padding::ZERO
            }),
            Popover::Appearance | Popover::More => {
                container(content).align_right(Fill).padding(Padding {
                    top,
                    right: 10.0,
                    ..Padding::ZERO
                })
            }
        };
        // The backdrop leaves the toolbar uncovered, so its buttons switch
        // straight to another panel; its empty parts close the panel.
        [
            column![
                Space::new().height(TOOLBAR_HEIGHT + 1.0),
                mouse_area(Space::new().width(Fill).height(Fill)).on_press(Message::ClosePopover),
            ]
            .into(),
            placed.width(Fill).into(),
        ]
    }

    fn view_switcher(&self) -> Element<'_, Message> {
        let (open, recent) = self.switcher_matches();

        let filter = container(
            row![
                icon(Icon::Search, 15.0, Tone::Secondary),
                text_input("Filter open and recent files", &self.switcher_query)
                    .id(SWITCHER_INPUT_ID)
                    .on_input(Message::SwitcherQueryChanged)
                    .on_submit(Message::SwitcherSubmit)
                    .size(13)
                    .padding([7, 0])
                    .style(style_input_bare),
            ]
            .spacing(8)
            .align_y(Center),
        )
        .padding([0, 10])
        .style(style_input_box);

        let nothing = open.is_empty() && recent.is_empty();
        let mut list = column![].spacing(1);
        if !open.is_empty() {
            list = list.push(menu_caption("OPEN"));
            for index in open {
                let path = &self.files[index].path;
                list = list.push(document_row(
                    file_name(path),
                    folder_name(path),
                    index == self.active,
                    Message::SelectFile(index),
                ));
            }
        }
        if !recent.is_empty() {
            list = list.push(menu_caption("RECENT"));
            for path in recent {
                list = list.push(document_row(
                    file_name(&path),
                    folder_name(&path),
                    false,
                    Message::OpenRecent(path),
                ));
            }
        }
        if nothing {
            list = list.push(
                container(text("No matching files").size(13).style(text_secondary))
                    .padding([10, 10]),
            );
        }

        let actions = column![
            menu_item(
                Some(Icon::File),
                "Open File…",
                Some(shortcut_label("Mod+O")),
                Some(Message::OpenDialog)
            ),
            menu_item(
                Some(Icon::Folder),
                "Open Folder…",
                Some(shortcut_label("Mod+Shift+O")),
                Some(Message::OpenFolderDialog)
            ),
        ];

        panel(
            column![
                filter,
                container(scrollable(list).style(style_scrollable)).max_height(340),
                menu_separator(),
                actions,
            ]
            .spacing(2),
            340.0,
            6.0,
        )
    }

    fn view_appearance(&self) -> Element<'_, Message> {
        let label = |value: &'static str| text(value).size(12).font(BOLD);

        let percent = (self.font_size / DEFAULT_FONT_SIZE * 100.0).round() as u32;
        let step = |glyph: &'static str, message: Message| {
            button(container(text(glyph).size(15)).center(Fill))
                .width(Fill)
                .height(26)
                .padding(0)
                .on_press(message)
                .style(style_btn_ghost)
        };
        let size = container(
            row![
                step("−", Message::DecreaseFontSize),
                tip(
                    button(container(text(format!("{percent}%")).size(13)).center(Fill))
                        .width(Fill)
                        .height(26)
                        .padding(0)
                        .on_press(Message::ResetFontSize)
                        .style(style_btn_ghost),
                    format!("Actual size  {}", shortcut_label("Mod+0")),
                ),
                step("+", Message::IncreaseFontSize),
            ]
            .spacing(2),
        )
        .padding(2)
        .style(style_subtle_panel);

        let current_width = self.settings.reading_width;
        let widths = container(
            row(ReadingWidth::ALL.into_iter().map(|width| {
                let glyph = match width {
                    ReadingWidth::Narrow => Icon::WidthNarrow,
                    ReadingWidth::Comfortable => Icon::WidthComfortable,
                    ReadingWidth::Wide => Icon::WidthWide,
                    ReadingWidth::Full => Icon::WidthFull,
                };
                tip(
                    button(container(icon(glyph, 16.0, Tone::Ink)).center(Fill))
                        .width(Fill)
                        .height(26)
                        .padding(0)
                        .on_press(Message::SetReadingWidth(width))
                        .style(segment_style(width == current_width)),
                    width.label().to_string(),
                )
            }))
            .spacing(2),
        )
        .padding(2)
        .style(style_subtle_panel);

        let modes = container(
            row(ThemeMode::ALL.into_iter().map(|mode| {
                button(container(text(mode.label()).size(12)).center(Fill))
                    .width(Fill)
                    .height(26)
                    .padding(0)
                    .on_press(Message::SetThemeMode(mode))
                    .style(segment_style(mode == self.settings.theme_mode))
                    .into()
            }))
            .spacing(2),
        )
        .padding(2)
        .style(style_subtle_panel);

        let dark = self.dark_mode();
        let themes = column(App::themes_for(dark).into_iter().map(|theme| {
            let current = theme == self.theme;
            let mut item = row![swatch(&theme, 18.0), text(theme.to_string()).size(13)]
                .spacing(10)
                .align_y(Center)
                .push(Space::new().width(Fill));
            if current {
                item = item.push(icon(Icon::Check, 15.0, Tone::Accent));
            }
            button(container(item).center_y(Fill))
                .on_press(Message::ThemeChanged(theme))
                .width(Fill)
                .height(30)
                .padding([0, 8])
                .style(if current {
                    style_file_active
                } else {
                    style_file_inactive
                })
                .into()
        }))
        .spacing(1);

        let gap = || Space::new().height(8);
        panel(
            column![
                label("Text size"),
                size,
                gap(),
                row![
                    label("Reading width"),
                    Space::new().width(Fill),
                    text(current_width.label()).size(12).style(text_secondary),
                ],
                widths,
                gap(),
                label("Mode"),
                modes,
                gap(),
                label(if dark { "Dark theme" } else { "Light theme" }),
                container(scrollable(themes).style(style_scrollable)).max_height(220),
                menu_separator(),
                menu_item(
                    None,
                    "More settings…",
                    Some(shortcut_label("Mod+,")),
                    Some(Message::OpenSettingsAt(SettingsSection::Appearance)),
                ),
            ]
            .spacing(6),
            280.0,
            14.0,
        )
    }

    fn view_more_menu(&self) -> Element<'_, Message> {
        let has_document = !self.files.is_empty();
        let when = |message: Message| has_document.then_some(message);
        let reveal = if cfg!(target_os = "macos") {
            "Reveal in Finder"
        } else if cfg!(windows) {
            "Show in Explorer"
        } else {
            "Show in File Manager"
        };

        let (update_label, update_action) =
            match (&self.install_state, self.update_status, &self.update_notice) {
                (InstallState::Running, _, _) => ("Downloading Update…".to_string(), None),
                (InstallState::Done(_), _, _) => {
                    ("Restart to Update".to_string(), Some(Message::RestartApp))
                }
                (_, _, Some(notice)) => (
                    format!("Install Readfence {}…", notice.version),
                    Some(Message::InstallUpdate),
                ),
                (_, UpdateStatus::Checking, _) => ("Checking for Updates…".to_string(), None),
                _ => (
                    "Check for Updates…".to_string(),
                    Some(Message::CheckForUpdates),
                ),
            };

        let mut items = column![
            menu_item(
                None,
                "Open File…",
                Some(shortcut_label("Mod+O")),
                Some(Message::OpenDialog)
            ),
            menu_item(
                None,
                "Open Folder…",
                Some(shortcut_label("Mod+Shift+O")),
                Some(Message::OpenFolderDialog)
            ),
            menu_separator(),
        ];
        if self.is_narrow() {
            items = items
                .push(menu_item(
                    None,
                    "Text and Theme…",
                    None,
                    Some(Message::TogglePopover(Popover::Appearance)),
                ))
                .push(menu_separator());
        }
        items = items
            .push(menu_item(
                None,
                "Copy as Plain Text",
                None,
                when(Message::CopyPlainText),
            ))
            .push(menu_item(
                None,
                "Copy Markdown Source",
                None,
                when(Message::CopyMarkdownSource),
            ))
            .push(menu_item(
                None,
                "Copy File Path",
                None,
                when(Message::CopyFilePath),
            ))
            .push(menu_separator())
            .push(menu_item(None, reveal, None, when(Message::RevealFile)))
            .push(menu_item(
                None,
                "Open in Editor",
                None,
                when(Message::OpenInEditor),
            ))
            .push(menu_separator())
            .push(menu_item(
                None,
                "Settings…",
                Some(shortcut_label("Mod+,")),
                Some(Message::OpenSettings),
            ))
            .push(menu_item(
                None,
                "Keyboard Shortcuts",
                None,
                Some(Message::OpenSettingsAt(SettingsSection::Shortcuts)),
            ))
            .push(menu_separator())
            .push(menu_item(None, update_label, None, update_action))
            .push(menu_item(
                None,
                "About Readfence",
                None,
                Some(Message::OpenSettingsAt(SettingsSection::About)),
            ));

        panel(items, 250.0, 6.0)
    }

    /// The find control, floating over the page's top-right corner.
    pub fn view_find_pill(&self) -> Element<'_, Message> {
        let has_query = !self.find.query.is_empty();
        let has_matches = !self.find.matches.is_empty();
        let miss = has_query && !has_matches;

        let summary: Element<'_, Message> = if miss {
            text("No results").size(12).style(text_danger).into()
        } else if has_query {
            text(format!(
                "{} / {}",
                self.find.current + 1,
                self.find.matches.len()
            ))
            .size(12)
            .style(text_secondary)
            .into()
        } else {
            Space::new().into()
        };

        let small = |glyph: Icon, label: String, message: Option<Message>| {
            let tone = if message.is_some() {
                Tone::Ink
            } else {
                Tone::Tertiary
            };
            tip(
                button(container(icon(glyph, 16.0, tone)).center(Fill))
                    .width(28)
                    .height(28)
                    .padding(0)
                    .on_press_maybe(message)
                    .style(style_btn_ghost),
                label,
            )
        };

        let pill = row![
            icon(Icon::Search, 16.0, Tone::Secondary),
            text_input("Find in document", &self.find.query)
                .id(FIND_INPUT_ID)
                .on_input(Message::FindQueryChanged)
                .on_submit(Message::FindSubmit)
                .size(14)
                .padding([6, 8])
                .width(Fill)
                .style(style_input_bare),
            summary,
            Space::new().width(4),
            small(
                Icon::ChevronUp,
                format!("Previous  {}", shortcut_label("Mod+Shift+G")),
                has_matches.then_some(Message::FindPrevious),
            ),
            small(
                Icon::ChevronDown,
                format!("Next  {}", shortcut_label("Mod+G")),
                has_matches.then_some(Message::FindNext),
            ),
            small(
                Icon::Close,
                "Close  Esc".to_string(),
                Some(Message::CloseFind)
            ),
        ]
        .spacing(2)
        .align_y(Center);

        let width = 380.0_f32.min(self.window_width - 32.0);
        container(
            container(pill)
                .width(width)
                .center_y(38)
                .padding(Padding {
                    left: 12.0,
                    right: 4.0,
                    ..Padding::ZERO
                })
                .style(if miss {
                    style_find_pill_miss
                } else {
                    style_find_pill
                }),
        )
        .align_right(Fill)
        .padding(Padding {
            top: 12.0,
            right: 16.0,
            ..Padding::ZERO
        })
        .into()
    }

    /// The page with the sidebar: docked beside it with a handle that
    /// resizes it, or, in a narrow window, as a drawer over it.
    /// The page with the sidebar: docked beside it when there is room, as
    /// a drawer over it when the window is narrow.
    ///
    /// The widget structure is the same in every state, the page always in
    /// the same place, so docking, opening the drawer or resizing never
    /// resets the page's scroll position.
    pub fn with_sidebar<'a>(&'a self, page: Element<'a, Message>) -> Element<'a, Message> {
        let docked = self.sidebar_docked();
        let drawer = !docked && self.is_narrow() && self.sidebar_open_narrow;

        let (sidebar, handle): (Element<'a, Message>, Element<'a, Message>) = if docked {
            let handle = mouse_area(
                container(container(Space::new().width(1).height(Fill)).style(
                    if self.sidebar_resizing {
                        style_handle_active
                    } else {
                        style_handle
                    },
                ))
                .center_x(SIDEBAR_HANDLE)
                .height(Fill),
            )
            .interaction(mouse::Interaction::ResizingHorizontally)
            .on_press(Message::SidebarDragStarted)
            .on_release(Message::SidebarDragEnded);
            (self.view_sidebar(self.sidebar_width), handle.into())
        } else {
            (Space::new().into(), Space::new().into())
        };

        let mut layers = vec![page];
        if drawer {
            layers.push(
                mouse_area(
                    container(Space::new().width(Fill).height(Fill))
                        .width(Fill)
                        .height(Fill)
                        .style(style_scrim),
                )
                .on_press(Message::ToggleSidebar)
                .into(),
            );
            layers.push(
                mouse_area(
                    container(self.view_sidebar(DRAWER_WIDTH))
                        .height(Fill)
                        .style(style_drawer),
                )
                .interaction(mouse::Interaction::Idle)
                .on_press(Message::NoOp)
                .into(),
            );
        }
        let main = Stack::with_children(layers).width(Fill).height(Fill);
        let body = row![sidebar, handle, main].height(Fill);

        // While resizing, the whole body follows the pointer too. Events
        // reach it at once, where the window-wide listener only starts after
        // the press has been handled, so a quick press and release could
        // otherwise leave the edge stuck to the pointer.
        let area = mouse_area(body);
        if self.sidebar_resizing {
            area.interaction(mouse::Interaction::ResizingHorizontally)
                .on_move(|point| Message::SidebarDragged(point.x))
                .on_release(Message::SidebarDragEnded)
                .into()
        } else {
            area.into()
        }
    }

    fn view_sidebar(&self, width: f32) -> Element<'_, Message> {
        // A name shared by two open files gets its folder beside it.
        let mut name_counts: HashMap<String, usize> = HashMap::new();
        for file in &self.files {
            *name_counts.entry(file_name(&file.path)).or_default() += 1;
        }

        let rows: Vec<Element<'_, Message>> = self
            .files
            .iter()
            .enumerate()
            .map(|(i, file)| {
                let name = file_name(&file.path);
                let is_active = i == self.active;
                let mut label = row![
                    icon(Icon::File, 15.0, Tone::Secondary),
                    text(name.clone()).size(13).wrapping(text::Wrapping::None)
                ]
                .spacing(8)
                .align_y(Center);
                if name_counts.get(&name).copied().unwrap_or(0) > 1 {
                    label = label.push(
                        text(folder_name(&file.path))
                            .size(12)
                            .wrapping(text::Wrapping::None)
                            .style(text_secondary),
                    );
                }
                let select = button(container(label).center_y(Fill).clip(true))
                    .on_press(Message::SelectFile(i))
                    .width(Fill)
                    .height(28)
                    .padding([0, 10])
                    .style(if is_active {
                        style_file_active
                    } else {
                        style_file_inactive
                    });

                // The close button shows on the active row and under the
                // pointer; elsewhere an empty slot keeps the rows aligned.
                let close: Element<'_, Message> = if is_active || self.hovered_file == Some(i) {
                    tip(
                        button(container(icon(Icon::Close, 12.0, Tone::Secondary)).center(Fill))
                            .on_press(Message::CloseFile(i))
                            .width(22)
                            .height(22)
                            .padding(0)
                            .style(style_btn_ghost_dim),
                        format!("Close  {}", shortcut_label("Mod+W")),
                    )
                } else {
                    Space::new().width(22).height(22).into()
                };

                let row = mouse_area(row![select, close].spacing(2).align_y(Center))
                    .on_enter(Message::HoverFile(i, true))
                    .on_exit(Message::HoverFile(i, false));
                tooltip(
                    row,
                    container(text(file.path.display().to_string()).size(12))
                        .padding([4, 8])
                        .style(style_panel),
                    tooltip::Position::Bottom,
                )
                .delay(Duration::from_millis(700))
                .into()
            })
            .collect();

        // The outline lists the active document's headings, indented from
        // the shallowest level present; each entry scrolls to its section,
        // and the section being read is marked.
        let headings: Vec<(usize, u8, &str)> = self
            .files
            .get(self.active)
            .map(|file| {
                file.rendered_blocks
                    .iter()
                    .enumerate()
                    .filter_map(|(index, block)| match block.kind {
                        RenderedBlockKind::Heading(level) => {
                            Some((index, level, block.text.as_str()))
                        }
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let top_level = headings
            .iter()
            .map(|(_, level, _)| *level)
            .min()
            .unwrap_or(1);

        let outline: Element<'_, Message> = if headings.is_empty() {
            container(
                text("No headings in this document")
                    .size(12)
                    .style(text_secondary),
            )
            .padding([4, 10])
            .into()
        } else {
            let entries: Vec<Element<'_, Message>> = headings
                .into_iter()
                .map(|(index, level, title)| {
                    let indent = 10.0 + f32::from(level - top_level) * 14.0;
                    let current = self.current_heading == Some(index);
                    button(
                        container(text(title).size(13).wrapping(text::Wrapping::None))
                            .center_y(Fill)
                            .clip(true),
                    )
                    .on_press(Message::JumpToBlock(index))
                    .width(Fill)
                    .height(28)
                    .padding(Padding {
                        top: 0.0,
                        right: 8.0,
                        bottom: 0.0,
                        left: indent,
                    })
                    .style(if current {
                        style_outline_current
                    } else {
                        style_outline_entry
                    })
                    .into()
                })
                .collect();
            column(entries).spacing(1).into()
        };

        let caption_padding = |top: f32| Padding {
            top,
            right: 18.0,
            bottom: 6.0,
            left: 18.0,
        };

        container(
            column![
                container(caption("OPEN FILES")).padding(caption_padding(14.0)),
                container(
                    scrollable(column(rows).spacing(1).padding([0, 8])).style(style_scrollable),
                )
                .max_height(260),
                container(caption("OUTLINE")).padding(caption_padding(18.0)),
                scrollable(container(outline).padding(Padding {
                    top: 0.0,
                    right: 8.0,
                    bottom: 12.0,
                    left: 8.0,
                }))
                .style(style_scrollable)
                .height(Fill),
            ]
            .height(Fill),
        )
        .width(width)
        .height(Fill)
        .style(style_chrome)
        .into()
    }

    /// Messages on the left; length, reading time and position on the
    /// right.
    pub fn view_status_bar(&self) -> Element<'_, Message> {
        let message: Element<'_, Message> = match &self.notice {
            Some(notice) => {
                let error = notice.tone == NoticeTone::Error;
                text(notice.text.as_str())
                    .size(12)
                    .style(move |theme: &Theme| {
                        if error {
                            text_danger(theme)
                        } else {
                            text_secondary(theme)
                        }
                    })
                    .into()
            }
            None => Space::new().into(),
        };

        let mut bar = row![message, Space::new().width(Fill)]
            .spacing(10)
            .align_y(Center);
        if let Some(file) = self.files.get(self.active) {
            let percent = (self.scroll_fraction.clamp(0.0, 1.0) * 100.0).round() as u32;
            bar = bar.push(
                text(format!(
                    "{} words · {} min read · {percent}%",
                    word_count(&file.content),
                    reading_time_minutes(&file.content)
                ))
                .size(12)
                .style(text_secondary),
            );
        }

        container(bar)
            .width(Fill)
            .center_y(24)
            .padding([0, 12])
            .style(style_status_bar)
            .into()
    }
}
