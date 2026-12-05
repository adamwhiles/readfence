use crate::app::{Popover, SettingsSection, ViewMode};
use crate::default_app;
use crate::files::LoadOutcome;
use iced::widget::scrollable::Viewport;
use iced::{Point, Theme, keyboard, theme, widget::text_editor, window};
use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Debug, Clone)]
pub enum Message {
    OpenDialog,
    /// Shift+Cmd/Ctrl+O: pick a folder and open its Markdown documents.
    OpenFolderDialog,
    /// Opens or closes a toolbar panel.
    TogglePopover(Popover),
    ClosePopover,
    SwitcherQueryChanged(String),
    /// Enter in the switcher's filter: open the first match.
    SwitcherSubmit,
    /// Reopen a document from the recent list.
    OpenRecent(PathBuf),
    SetThemeMode(crate::settings::ThemeMode),
    /// Settings: the theme for one tone, leaving the mode alone.
    SetToneTheme(Theme),
    SystemThemeChanged(theme::Mode),
    /// The active document as plain text, as Markdown, or its path.
    CopyPlainText,
    CopyMarkdownSource,
    CopyFilePath,
    RevealFile,
    OpenInEditor,
    /// The rendered document or the source view scrolled.
    DocumentScrolled(Viewport),
    SourceScrolled(Viewport),
    /// Every rendered block's top, measured under a layout key.
    BlockTops(u64, Vec<f32>),
    /// Dragging the sidebar's edge: started, at this window x, finished.
    SidebarDragStarted,
    SidebarDragged(f32),
    SidebarDragEnded,
    /// macOS: the toolbar is the title bar, so it moves and zooms the window.
    DragWindow,
    ToggleMaximize,
    FileDropped(PathBuf),
    /// Documents the operating system asked us to open (Finder, `open -a`).
    OpenPaths(Vec<PathBuf>),
    /// A second launch handed over its files (possibly none: "come forward").
    InstanceRequest(Vec<PathBuf>),

    OpenSettings,
    /// Opens Settings at a particular section.
    OpenSettingsAt(SettingsSection),
    CloseSettings,
    ShowSettingsSection(SettingsSection),
    SetRestoreSession(bool),
    SetSingleInstance(bool),
    SetLoadRemoteImages(bool),
    SetCheckForUpdates(bool),
    SetReadingWidth(crate::settings::ReadingWidth),
    /// Files are being dragged over the window, or no longer are.
    FilesHovered,
    FilesHoveredLeft,
    /// The pointer entered (`true`) or left a sidebar file row.
    HoverFile(usize, bool),

    /// Re-read whether Readfence is the default Markdown viewer.
    CheckDefaultStatus,
    DefaultStatusChecked(default_app::Status),
    MakeDefault,
    MakeDefaultFinished(Result<default_app::Outcome, String>),
    UndoMakeDefault,
    UndoMakeDefaultFinished(Result<(), String>),
    ShowDefaultPrompt,
    /// "Not now" or closing the prompt; it never comes back.
    DismissDefaultPrompt,
    /// Closes the prompt after its success message has been shown.
    DefaultPromptTimeout(u64),
    FilesLoaded(LoadOutcome),
    /// The documents from the last session, plus the one that was active.
    SessionRestored(LoadOutcome, Option<PathBuf>),
    SelectFile(usize),
    CloseFile(usize),
    /// Ctrl/Cmd+W: close the document being read.
    CloseActiveFile,
    ToggleSidebar,
    SetViewMode(ViewMode),
    /// Ctrl/Cmd+U: switch between the rendered and source views.
    ToggleViewMode,
    IncreaseFontSize,
    DecreaseFontSize,
    /// Wheel-driven zoom: positive steps enlarge, negative shrink.
    Zoom(i32),
    ResetFontSize,
    ThemeChanged(Theme),
    ToggleFullscreen,
    ModifiersChanged(keyboard::Modifiers),
    EditorAction(text_editor::Action),
    RenderedBlockAction(usize, text_editor::Action),
    RenderedCrossBlockSelection {
        anchor: usize,
        target: usize,
        point: Point,
    },
    /// The mouse went down on a rendered block; other blocks drop their
    /// selection.
    RenderedBlockPressed(usize),
    RenderedBlockClicked(usize),
    CopyRenderedSelection,
    SelectAllRendered,
    /// Ctrl+C pressed while no text widget had focus.
    CopyShortcut,
    /// Ctrl+A pressed while no text widget had focus.
    SelectAllShortcut,
    /// The Copy button of the code block with this index.
    CopyCode(usize),
    /// Ends a code block's "Copied" confirmation, unless a newer one began.
    CopiedTimeout(u64),
    ClearNotice(u64),
    /// A link in a table cell was clicked; the target is checked before
    /// anything is opened.
    OpenLink(String),
    /// Scroll the rendered document so the block with this index is at the
    /// top of the view.
    JumpToBlock(usize),
    OpenFind,
    CloseFind,
    /// Escape: closes a toolbar panel, the find bar or Settings.
    Escape,
    FindQueryChanged(String),
    FindNext,
    FindPrevious,
    /// Enter in the find field: next match, or previous with Shift held.
    FindSubmit,
    FileChanged(PathBuf, SystemTime),
    FileReloaded(PathBuf, String, bool, SystemTime),
    WindowOpened(window::Id, f32, f32),
    WindowResized(window::Id, f32, f32),
    /// The window's mode after a resize, with the size it reported; the
    /// size is only remembered for a normal window.
    WindowModeReported(window::Mode, f32, f32),
    CloseRequested,
    RemoteImageLoaded(String, Option<Vec<u8>>),
    UpdateCheckTick,
    UpdateCheckCompleted(crate::updates::UpdateCheckOutcome),
    CheckForUpdates,
    InstallUpdate,
    InstallCompleted(Result<PathBuf, String>),
    RestartApp,
    OpenUpdatePage,
    OpenRepoPage,
    DismissUpdate,
    NoOp,
    WatchTick,
}
