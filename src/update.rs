use crate::app::{
    App, DEFAULT_FONT_SIZE, DefaultAction, LocalImage, MAX_FONT_SIZE, MAX_REMOTE_DOWNLOADS,
    MIN_FONT_SIZE, Notice, NoticeTone, OpenFile, Popover, RemoteImage, SIDEBAR_HANDLE, SIDEBAR_MAX,
    SIDEBAR_MIN, ViewMode, looks_like_svg, raster_dimensions, svg_dimensions,
};
use crate::default_app;
use crate::files::{
    LoadOutcome, LoadedFile, decode, load_files, load_folder, load_paths, skipped_summary,
};
use crate::find::{self, FindMatch, line_column};
use crate::links::{self, LinkTarget};
use crate::markdown_text::{
    ImageSource, RenderedBlockKind, copy_gap, rendered_blocks, selectable_text, source_spans,
};
use crate::messages::Message;
use crate::selection_group::{BlockTops, DOCUMENT_SCROLL_ID, LocateBlock};
use crate::settings::PromptState;
use crate::updates::{InstallState, UpdateCheckOutcome, UpdateStatus, install_update};
use crate::view::{FIND_INPUT_ID, SOURCE_EDITOR_ID, SOURCE_SCROLL_ID, SWITCHER_INPUT_ID};
use iced::advanced::text::editor::{Cursor, Position};
use iced::advanced::widget::operation::Focusable;
use iced::advanced::widget::{Id, Operation};
use iced::widget::{image, operation, operation::AbsoluteOffset, svg, text_editor};
use iced::{Point, Rectangle, Task, clipboard, window};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long status bar messages stay up; problems linger a little longer
/// so there is time to read them.
const INFO_NOTICE_DURATION: Duration = Duration::from_millis(2500);
const ERROR_NOTICE_DURATION: Duration = Duration::from_millis(6000);

/// Space left above a block that was jumped to, so it does not sit hard
/// against the top edge.
const JUMP_MARGIN: f32 = 24.0;

impl App {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::OpenDialog => {
                self.popover = None;
                Task::perform(load_files(), Message::FilesLoaded)
            }

            Message::OpenFolderDialog => {
                self.popover = None;
                Task::perform(load_folder(), Message::FilesLoaded)
            }

            Message::TogglePopover(popover) => {
                if self.popover == Some(popover) {
                    self.popover = None;
                    return Task::none();
                }
                self.popover = Some(popover);
                if popover == Popover::Switcher {
                    self.switcher_query.clear();
                    return operation::focus(SWITCHER_INPUT_ID);
                }
                Task::none()
            }

            Message::ClosePopover => {
                self.popover = None;
                Task::none()
            }

            Message::SwitcherQueryChanged(query) => {
                self.switcher_query = query;
                Task::none()
            }

            Message::SwitcherSubmit => {
                let (open, recent) = self.switcher_matches();
                self.popover = None;
                if let Some(&index) = open.iter().find(|&&index| index != self.active) {
                    self.update(Message::SelectFile(index))
                } else if let Some(path) = recent.first() {
                    self.update(Message::OpenRecent(path.clone()))
                } else {
                    Task::none()
                }
            }

            Message::OpenRecent(path) => {
                self.popover = None;
                Task::perform(load_paths(vec![path]), Message::FilesLoaded)
            }

            Message::SetThemeMode(mode) => {
                self.settings.theme_mode = mode;
                self.forced_theme = None;
                self.save_settings();
                self.apply_theme();
                Task::none()
            }

            Message::SetToneTheme(theme) => {
                let name = Some(theme.to_string());
                if theme.extended_palette().is_dark {
                    self.settings.dark_theme = name;
                } else {
                    self.settings.light_theme = name;
                }
                self.forced_theme = None;
                self.save_settings();
                self.apply_theme();
                Task::none()
            }

            Message::SystemThemeChanged(mode) => {
                match mode {
                    iced::theme::Mode::Dark => self.system_dark = true,
                    iced::theme::Mode::Light => self.system_dark = false,
                    iced::theme::Mode::None => {}
                }
                self.apply_theme();
                Task::none()
            }

            Message::CopyPlainText => {
                self.popover = None;
                let text = self
                    .files
                    .get(self.active)
                    .map(|file| file.rendered_text.clone())
                    .unwrap_or_default();
                self.copy_text(text)
            }

            Message::CopyMarkdownSource => {
                self.popover = None;
                let text = self
                    .files
                    .get(self.active)
                    .map(|file| file.content.clone())
                    .unwrap_or_default();
                self.copy_text(text)
            }

            Message::CopyFilePath => {
                self.popover = None;
                let text = self
                    .files
                    .get(self.active)
                    .map(|file| file.path.display().to_string())
                    .unwrap_or_default();
                self.copy_text(text)
            }

            Message::RevealFile => {
                self.popover = None;
                let Some(path) = self.files.get(self.active).map(|file| file.path.clone()) else {
                    return Task::none();
                };
                match links::reveal_in_file_manager(&path) {
                    Ok(()) => Task::none(),
                    Err(error) => self.show_notice(
                        format!("Couldn't show {}: {error}", display_name(&path)),
                        NoticeTone::Error,
                    ),
                }
            }

            Message::OpenInEditor => {
                self.popover = None;
                let Some(path) = self.files.get(self.active).map(|file| file.path.clone()) else {
                    return Task::none();
                };
                match links::open_in_editor(&path) {
                    Ok(()) => Task::none(),
                    Err(error) => self.show_notice(
                        format!("Couldn't open an editor: {error}"),
                        NoticeTone::Error,
                    ),
                }
            }

            Message::DocumentScrolled(viewport) => {
                self.scroll_offset = viewport.absolute_offset().y;
                self.scroll_fraction = viewport.relative_offset().y;
                let key = self.layout_key();
                match &self.block_tops {
                    Some((measured, _)) if *measured == key => {
                        self.update_current_heading();
                        Task::none()
                    }
                    // The layout changed since the blocks were measured.
                    _ => iced::advanced::widget::operate(BlockTops::default())
                        .map(move |tops| Message::BlockTops(key, tops)),
                }
            }

            Message::BlockTops(key, tops) => {
                self.block_tops = Some((key, tops));
                self.update_current_heading();
                Task::none()
            }

            Message::SourceScrolled(viewport) => {
                self.source_offset = viewport.absolute_offset().y;
                self.scroll_fraction = viewport.relative_offset().y;
                self.update_current_heading();
                Task::none()
            }

            Message::SidebarDragStarted => {
                self.sidebar_resizing = true;
                Task::none()
            }

            Message::SidebarDragged(x) => {
                if self.sidebar_resizing {
                    self.sidebar_width = (x - SIDEBAR_HANDLE / 2.0)
                        .clamp(SIDEBAR_MIN, SIDEBAR_MAX)
                        .round();
                }
                Task::none()
            }

            Message::SidebarDragEnded => {
                if !self.sidebar_resizing {
                    return Task::none();
                }
                self.sidebar_resizing = false;
                self.persist_session();
                Task::none()
            }

            Message::DragWindow => {
                self.popover = None;
                window::latest().and_then(window::drag)
            }

            Message::ToggleMaximize => window::latest().and_then(window::toggle_maximize),

            Message::FileDropped(path) => {
                self.drop_hover = false;
                Task::perform(load_paths(vec![path]), Message::FilesLoaded)
            }

            Message::OpenPaths(paths) => {
                self.opened_from_os = true;
                Task::perform(load_paths(paths), Message::FilesLoaded)
            }

            Message::InstanceRequest(paths) => {
                let open = if paths.is_empty() {
                    Task::none()
                } else {
                    self.update(Message::OpenPaths(paths))
                };
                let raise = window::latest().and_then(|id| {
                    Task::batch([window::minimize(id, false), window::gain_focus(id)])
                });
                Task::batch([open, raise])
            }

            Message::FilesLoaded(outcome) => {
                let notice = self.report_load(&outcome);
                // The last requested document becomes active, including one
                // that was already open.
                if let Some(index) = self.add_files(outcome.files) {
                    self.active = index;
                    // Show what was just opened, not the Settings page.
                    self.settings_open = false;
                    self.popover = None;
                }
                let changed = self.document_changed();
                let anchor = self.take_pending_anchor();
                Task::batch([notice, changed, anchor])
            }

            Message::SessionRestored(outcome, active) => {
                let missing = outcome.skipped.len();
                self.add_files(outcome.files);
                // A document opened from Finder while the session was still
                // loading stays in front; the session's files join it.
                if !self.opened_from_os {
                    self.active = active
                        .and_then(|path| self.files.iter().position(|file| file.path == path))
                        .unwrap_or(0);
                }
                let notice = match missing {
                    0 => Task::none(),
                    1 => self.show_notice(
                        "1 document from your last session couldn't be reopened",
                        NoticeTone::Info,
                    ),
                    count => self.show_notice(
                        format!("{count} documents from your last session couldn't be reopened"),
                        NoticeTone::Info,
                    ),
                };
                Task::batch([notice, self.document_changed()])
            }

            Message::SelectFile(i) => {
                if i < self.files.len() {
                    self.active = i;
                }
                self.popover = None;
                // A drawer closes once a document is chosen from it.
                self.sidebar_open_narrow = false;
                self.document_changed()
            }

            Message::CloseFile(i) => {
                if i < self.files.len() {
                    self.files.remove(i);
                    self.active = index_after_close(self.active, i, self.files.len());
                }
                self.document_changed()
            }

            Message::CloseActiveFile => {
                if self.files.is_empty() {
                    Task::none()
                } else {
                    self.update(Message::CloseFile(self.active))
                }
            }

            Message::ToggleSidebar => {
                // In a narrow window the sidebar opens just for now; the
                // remembered preference is for wide windows.
                if self.is_narrow() {
                    self.sidebar_open_narrow = !self.sidebar_open_narrow;
                } else {
                    self.sidebar_visible = !self.sidebar_visible;
                    self.persist_session();
                }
                Task::none()
            }

            Message::SetReadingWidth(width) => {
                self.settings.reading_width = width;
                self.save_settings();
                Task::none()
            }

            Message::FilesHovered => {
                self.drop_hover = true;
                Task::none()
            }

            Message::FilesHoveredLeft => {
                self.drop_hover = false;
                Task::none()
            }

            Message::HoverFile(index, inside) => {
                if inside {
                    self.hovered_file = Some(index);
                } else if self.hovered_file == Some(index) {
                    self.hovered_file = None;
                }
                Task::none()
            }

            Message::SetViewMode(mode) => self.set_view_mode(mode),

            Message::ToggleViewMode => self.set_view_mode(match self.view_mode {
                ViewMode::Rendered => ViewMode::Source,
                ViewMode::Source => ViewMode::Rendered,
            }),

            Message::IncreaseFontSize => self.set_font_size(self.font_size + 2.0),

            Message::DecreaseFontSize => self.set_font_size(self.font_size - 2.0),

            Message::Zoom(steps) => self.set_font_size(self.font_size + steps as f32),

            Message::ResetFontSize => self.set_font_size(DEFAULT_FONT_SIZE),

            Message::ThemeChanged(theme) => {
                self.choose_theme(&theme);
                self.save_settings();
                Task::none()
            }

            Message::OpenSettings => {
                self.settings_open = true;
                self.popover = None;
                // The default may have changed elsewhere since the last look.
                Task::done(Message::CheckDefaultStatus)
            }

            Message::OpenSettingsAt(section) => {
                self.settings_section = section;
                self.update(Message::OpenSettings)
            }

            Message::CloseSettings => {
                self.settings_open = false;
                Task::none()
            }

            Message::ShowSettingsSection(section) => {
                self.settings_section = section;
                Task::none()
            }

            Message::SetRestoreSession(on) => {
                self.settings.restore_session = on;
                self.save_settings();
                Task::none()
            }

            Message::SetSingleInstance(on) => {
                // Takes effect at the next launch.
                self.settings.single_instance = on;
                self.save_settings();
                Task::none()
            }

            Message::SetLoadRemoteImages(on) => {
                self.settings.load_remote_images = on;
                self.save_settings();
                if on {
                    self.fetch_remote_images()
                } else {
                    // Queued downloads are dropped; ones already running finish.
                    for url in self.remote_queue.drain(..) {
                        self.remote_images.remove(&url);
                    }
                    Task::none()
                }
            }

            Message::SetCheckForUpdates(on) => {
                self.settings.check_for_updates = on;
                self.save_settings();
                if on && self.update_status == UpdateStatus::Unknown {
                    Task::done(Message::CheckForUpdates)
                } else {
                    Task::none()
                }
            }

            Message::CheckDefaultStatus => Task::perform(
                async {
                    tokio::task::spawn_blocking(default_app::status)
                        .await
                        .unwrap_or_else(|_| {
                            default_app::Status::Unavailable("the check crashed".to_string())
                        })
                },
                Message::DefaultStatusChecked,
            ),

            Message::DefaultStatusChecked(status) => {
                let first_result = self.default_status.is_none();
                self.default_status = Some(status);
                if first_result && self.wants_default_prompt() {
                    // On the welcome screen the prompt sits under the Open
                    // button right away; over a document it waits a moment
                    // so it doesn't land on top of the first read.
                    if self.files.is_empty() {
                        self.default_prompt_visible = true;
                    } else {
                        return Task::perform(
                            tokio::time::sleep(std::time::Duration::from_secs(2)),
                            |()| Message::ShowDefaultPrompt,
                        );
                    }
                }
                Task::none()
            }

            Message::ShowDefaultPrompt => {
                self.default_prompt_visible = self.wants_default_prompt();
                Task::none()
            }

            Message::DismissDefaultPrompt => {
                if self.settings.default_prompt == PromptState::Pending {
                    self.settings.default_prompt = PromptState::Dismissed;
                    self.save_settings();
                }
                self.default_prompt_visible = false;
                if self.default_action != DefaultAction::Working {
                    self.default_action = DefaultAction::Idle;
                }
                Task::none()
            }

            Message::MakeDefault => {
                if self.settings.default_prompt == PromptState::Pending {
                    self.settings.default_prompt = PromptState::Accepted;
                    self.save_settings();
                }
                self.default_action = DefaultAction::Working;
                Task::perform(
                    async {
                        tokio::task::spawn_blocking(default_app::make_default)
                            .await
                            .unwrap_or_else(|_| Err("the change crashed".to_string()))
                    },
                    Message::MakeDefaultFinished,
                )
            }

            Message::MakeDefaultFinished(result) => {
                self.default_action = match result {
                    Ok(default_app::Outcome::Done { previous }) => DefaultAction::Done { previous },
                    Ok(default_app::Outcome::OpenedSystemSettings) => {
                        DefaultAction::OpenedSystemSettings
                    }
                    Err(error) => DefaultAction::Failed(error),
                };
                let mut tasks = vec![Task::done(Message::CheckDefaultStatus)];
                if matches!(self.default_action, DefaultAction::Done { .. })
                    && self.default_prompt_visible
                {
                    // The success message (with Undo) stays for a few seconds.
                    self.default_prompt_serial += 1;
                    let serial = self.default_prompt_serial;
                    tasks.push(Task::perform(
                        tokio::time::sleep(std::time::Duration::from_secs(6)),
                        move |()| Message::DefaultPromptTimeout(serial),
                    ));
                }
                Task::batch(tasks)
            }

            Message::DefaultPromptTimeout(serial) => {
                if serial == self.default_prompt_serial {
                    self.default_prompt_visible = false;
                    if matches!(self.default_action, DefaultAction::Done { .. }) {
                        self.default_action = DefaultAction::Idle;
                    }
                }
                Task::none()
            }

            Message::UndoMakeDefault => {
                let DefaultAction::Done { previous } = &self.default_action else {
                    return Task::none();
                };
                let previous = previous.clone();
                self.default_action = DefaultAction::Working;
                self.default_prompt_visible = false;
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || default_app::restore(previous))
                            .await
                            .unwrap_or_else(|_| Err("the change crashed".to_string()))
                    },
                    Message::UndoMakeDefaultFinished,
                )
            }

            Message::UndoMakeDefaultFinished(result) => {
                self.default_action = match result {
                    Ok(()) => DefaultAction::Idle,
                    Err(error) => DefaultAction::Failed(error),
                };
                Task::done(Message::CheckDefaultStatus)
            }

            Message::ToggleFullscreen => {
                // Ask the window rather than trusting a flag: the user may
                // have entered or left fullscreen through the system (the
                // green button on macOS). The flag follows the next resize.
                window::latest().and_then(|id| {
                    window::mode(id).then(move |mode| {
                        let next = if mode == window::Mode::Fullscreen {
                            window::Mode::Windowed
                        } else {
                            window::Mode::Fullscreen
                        };
                        window::set_mode(id, next)
                    })
                })
            }

            Message::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers;
                Task::none()
            }

            Message::EditorAction(action) => {
                // Allow cursor movement and selection; silently drop text edits (read-only).
                if !matches!(action, text_editor::Action::Edit(_))
                    && let Some(file) = self.files.get_mut(self.active)
                {
                    file.editor_content.perform(action);
                }
                Task::none()
            }

            Message::RenderedBlockAction(index, action) => {
                // Allow cursor movement and selection; silently drop text edits (read-only).
                if !matches!(action, text_editor::Action::Edit(_))
                    && let Some(file) = self.files.get_mut(self.active)
                    && let Some(block) = file.rendered_blocks.get_mut(index)
                {
                    block.content.perform(action);
                }
                Task::none()
            }

            Message::RenderedCrossBlockSelection {
                anchor,
                target,
                point,
            } => {
                if let Some(file) = self.files.get_mut(self.active) {
                    let start = anchor.min(target);
                    let end = anchor.max(target);
                    let forward = target > anchor;
                    let far_edge = Point::new(f32::MAX / 4.0, f32::MAX / 4.0);

                    for (index, block) in file.rendered_blocks.iter_mut().enumerate() {
                        if index < start || index > end {
                            block
                                .content
                                .perform(text_editor::Action::Click(Point::ORIGIN));
                        } else if index == anchor {
                            block.content.perform(text_editor::Action::Drag(if forward {
                                far_edge
                            } else {
                                Point::ORIGIN
                            }));
                        } else if index == target {
                            block
                                .content
                                .perform(text_editor::Action::Click(if forward {
                                    Point::ORIGIN
                                } else {
                                    far_edge
                                }));
                            block.content.perform(text_editor::Action::Drag(point));
                        } else {
                            block.content.perform(text_editor::Action::SelectAll);
                        }
                    }
                }
                Task::none()
            }

            Message::RenderedBlockPressed(index) => {
                self.clear_rendered_selections(Some(index));
                Task::none()
            }

            Message::RenderedBlockClicked(index) => {
                let url = self
                    .files
                    .get(self.active)
                    .and_then(|file| file.rendered_blocks.get(index))
                    .and_then(|block| block.link_at_cursor())
                    .map(ToOwned::to_owned);

                match url {
                    Some(url) => self.follow_link(&url),
                    None => Task::none(),
                }
            }

            Message::OpenLink(url) => self.follow_link(&url),

            Message::CopyRenderedSelection => {
                let text = self.rendered_selection_text();
                self.copy_text(text)
            }

            Message::CopyShortcut => {
                let text = match self.view_mode {
                    ViewMode::Rendered => self.rendered_selection_text(),
                    ViewMode::Source => self
                        .files
                        .get(self.active)
                        .and_then(|file| file.editor_content.selection())
                        .unwrap_or_default(),
                };
                self.copy_text(text)
            }

            Message::SelectAllRendered => self.select_all_rendered(),

            Message::SelectAllShortcut => match self.view_mode {
                ViewMode::Rendered => self.select_all_rendered(),
                ViewMode::Source => {
                    if let Some(file) = self.files.get_mut(self.active) {
                        file.editor_content.perform(text_editor::Action::SelectAll);
                    }
                    // Editors only paint their selection while focused.
                    operation::focus(SOURCE_EDITOR_ID)
                }
            },

            Message::CopyCode(index) => {
                let Some(code) = self
                    .files
                    .get(self.active)
                    .and_then(|file| file.rendered_blocks.get(index))
                    .map(|block| block.text.clone())
                else {
                    return Task::none();
                };
                // The button itself confirms the copy, right where the
                // pointer is.
                self.copied_block = Some(index);
                self.copied_serial += 1;
                let serial = self.copied_serial;
                Task::batch([
                    clipboard::write(code),
                    Task::perform(
                        tokio::time::sleep(std::time::Duration::from_millis(1500)),
                        move |()| Message::CopiedTimeout(serial),
                    ),
                ])
            }

            Message::CopiedTimeout(serial) => {
                if serial == self.copied_serial {
                    self.copied_block = None;
                }
                Task::none()
            }

            Message::ClearNotice(serial) => {
                if serial == self.notice_serial {
                    self.notice = None;
                }
                Task::none()
            }

            Message::JumpToBlock(index) => {
                self.sidebar_open_narrow = false;
                match self.view_mode {
                    ViewMode::Rendered => scroll_to_block(index, 0.0),
                    // In the source view, the heading's line.
                    ViewMode::Source => {
                        let line = self
                            .files
                            .get(self.active)
                            .and_then(|file| file.rendered_blocks.get(index))
                            .map_or(0, |block| block.source_line);
                        self.scroll_source_to_line(line, 0.0)
                    }
                }
            }

            Message::OpenFind => {
                self.popover = None;
                self.find.open = true;
                self.refresh_find();
                Task::batch([
                    operation::focus(FIND_INPUT_ID),
                    operation::select_all(FIND_INPUT_ID),
                ])
            }

            Message::CloseFind => {
                self.close_find();
                Task::none()
            }

            Message::Escape => {
                if self.popover.is_some() {
                    self.popover = None;
                } else if self.sidebar_open_narrow && self.is_narrow() {
                    self.sidebar_open_narrow = false;
                } else if self.find.open {
                    self.close_find();
                } else if self.settings_open {
                    self.settings_open = false;
                } else if self.fullscreen {
                    return window::latest()
                        .and_then(|id| window::set_mode(id, window::Mode::Windowed));
                }
                Task::none()
            }

            Message::FindQueryChanged(query) => {
                self.find.query = query;
                self.find.current = 0;
                self.refresh_find();
                self.jump_to_current_match()
            }

            Message::FindNext => self.step_find(1),

            Message::FindPrevious => self.step_find(-1),

            Message::FindSubmit => {
                if self.modifiers.shift() {
                    self.step_find(-1)
                } else {
                    self.step_find(1)
                }
            }

            // Files are identified by path, not list position, through the
            // whole check-read-apply chain: a file closed or reordered in
            // the meantime must not receive another file's content.
            Message::WatchTick => {
                let tasks: Vec<Task<Message>> = self
                    .files
                    .iter()
                    .filter_map(|file| {
                        let last = file.last_modified?;
                        let path = file.path.clone();
                        Some(Task::perform(
                            async move {
                                let meta = tokio::fs::metadata(&path).await.ok()?;
                                let mtime = meta.modified().ok()?;
                                (mtime > last).then_some((path, mtime))
                            },
                            |changed| match changed {
                                Some((path, mtime)) => Message::FileChanged(path, mtime),
                                None => Message::NoOp,
                            },
                        ))
                    })
                    .collect();
                Task::batch(tasks)
            }

            Message::FileChanged(path, mtime) => Task::perform(
                async move {
                    let bytes = tokio::fs::read(&path).await.ok()?;
                    let (content, lossy) = decode(bytes);
                    Some((path, content, lossy, mtime))
                },
                |result| match result {
                    Some((path, content, lossy, mtime)) => {
                        Message::FileReloaded(path, content, lossy, mtime)
                    }
                    None => Message::NoOp,
                },
            ),

            Message::FileReloaded(path, content, _lossy, mtime) => {
                let Some(index) = self.files.iter().position(|file| file.path == path) else {
                    return Task::none();
                };
                let file = &mut self.files[index];
                // Images the document referenced may have changed on disk
                // too; read them again with the new content.
                for image in local_image_paths(&file.rendered_blocks) {
                    self.local_images.remove(&image);
                }
                let base_dir = file.path.parent().unwrap_or(Path::new("")).to_path_buf();
                file.editor_content = text_editor::Content::with_text(&content);
                file.source_spans = source_spans(&content);
                file.rendered_blocks = rendered_blocks(&content, &base_dir);
                file.rendered_text = selectable_text(&file.rendered_blocks);
                file.last_modified = Some(mtime);
                file.content = content;
                if index == self.active {
                    self.refresh_find();
                }
                self.load_local_images();
                self.fetch_remote_images()
            }

            Message::RemoteImageLoaded(url, bytes) => {
                let loaded = match bytes {
                    Some(bytes) if looks_like_svg(&bytes) => match svg_dimensions(&bytes) {
                        Some((width, height)) => RemoteImage::Vector {
                            handle: svg::Handle::from_memory(bytes),
                            width,
                            height,
                        },
                        None => RemoteImage::Failed,
                    },
                    Some(bytes) if raster_dimensions(&bytes).is_some() => {
                        RemoteImage::Raster(image::Handle::from_bytes(bytes))
                    }
                    Some(_) => RemoteImage::Failed,
                    None => RemoteImage::Failed,
                };
                self.remote_images.insert(url, loaded);
                self.remote_in_flight = self.remote_in_flight.saturating_sub(1);
                self.start_remote_downloads()
            }

            Message::WindowOpened(id, width, height) => {
                // winit sets up its own minimal menu before the window
                // opens; ours replaces it.
                #[cfg(target_os = "macos")]
                crate::native::macos::install_menu_bar();
                #[cfg(target_os = "macos")]
                crate::native::macos::place_window_buttons(crate::app::TOOLBAR_HEIGHT.into());
                self.update(Message::WindowResized(id, width, height))
            }

            Message::WindowResized(id, width, height) => {
                self.window_width = width;
                self.window_height = height;
                // AppKit puts the window buttons back on every resize.
                #[cfg(target_os = "macos")]
                crate::native::macos::place_window_buttons(crate::app::TOOLBAR_HEIGHT.into());
                // Whether this size is worth remembering depends on the
                // window's mode, which only the window can say.
                window::mode(id).map(move |mode| Message::WindowModeReported(mode, width, height))
            }

            Message::WindowModeReported(mode, width, height) => {
                self.fullscreen = mode == window::Mode::Fullscreen;
                #[cfg(target_os = "macos")]
                if !self.fullscreen {
                    crate::native::macos::place_window_buttons(crate::app::TOOLBAR_HEIGHT.into());
                }
                if mode == window::Mode::Windowed {
                    self.window_size = Some((width, height));
                }
                Task::none()
            }

            Message::CloseRequested => {
                // The window size is only worth writing once, on the way out.
                self.persist_session();
                window::latest().and_then(window::close)
            }

            Message::UpdateCheckTick | Message::CheckForUpdates => {
                // A background check leaves an open panel alone, and does
                // not cancel the answer a manual check is waiting for.
                if matches!(message, Message::CheckForUpdates) {
                    self.manual_update_check = true;
                    self.popover = None;
                }
                self.update_status = UpdateStatus::Checking;
                Task::perform(
                    crate::updates::check_for_updates(),
                    Message::UpdateCheckCompleted,
                )
            }

            Message::UpdateCheckCompleted(outcome) => {
                match outcome {
                    UpdateCheckOutcome::Available(info) => {
                        self.update_status = UpdateStatus::Available;
                        self.update_notice = Some(info);
                    }
                    UpdateCheckOutcome::UpToDate => {
                        self.update_status = UpdateStatus::UpToDate;
                        self.update_notice = None;
                    }
                    // A failed check keeps any update already known instead
                    // of downgrading it to an error.
                    UpdateCheckOutcome::Failed => {
                        self.update_status = if self.update_notice.is_some() {
                            UpdateStatus::Available
                        } else {
                            UpdateStatus::Failed
                        };
                    }
                }
                // A check the user asked for always says how it went.
                if std::mem::take(&mut self.manual_update_check) {
                    let report = match (self.update_status, &self.update_notice) {
                        (UpdateStatus::Available, Some(notice)) => {
                            // Show the banner again, even for a version
                            // dismissed before.
                            self.settings.dismissed_update = None;
                            self.save_settings();
                            format!("Readfence {} is available", notice.version)
                        }
                        (UpdateStatus::UpToDate, _) => "Readfence is up to date".to_string(),
                        _ => "Couldn't check for updates; try again later".to_string(),
                    };
                    let tone = if self.update_status == UpdateStatus::Failed {
                        NoticeTone::Error
                    } else {
                        NoticeTone::Info
                    };
                    return self.show_notice(report, tone);
                }
                Task::none()
            }

            Message::InstallUpdate => match &self.update_notice.clone() {
                Some(notice) if self.install_state != InstallState::Running => {
                    self.popover = None;
                    self.install_state = InstallState::Running;
                    Task::perform(install_update(notice.clone()), Message::InstallCompleted)
                }
                _ => Task::none(),
            },

            Message::InstallCompleted(result) => {
                self.install_state = match result {
                    Ok(exe) => InstallState::Done(exe),
                    Err(error) => InstallState::Failed(error),
                };
                Task::none()
            }

            Message::RestartApp => {
                // The executable on disk is already the new release. The
                // session is saved first and the new process starts without
                // arguments, so it restores the documents and the active one.
                let InstallState::Done(exe) = &self.install_state else {
                    return Task::none();
                };
                self.persist_session();
                // On macOS the update is a whole app bundle; `open -n`
                // starts a fresh instance of it while this one closes.
                let mut relaunch = if exe.extension().is_some_and(|extension| extension == "app") {
                    let mut command = std::process::Command::new("/usr/bin/open");
                    command.arg("-n").arg(exe);
                    command
                } else {
                    std::process::Command::new(exe)
                };
                match relaunch.spawn() {
                    Ok(_) => window::latest().and_then(window::close),
                    Err(error) => {
                        self.install_state =
                            InstallState::Failed(format!("couldn't relaunch: {error}"));
                        Task::none()
                    }
                }
            }

            Message::OpenUpdatePage => {
                if let Some(notice) = &self.update_notice {
                    let _ = open::that_detached(&notice.url);
                }
                Task::none()
            }

            Message::OpenRepoPage => {
                let _ = open::that_detached(crate::updates::REPO_URL);
                Task::none()
            }

            Message::DismissUpdate => {
                // Keep the notice so the updates menu can still offer it;
                // only the banner goes quiet for this version.
                self.settings.dismissed_update = self
                    .update_notice
                    .as_ref()
                    .map(|notice| notice.version.clone());
                self.save_settings();
                Task::none()
            }

            Message::NoOp => Task::none(),
        }
    }

    /// Adds documents that are not open yet, keeping their order. Returns
    /// the position of the last requested document, whether it was just
    /// added or already open, so it can be brought forward.
    pub(crate) fn add_files(&mut self, files: Vec<LoadedFile>) -> Option<usize> {
        self.remember_recent(files.iter().map(|file| file.path.clone()));
        let mut last = None;
        for file in files {
            if let Some(index) = self.files.iter().position(|open| open.path == file.path) {
                last = Some(index);
                continue;
            }
            let LoadedFile {
                path,
                content,
                modified,
                ..
            } = file;
            let editor_content = text_editor::Content::with_text(&content);
            let source_spans = source_spans(&content);
            let base_dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
            let rendered_blocks = rendered_blocks(&content, &base_dir);
            let rendered_text = selectable_text(&rendered_blocks);
            self.files.push(OpenFile {
                path,
                content,
                editor_content,
                rendered_text,
                rendered_blocks,
                source_spans,
                last_modified: modified,
            });
            last = Some(self.files.len() - 1);
        }
        last
    }

    /// Tells the user about paths that did not open, or about text that had
    /// to be repaired, after a load.
    fn report_load(&mut self, outcome: &LoadOutcome) -> Task<Message> {
        if let Some(summary) = skipped_summary(&outcome.skipped) {
            return self.show_notice(summary, NoticeTone::Error);
        }
        match outcome.files.iter().find(|file| file.lossy) {
            Some(file) => {
                let name = file
                    .path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.show_notice(
                    format!("{name} isn't valid UTF-8; some characters were replaced"),
                    NoticeTone::Info,
                )
            }
            None => Task::none(),
        }
    }

    /// Shows a message in the status bar for a few seconds.
    fn show_notice(&mut self, text: impl Into<String>, tone: NoticeTone) -> Task<Message> {
        self.notice = Some(Notice {
            text: text.into(),
            tone,
        });
        self.notice_serial += 1;
        let serial = self.notice_serial;
        let duration = match tone {
            NoticeTone::Info => INFO_NOTICE_DURATION,
            NoticeTone::Error => ERROR_NOTICE_DURATION,
        };
        Task::perform(tokio::time::sleep(duration), move |_| {
            Message::ClearNotice(serial)
        })
    }

    fn set_view_mode(&mut self, mode: ViewMode) -> Task<Message> {
        if self.view_mode == mode {
            return Task::none();
        }
        // The source line being read, from the view being left.
        let line = self.reading_line();
        self.view_mode = mode;
        self.refresh_find();
        self.persist_session();
        if self.find.current_match().is_some() {
            return self.jump_to_current_match();
        }
        // The other view opens at the same place.
        let Some(line) = line else {
            return Task::none();
        };
        match mode {
            ViewMode::Source => self.scroll_source_to_line(line, 0.0),
            ViewMode::Rendered => {
                let block = self.files.get(self.active).and_then(|file| {
                    file.rendered_blocks
                        .iter()
                        .rposition(|block| block.source_line <= line)
                });
                match block {
                    Some(block) if block > 0 => scroll_to_block(block, 0.0),
                    _ => Task::none(),
                }
            }
        }
    }

    /// The source line at the top of the view, in either mode.
    fn reading_line(&self) -> Option<usize> {
        let file = self.files.get(self.active)?;
        match self.view_mode {
            ViewMode::Source => Some(self.source_layout_for(file).line_at(self.source_offset)),
            ViewMode::Rendered => {
                let (key, tops) = self.block_tops.as_ref()?;
                if *key != self.layout_key() {
                    return None;
                }
                let block = tops
                    .iter()
                    .rposition(|top| *top <= self.scroll_offset + 1.0)
                    .unwrap_or(0);
                file.rendered_blocks
                    .get(block)
                    .map(|block| block.source_line)
            }
        }
    }

    /// Scrolls the source view so `line` is near the top, `lead` points
    /// below it.
    fn scroll_source_to_line(&mut self, line: usize, lead: f32) -> Task<Message> {
        let Some(file) = self.files.get(self.active) else {
            return Task::none();
        };
        let top = self.source_layout_for(file).line_top(line);
        operation::scroll_to(
            SOURCE_SCROLL_ID,
            AbsoluteOffset::<Option<f32>> {
                x: None,
                y: Some((top - lead).max(0.0)),
            },
        )
    }

    /// Works out which section is being read from the scroll position.
    fn update_current_heading(&mut self) {
        let Some(file) = self.files.get(self.active) else {
            self.current_heading = None;
            return;
        };
        let headings = file
            .rendered_blocks
            .iter()
            .enumerate()
            .filter(|(_, block)| matches!(block.kind, RenderedBlockKind::Heading(_)));
        let first = headings.clone().next().map(|(index, _)| index);
        // A heading counts as current a little before it reaches the top,
        // so jumping to it (which leaves a margin) selects it.
        self.current_heading = match self.view_mode {
            ViewMode::Rendered => {
                let Some((_, tops)) = &self.block_tops else {
                    return;
                };
                let line = self.scroll_offset + JUMP_MARGIN + 16.0;
                headings
                    .filter(|(index, _)| tops.get(*index).is_some_and(|top| *top <= line))
                    .last()
                    .map(|(index, _)| index)
                    .or(first)
            }
            ViewMode::Source => {
                let layout = self.source_layout_for(file);
                let line = layout.line_at(self.source_offset + layout.line_height);
                headings
                    .filter(|(_, block)| block.source_line <= line)
                    .last()
                    .map(|(index, _)| index)
                    .or(first)
            }
        };
    }

    /// The documents the switcher lists for its filter: open ones (by
    /// index) and recent ones that aren't open.
    pub fn switcher_matches(&self) -> (Vec<usize>, Vec<PathBuf>) {
        let query = self.switcher_query.trim().to_lowercase();
        let matches =
            |path: &Path| query.is_empty() || display_name(path).to_lowercase().contains(&query);
        let open = self
            .files
            .iter()
            .enumerate()
            .filter(|(_, file)| matches(&file.path))
            .map(|(index, _)| index)
            .collect();
        let recent = self
            .recent
            .iter()
            .filter(|path| !self.files.iter().any(|file| &file.path == *path))
            .filter(|path| matches(path))
            .take(6)
            .cloned()
            .collect();
        (open, recent)
    }

    /// Acts on a clicked link after checking where it leads; see
    /// [`links::classify`] for the rules.
    fn follow_link(&mut self, href: &str) -> Task<Message> {
        let doc_dir = self
            .files
            .get(self.active)
            .and_then(|file| file.path.parent())
            .map(Path::to_path_buf)
            .unwrap_or_default();

        match links::classify(href, &doc_dir) {
            LinkTarget::Web(url) => match open::that_detached(&url) {
                Ok(()) => Task::none(),
                Err(error) => self.show_notice(
                    format!("Couldn't open the link: {error}"),
                    NoticeTone::Error,
                ),
            },
            LinkTarget::Anchor(anchor) => self.jump_to_anchor(&anchor),
            LinkTarget::Document { path, anchor } => self.open_document_link(path, anchor),
            LinkTarget::LocalFile(path) => {
                let name = display_name(&path);
                if !path.exists() {
                    return self.show_notice(format!("Couldn't find {name}"), NoticeTone::Error);
                }
                match links::reveal_in_file_manager(&path) {
                    Ok(()) => self.show_notice(
                        format!("Showing {name} in the file manager"),
                        NoticeTone::Info,
                    ),
                    Err(error) => self
                        .show_notice(format!("Couldn't show {name}: {error}"), NoticeTone::Error),
                }
            }
            LinkTarget::Blocked(target) => {
                let target: String = target.chars().take(60).collect();
                self.show_notice(
                    format!("Didn't open \u{201c}{target}\u{201d}: only web, email, and file links are followed"),
                    NoticeTone::Error,
                )
            }
        }
    }

    /// Scrolls to the heading of the active document whose GitHub-style
    /// anchor is `anchor`.
    fn jump_to_anchor(&mut self, anchor: &str) -> Task<Message> {
        let block =
            self.files.get(self.active).and_then(|file| {
                let headings = file.rendered_blocks.iter().enumerate().filter_map(
                    |(index, block)| match block.kind {
                        RenderedBlockKind::Heading(_) => Some((index, block.text.as_str())),
                        _ => None,
                    },
                );
                links::heading_anchors(headings)
                    .into_iter()
                    .find(|(_, candidate)| candidate == anchor)
                    .map(|(index, _)| index)
                    // Footnotes and their references carry their own anchors.
                    .or_else(|| {
                        file.rendered_blocks
                            .iter()
                            .position(|block| block.anchors.iter().any(|a| a == anchor))
                    })
            });
        match block {
            Some(index) if self.view_mode == ViewMode::Rendered => scroll_to_block(index, 0.0),
            Some(index) => {
                let line = self
                    .files
                    .get(self.active)
                    .and_then(|file| file.rendered_blocks.get(index))
                    .map_or(0, |block| block.source_line);
                self.scroll_source_to_line(line, 0.0)
            }
            None => self.show_notice(
                format!("No section \u{201c}#{anchor}\u{201d} in this document"),
                NoticeTone::Error,
            ),
        }
    }

    /// Opens a linked Markdown file in Readfence (or switches to it when it
    /// is already open), then jumps to `anchor` if the link named one.
    fn open_document_link(&mut self, path: PathBuf, anchor: Option<String>) -> Task<Message> {
        let Ok(canonical) = std::fs::canonicalize(&path) else {
            return self.show_notice(
                format!("Couldn't find {}", display_name(&path)),
                NoticeTone::Error,
            );
        };
        if let Some(index) = self.files.iter().position(|file| file.path == canonical) {
            self.active = index;
            let changed = self.document_changed();
            let jump = match anchor {
                Some(anchor) => self.jump_to_anchor(&anchor),
                None => scroll_to_block(0, 0.0),
            };
            return Task::batch([changed, jump]);
        }
        self.pending_anchor = anchor.map(|anchor| (canonical, anchor));
        Task::perform(load_paths(vec![path]), Message::FilesLoaded)
    }

    /// The jump a link like `other.md#install` asked for, once `other.md`
    /// is the active document.
    fn take_pending_anchor(&mut self) -> Task<Message> {
        let Some((path, anchor)) = self.pending_anchor.take() else {
            return Task::none();
        };
        if self
            .files
            .get(self.active)
            .is_some_and(|file| file.path == path)
        {
            self.jump_to_anchor(&anchor)
        } else {
            Task::none()
        }
    }

    /// Everything that follows a change of the open or active documents.
    fn document_changed(&mut self) -> Task<Message> {
        self.copied_block = None;
        self.block_tops = None;
        self.scroll_offset = 0.0;
        self.source_offset = 0.0;
        self.scroll_fraction = 0.0;
        self.current_heading = None;
        self.update_current_heading();
        self.refresh_find();
        self.persist_session();
        self.load_local_images();
        self.fetch_remote_images()
    }

    /// Reads every local image the open documents reference that is not
    /// cached yet.
    fn load_local_images(&mut self) {
        let paths: Vec<PathBuf> = self
            .files
            .iter()
            .flat_map(|file| local_image_paths(&file.rendered_blocks))
            .collect();
        for path in paths {
            self.local_images
                .entry(path)
                .or_insert_with_key(|path| LocalImage::load(path));
        }
    }

    fn set_font_size(&mut self, size: f32) -> Task<Message> {
        self.font_size = size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        self.persist_session();
        Task::none()
    }

    /// Recomputes the find hits for the active document in the current
    /// view, keeping the selected hit in range.
    fn refresh_find(&mut self) {
        let Some(file) = self.files.get(self.active) else {
            self.find.matches.clear();
            self.find.current = 0;
            return;
        };
        if !self.find.open || self.find.query.is_empty() {
            self.find.matches.clear();
            self.find.current = 0;
            return;
        }
        self.find.matches = match self.view_mode {
            ViewMode::Rendered => find::rendered_matches(&file.rendered_blocks, &self.find.query),
            ViewMode::Source => find::source_matches(&file.content, &self.find.query),
        };
        self.find.current = if self.find.matches.is_empty() {
            0
        } else {
            self.find.current.min(self.find.matches.len() - 1)
        };
    }

    fn close_find(&mut self) {
        self.find.open = false;
        self.find.matches.clear();
        self.find.current = 0;
    }

    /// Moves to the next (`1`) or previous (`-1`) hit, wrapping around.
    fn step_find(&mut self, direction: i32) -> Task<Message> {
        let count = self.find.matches.len();
        if count == 0 {
            return Task::none();
        }
        self.find.current = if direction < 0 {
            (self.find.current + count - 1) % count
        } else {
            (self.find.current + 1) % count
        };
        self.jump_to_current_match()
    }

    /// Brings the selected find hit into view: in the rendered view by
    /// scrolling to its block, in the source view by moving the editor's
    /// cursor there, which the editor keeps visible.
    fn jump_to_current_match(&mut self) -> Task<Message> {
        let Some(hit) = self.find.current_match().cloned() else {
            return Task::none();
        };
        let Some(file) = self.files.get_mut(self.active) else {
            return Task::none();
        };

        match self.view_mode {
            ViewMode::Rendered => {
                // Park the cursor on the hit so a following Ctrl+C copies it.
                if hit.cell.is_none()
                    && let Some(block) = file.rendered_blocks.get_mut(hit.block)
                {
                    block.content.move_to(cursor_for(&block.text, &hit));
                }
                // In a code block the hit's own line is brought up, since
                // a long block may run past the bottom of the window.
                let lead = match file.rendered_blocks.get(hit.block) {
                    Some(block) if matches!(block.kind, RenderedBlockKind::Code { .. }) => {
                        let line = block.text[..hit.range.start.min(block.text.len())]
                            .matches('\n')
                            .count() as f32;
                        let line_height = self.font_size * 0.85 * 1.5;
                        (line * line_height - self.window_height * 0.3).max(0.0)
                    }
                    _ => 0.0,
                };
                self.clear_rendered_selections(Some(hit.block));
                scroll_to_block(hit.block, lead)
            }
            ViewMode::Source => {
                file.editor_content.move_to(cursor_for(&file.content, &hit));
                let (line, _) = line_column(&file.content, hit.range.start);
                // A third of the way down, with context above it.
                let lead = self.window_height * 0.3;
                self.scroll_source_to_line(line, lead)
            }
        }
    }

    /// Drops the selection of every rendered block except `keep`.
    fn clear_rendered_selections(&mut self, keep: Option<usize>) {
        if let Some(file) = self.files.get_mut(self.active) {
            for (index, block) in file.rendered_blocks.iter_mut().enumerate() {
                if Some(index) == keep || block.content.selection().is_none() {
                    continue;
                }
                let position = block.content.cursor().position;
                block.content.move_to(Cursor {
                    position,
                    selection: None,
                });
            }
        }
    }

    /// The selected text across the rendered blocks, joined the way the
    /// document reads: list items on consecutive lines, blank lines
    /// between other blocks.
    fn rendered_selection_text(&self) -> String {
        let Some(file) = self.files.get(self.active) else {
            return String::new();
        };
        let mut text = String::new();
        let mut previous: Option<&RenderedBlockKind> = None;
        for block in &file.rendered_blocks {
            let Some(selected) = block.content.selection() else {
                continue;
            };
            if selected.is_empty() {
                continue;
            }
            if let Some(previous) = previous {
                text.push_str(copy_gap(previous, &block.kind));
            }
            text.push_str(&block.copy_selection(&selected));
            previous = Some(&block.kind);
        }
        text
    }

    fn select_all_rendered(&mut self) -> Task<Message> {
        if let Some(file) = self.files.get_mut(self.active) {
            for block in &mut file.rendered_blocks {
                block.content.perform(text_editor::Action::SelectAll);
            }
        }
        // Editors only paint their selection while focused, so focus every
        // block editor; the find field keeps its own focus state.
        iced::advanced::widget::operate(FocusBlockEditors).discard()
    }

    /// Writes `text` to the clipboard and shows a short note in the status
    /// bar; empty text is ignored.
    fn copy_text(&mut self, text: String) -> Task<Message> {
        if text.is_empty() {
            return Task::none();
        }
        let notice = self.show_notice("Copied", NoticeTone::Info);
        Task::batch([clipboard::write(text), notice])
    }

    /// Queues a download for every remote image referenced by an open file
    /// that isn't loaded yet. Images that failed before get another try,
    /// since this runs whenever a document is opened or reloaded.
    fn fetch_remote_images(&mut self) -> Task<Message> {
        if !self.settings.load_remote_images {
            return Task::none();
        }
        let urls: Vec<String> = self
            .files
            .iter()
            .flat_map(|file| file.rendered_blocks.iter())
            .filter_map(|block| match &block.kind {
                RenderedBlockKind::Image {
                    source: ImageSource::Remote(url),
                    ..
                } => Some(url.clone()),
                _ => None,
            })
            .collect();

        for url in urls {
            match self.remote_images.get(&url) {
                Some(RemoteImage::Failed) | None => {}
                Some(_) => continue,
            }
            self.remote_images.insert(url.clone(), RemoteImage::Loading);
            self.remote_queue.push_back(url);
        }
        self.start_remote_downloads()
    }

    /// Starts queued downloads while fewer than the limit are running.
    fn start_remote_downloads(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        while self.remote_in_flight < MAX_REMOTE_DOWNLOADS {
            let Some(url) = self.remote_queue.pop_front() else {
                break;
            };
            self.remote_in_flight += 1;
            let fetch_url = url.clone();
            tasks.push(Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || fetch_image_bytes(&fetch_url))
                        .await
                        .ok()
                        .flatten()
                },
                move |bytes| Message::RemoteImageLoaded(url.clone(), bytes),
            ));
        }
        Task::batch(tasks)
    }
}

/// The active document after closing the one at `closed`, given how many
/// remain: the same document stays active when it is still open, otherwise
/// the one that took the closed document's place.
pub(crate) fn index_after_close(active: usize, closed: usize, remaining: usize) -> usize {
    if remaining == 0 {
        return 0;
    }
    let active = if closed < active { active - 1 } else { active };
    active.min(remaining - 1)
}

/// Paths of the local images a document references.
fn local_image_paths(blocks: &[crate::markdown_text::RenderedBlock]) -> Vec<PathBuf> {
    blocks
        .iter()
        .filter_map(|block| match &block.kind {
            RenderedBlockKind::Image {
                source: ImageSource::Local(path),
                ..
            } => Some(path.clone()),
            _ => None,
        })
        .collect()
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// An editor cursor spanning a find hit in `text`.
fn cursor_for(text: &str, hit: &FindMatch) -> Cursor {
    let (line, column) = line_column(text, hit.range.start);
    let (end_line, end_column) = line_column(text, hit.range.end);
    Cursor {
        position: Position { line, column },
        selection: Some(Position {
            line: end_line,
            column: end_column,
        }),
    }
}

/// Scrolls the rendered document so the block, or the point `lead` below
/// its top, sits just below the top of the view. The block's position is
/// only known to the widget tree, so it is looked up with an operation and
/// the scroll follows from the result.
fn scroll_to_block(index: usize, lead: f32) -> Task<Message> {
    iced::advanced::widget::operate(LocateBlock::new(index)).then(move |top| {
        operation::scroll_to(
            DOCUMENT_SCROLL_ID,
            AbsoluteOffset::<Option<f32>> {
                x: None,
                y: Some((top + lead - JUMP_MARGIN).max(0.0)),
            },
        )
    })
}

/// Focuses every text widget in the rendered view except the find field,
/// so a select-all shows up in every block.
struct FocusBlockEditors;

impl Operation for FocusBlockEditors {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if id != Some(&FIND_INPUT_ID) {
            state.focus();
        }
    }
}

fn fetch_image_bytes(url: &str) -> Option<Vec<u8>> {
    let response = ureq::get(url)
        .timeout(std::time::Duration::from_secs(20))
        .call()
        .ok()?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(
        &mut std::io::Read::take(response.into_reader(), 32 * 1024 * 1024),
        &mut bytes,
    )
    .ok()?;
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::index_after_close;
    use crate::app::App;
    use crate::files::LoadedFile;
    use std::path::PathBuf;

    fn loaded(name: &str) -> LoadedFile {
        LoadedFile {
            path: PathBuf::from(format!("/docs/{name}")),
            content: format!("# {name}"),
            modified: None,
            lossy: false,
        }
    }

    #[test]
    fn closing_keeps_the_same_document_active() {
        // A B C D with C active; closing A keeps C (now at 1).
        assert_eq!(index_after_close(2, 0, 3), 1);
        // Closing a later document leaves the index alone.
        assert_eq!(index_after_close(1, 3, 3), 1);
        // Closing the active one selects its successor, or the new last.
        assert_eq!(index_after_close(1, 1, 3), 1);
        assert_eq!(index_after_close(3, 3, 3), 2);
        assert_eq!(index_after_close(0, 0, 0), 0);
    }

    #[test]
    fn reopening_an_open_document_activates_it() {
        let mut app = App::default();
        assert_eq!(app.add_files(vec![loaded("a.md"), loaded("b.md")]), Some(1));
        assert_eq!(app.add_files(vec![loaded("a.md")]), Some(0));
        assert_eq!(app.files.len(), 2);
        assert_eq!(app.add_files(Vec::new()), None);
    }
}
