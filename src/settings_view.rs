//! The Settings page and the one-time "make Readfence the default" prompt.

use crate::app::{App, DefaultAction, SettingsSection, fullscreen_shortcut_label, shortcut_label};
use crate::default_app::{self, Status};
use crate::fonts;
use crate::messages::Message;
use crate::settings::{ReadingWidth, ThemeMode};
use crate::styles::{
    style_btn_ghost, style_btn_primary, style_btn_secondary, style_btn_seg, style_btn_seg_active,
    style_panel, style_picker, style_scrollable, style_subtle_panel, style_toggler,
};
use crate::updates::UpdateStatus;
use crate::view::shortcut_key;
use iced::widget::{
    Space, button, column, container, pick_list, row, rule, scrollable, text, toggler,
};
use iced::{Center, Element, Fill, Font, Theme};

fn dim(theme: &Theme) -> text::Style {
    crate::styles::text_secondary(theme)
}

fn danger(theme: &Theme) -> text::Style {
    crate::styles::text_danger(theme)
}

fn bold() -> Font {
    Font {
        weight: iced::font::Weight::Bold,
        ..fonts::BODY
    }
}

/// The label on the button that makes Readfence the default.
fn make_default_label() -> &'static str {
    if default_app::SETS_DIRECTLY {
        "Set as Default"
    } else {
        "Open Default Apps ↗"
    }
}

impl App {
    pub fn view_settings(&self) -> Element<'_, Message> {
        let nav = SettingsSection::ALL
            .iter()
            .fold(column![].spacing(4), |nav, section| {
                let style = if *section == self.settings_section {
                    style_btn_seg_active
                } else {
                    style_btn_seg
                };
                nav.push(
                    button(text(section.title()).size(13))
                        .on_press(Message::ShowSettingsSection(*section))
                        .style(style)
                        .width(Fill)
                        .padding([8, 12]),
                )
            })
            .width(160);

        let content = match self.settings_section {
            SettingsSection::General => self.view_settings_general(),
            SettingsSection::Appearance => self.view_settings_appearance(),
            SettingsSection::Updates => self.view_settings_updates(),
            SettingsSection::Shortcuts => view_settings_shortcuts(),
            SettingsSection::About => view_settings_about(),
        };

        let header = row![
            text("Settings").size(22).font(bold()),
            Space::new().width(Fill),
            button(text("Done").size(13))
                .on_press(Message::CloseSettings)
                .style(style_btn_primary)
                .padding([7, 18]),
        ]
        .align_y(Center);

        let body = row![
            nav,
            rule::vertical(1),
            scrollable(container(content).padding([4, 24]).width(Fill))
                .style(style_scrollable)
                .height(Fill),
        ]
        .spacing(18)
        .height(Fill);

        let panel = container(column![header, rule::horizontal(1), body].spacing(16))
            .max_width(880)
            .height(Fill)
            .padding([24, 28])
            .style(style_panel);

        container(panel)
            .center_x(Fill)
            .height(Fill)
            .padding(24)
            .into()
    }

    fn view_settings_general(&self) -> Element<'_, Message> {
        let mut general = column![
            section_heading("Default Markdown viewer"),
            self.view_default_control(),
            rule::horizontal(1),
            setting_toggle(
                "Reopen documents from last time",
                "When Readfence starts, bring back the documents that were open when it closed.",
                self.settings.restore_session,
                Message::SetRestoreSession,
            ),
        ]
        .spacing(18);

        if cfg!(not(target_os = "macos")) {
            general = general.push(setting_toggle(
                "Open files in the existing window",
                "Opening a file while Readfence is running adds it to that window instead of starting another. Takes effect the next time Readfence starts.",
                self.settings.single_instance,
                Message::SetSingleInstance,
            ));
        }

        general
            .push(setting_toggle(
                "Load remote images",
                "Download images that documents link to on the web. Turn off to read without network requests, which also stops tracking images.",
                self.settings.load_remote_images,
                Message::SetLoadRemoteImages,
            ))
            .into()
    }

    /// Status of the default-viewer setting and the button to change it.
    fn view_default_control(&self) -> Element<'_, Message> {
        let status_line: Element<'_, Message> = match &self.default_status {
            None => text("Checking…").size(13).style(dim).into(),
            Some(Status::IsDefault) => text("✓  Readfence opens .md and .markdown files")
                .size(13)
                .into(),
            Some(Status::NotDefault {
                current: Some(current),
            }) => text(format!("Markdown files open in {current}"))
                .size(13)
                .into(),
            Some(Status::NotDefault { current: None }) => {
                text("No app is set to open Markdown files").size(13).into()
            }
            Some(Status::Unavailable(reason)) => text(reason.clone()).size(13).style(dim).into(),
        };

        let mut control = column![status_line].spacing(10);
        let can_change = matches!(self.default_status, Some(Status::NotDefault { .. }));

        match &self.default_action {
            DefaultAction::Working => {
                control = control.push(text("Working…").size(12).style(dim));
            }
            DefaultAction::Done { .. } => {
                control = control.push(
                    row![
                        text("Done. Double-clicked Markdown files now open in Readfence.")
                            .size(12)
                            .style(dim),
                        button(text("Undo").size(12))
                            .on_press(Message::UndoMakeDefault)
                            .style(style_btn_ghost)
                            .padding([5, 12]),
                    ]
                    .spacing(10)
                    .align_y(Center),
                );
            }
            DefaultAction::OpenedSystemSettings => {
                control = control.push(
                    row![
                        text("Pick Readfence for .md files in Default Apps, then come back.")
                            .size(12)
                            .style(dim),
                        button(text("Check Again").size(12))
                            .on_press(Message::CheckDefaultStatus)
                            .style(style_btn_ghost)
                            .padding([5, 12]),
                    ]
                    .spacing(10)
                    .align_y(Center),
                );
            }
            DefaultAction::Failed(error) => {
                control = control.push(
                    text(format!("Couldn't change the default: {error}"))
                        .size(12)
                        .style(danger),
                );
            }
            DefaultAction::Idle => {}
        }

        if can_change && self.default_action != DefaultAction::Working {
            control = control.push(
                button(text(make_default_label()).size(13))
                    .on_press(Message::MakeDefault)
                    .style(style_btn_primary)
                    .padding([7, 16]),
            );
        }
        control.into()
    }

    fn view_settings_appearance(&self) -> Element<'_, Message> {
        let modes = ThemeMode::ALL
            .into_iter()
            .fold(row![].spacing(2), |segments, mode| {
                let selected = self.settings.theme_mode == mode;
                segments.push(
                    button(text(mode.label()).size(13))
                        .on_press(Message::SetThemeMode(mode))
                        .style(if selected {
                            style_btn_seg_active
                        } else {
                            style_btn_seg
                        })
                        .padding([5, 14]),
                )
            });
        let tone_picker = |label: &'static str, dark: bool| {
            let chosen = if dark {
                self.settings.dark_theme.as_deref()
            } else {
                self.settings.light_theme.as_deref()
            };
            let themes = App::themes_for(dark);
            let selected = themes
                .iter()
                .find(|theme| Some(theme.to_string().as_str()) == chosen)
                .cloned()
                .or_else(|| {
                    (self.theme.extended_palette().is_dark == dark).then(|| self.theme.clone())
                });
            column![
                text(label).size(13).style(dim),
                pick_list(themes, selected, Message::SetToneTheme)
                    .text_size(13)
                    .padding([8, 10])
                    .width(220)
                    .style(style_picker),
            ]
            .spacing(6)
        };
        let theme = column![
            text("Theme").size(14),
            container(modes).padding(2).style(style_subtle_panel),
            row![
                tone_picker("Light theme", false),
                tone_picker("Dark theme", true)
            ]
            .spacing(16),
            text("System follows your computer's light or dark appearance.")
                .size(12)
                .style(dim),
        ]
        .spacing(8);

        let size = column![
            text("Text size").size(14),
            row![
                button(text("−").size(15))
                    .on_press(Message::DecreaseFontSize)
                    .style(style_btn_ghost)
                    .padding([6, 12]),
                container(
                    text(format!(
                        "{}%",
                        (self.font_size / crate::app::DEFAULT_FONT_SIZE * 100.0).round() as u32
                    ))
                    .size(13)
                )
                .padding([6, 14])
                .style(style_subtle_panel),
                button(text("+").size(15))
                    .on_press(Message::IncreaseFontSize)
                    .style(style_btn_ghost)
                    .padding([6, 12]),
                button(text("Reset").size(13))
                    .on_press(Message::ResetFontSize)
                    .style(style_btn_ghost)
                    .padding([6, 12]),
            ]
            .spacing(6)
            .align_y(Center),
        ]
        .spacing(8);

        // The column's width grows with the text size, so lines keep their
        // length when zooming.
        let widths = ReadingWidth::ALL
            .into_iter()
            .fold(row![].spacing(2), |segments, width| {
                let selected = self.settings.reading_width == width;
                segments.push(
                    button(text(width.label()).size(13))
                        .on_press(Message::SetReadingWidth(width))
                        .style(if selected {
                            style_btn_seg_active
                        } else {
                            style_btn_seg
                        })
                        .padding([5, 14]),
                )
            });
        let reading_width = column![
            text("Reading width").size(14),
            container(widths).padding(2).style(style_subtle_panel),
            text("How wide the text column may grow. Full uses the whole window.")
                .size(12)
                .style(dim),
        ]
        .spacing(8);

        column![section_heading("Appearance"), theme, size, reading_width]
            .spacing(18)
            .into()
    }

    fn view_settings_updates(&self) -> Element<'_, Message> {
        let status = match self.update_status {
            UpdateStatus::Checking => "Checking for updates…".to_string(),
            UpdateStatus::UpToDate => "You're up to date".to_string(),
            UpdateStatus::Available => match &self.update_notice {
                Some(notice) => format!("Version {} is available", notice.version),
                None => "A new version is available".to_string(),
            },
            UpdateStatus::Failed => "Couldn't reach GitHub. Try again later.".to_string(),
            UpdateStatus::Unknown => "Not checked yet".to_string(),
        };
        let checking = self.update_status == UpdateStatus::Checking;
        let check = button(text("Check Now").size(13))
            .style(style_btn_secondary)
            .padding([7, 16]);
        let check = if checking {
            check
        } else {
            check.on_press(Message::CheckForUpdates)
        };

        column![
            section_heading("Updates"),
            setting_toggle(
                "Check for updates automatically",
                "Look for a new release when Readfence starts and every six hours. Updates are only installed when you choose to.",
                self.settings.check_for_updates,
                Message::SetCheckForUpdates,
            ),
            rule::horizontal(1),
            column![
                text(concat!("Readfence ", env!("CARGO_PKG_VERSION"))).size(14),
                text(status).size(13).style(dim),
            ]
            .spacing(4),
            check,
        ]
        .spacing(18)
        .into()
    }

    /// The one-time prompt. `inline` places it on the welcome screen;
    /// otherwise it is a floating card.
    pub fn view_default_prompt(&self, inline: bool) -> Element<'_, Message> {
        let current = match &self.default_status {
            Some(Status::NotDefault {
                current: Some(current),
            }) => format!(" Right now they open in {current}."),
            _ => String::new(),
        };
        let body = if default_app::SETS_DIRECTLY {
            format!("Double-clicked .md and .markdown files would open here.{current}")
        } else {
            format!(
                "Windows asks you to choose this in Default Apps: pick Readfence for .md files there.{current}"
            )
        };

        let ghost = |label: &'static str, message: Message| {
            button(text(label).size(13))
                .on_press(message)
                .style(style_btn_ghost)
                .padding([7, 14])
        };
        let primary = |label: &'static str, message: Message| {
            button(text(label).size(13))
                .on_press(message)
                .style(style_btn_primary)
                .padding([7, 16])
        };

        let (title, body, actions): (&str, String, Element<'_, Message>) =
            match &self.default_action {
                DefaultAction::Working => (
                    "Setting Readfence as the default…",
                    String::new(),
                    Space::new().into(),
                ),
                DefaultAction::Done { .. } => (
                    "Readfence now opens Markdown files",
                    "Double-click any .md file to read it here.".to_string(),
                    row![
                        ghost("Undo", Message::UndoMakeDefault),
                        primary("Done", Message::DismissDefaultPrompt)
                    ]
                    .spacing(8)
                    .into(),
                ),
                DefaultAction::OpenedSystemSettings
                    if self.default_status == Some(Status::IsDefault) =>
                {
                    (
                        "Readfence now opens Markdown files",
                        String::new(),
                        primary("Done", Message::DismissDefaultPrompt).into(),
                    )
                }
                DefaultAction::OpenedSystemSettings => (
                    "Finish in Default Apps",
                    "Choose Readfence for .md files, then come back here.".to_string(),
                    row![
                        ghost("Done", Message::DismissDefaultPrompt),
                        primary("Check Again", Message::CheckDefaultStatus)
                    ]
                    .spacing(8)
                    .into(),
                ),
                DefaultAction::Failed(error) => (
                    "Couldn't change the default",
                    error.clone(),
                    row![
                        ghost("Not now", Message::DismissDefaultPrompt),
                        primary("Try Again", Message::MakeDefault)
                    ]
                    .spacing(8)
                    .into(),
                ),
                DefaultAction::Idle => (
                    "Open Markdown files with Readfence?",
                    body,
                    row![
                        ghost("Not now", Message::DismissDefaultPrompt),
                        primary(make_default_label(), Message::MakeDefault)
                    ]
                    .spacing(8)
                    .into(),
                ),
            };

        let mut card = column![text(title).size(15).font(bold())].spacing(8);
        if !body.is_empty() {
            card = card.push(text(body).size(13).style(dim));
        }
        card = card.push(container(actions).align_right(Fill));

        let card = container(card).padding([16, 18]);
        if inline {
            card.width(Fill).style(style_subtle_panel).into()
        } else {
            card.width(360).style(style_panel).into()
        }
    }
}

fn section_heading(title: &str) -> Element<'_, Message> {
    text(title).size(17).font(bold()).into()
}

fn setting_toggle<'a>(
    label: &'a str,
    description: &'a str,
    value: bool,
    on_toggle: fn(bool) -> Message,
) -> Element<'a, Message> {
    column![
        toggler(value)
            .label(label)
            .text_size(14)
            .size(20)
            .spacing(12)
            .style(style_toggler)
            .on_toggle(on_toggle),
        container(text(description).size(12).style(dim)).padding(iced::Padding {
            left: 52.0,
            ..iced::Padding::ZERO
        }),
    ]
    .spacing(4)
    .into()
}

fn view_settings_shortcuts<'a>() -> Element<'a, Message> {
    let rows = [
        (shortcut_label("Mod+O"), "Open files"),
        (shortcut_label("Mod+Shift+O"), "Open a folder"),
        (shortcut_label("Mod+W"), "Close the current document"),
        (shortcut_label("Mod+B"), "Show or hide the sidebar"),
        (
            shortcut_label("Mod+U"),
            "Switch between rendered and source",
        ),
        (shortcut_label("Mod+F"), "Find in document"),
        (shortcut_label("Mod+G"), "Next search hit"),
        (shortcut_label("Shift+Mod+G"), "Previous search hit"),
        (shortcut_label("Mod+C"), "Copy the selection"),
        (shortcut_label("Mod+A"), "Select the whole document"),
        (
            format!("{} / {}", shortcut_label("Mod+="), shortcut_label("Mod+-")),
            "Text size",
        ),
        (shortcut_label("Mod+0"), "Reset the text size"),
        (shortcut_label("Mod+Scroll"), "Zoom the text"),
        (fullscreen_shortcut_label(), "Full screen"),
        (shortcut_label("Mod+,"), "Settings"),
        (
            "Esc".to_string(),
            "Close find, Settings or menus; leave full screen",
        ),
    ];
    rows.into_iter()
        .fold(
            column![section_heading("Keyboard shortcuts")].spacing(12),
            |list, (keys, action)| {
                list.push(
                    row![
                        container(shortcut_key(keys)).width(100),
                        text(action).size(13),
                    ]
                    .align_y(Center),
                )
            },
        )
        .into()
}

fn view_settings_about<'a>() -> Element<'a, Message> {
    column![
        section_heading("About Readfence"),
        text(concat!("Version ", env!("CARGO_PKG_VERSION"))).size(14),
        text("A focused Markdown reader.").size(13).style(dim),
        text("Readfence is MIT licensed. It includes the Inter and JetBrains Mono typefaces, both under the SIL Open Font License 1.1.")
            .size(13)
            .style(dim),
        button(text("Visit GitHub page").size(13))
            .on_press(Message::OpenRepoPage)
            .style(style_btn_secondary)
            .padding([7, 16]),
    ]
    .spacing(12)
    .into()
}
