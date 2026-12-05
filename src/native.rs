//! Requests that reach the app from the operating system rather than from
//! the window: documents opened from Finder ("Open With", double-click,
//! `open -a Readfence file.md`) and native menu bar commands.
//!
//! The platform code runs on the main thread outside iced and may fire
//! before the app has started, so requests go through a small queue that
//! the [`events`] subscription drains once it is running.

use crate::app::ViewMode;
use crate::messages::Message;
use iced::Subscription;
use iced::futures::channel::mpsc;
use std::path::PathBuf;
use std::sync::Mutex;

#[cfg(target_os = "macos")]
pub mod macos;

struct Hub {
    queued: Vec<Message>,
    sender: Option<mpsc::UnboundedSender<Message>>,
}

static HUB: Mutex<Hub> = Mutex::new(Hub {
    queued: Vec::new(),
    sender: None,
});

/// Hands a message to the app, or keeps it until the app is listening.
pub fn emit(message: Message) {
    let mut hub = HUB.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let message = match &hub.sender {
        Some(sender) => match sender.unbounded_send(message) {
            Ok(()) => return,
            Err(error) => error.into_inner(),
        },
        None => message,
    };
    hub.queued.push(message);
}

/// Documents the operating system asked us to open.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn open_paths(paths: Vec<PathBuf>) {
    if !paths.is_empty() {
        emit(Message::OpenPaths(paths));
    }
}

/// Everything [`emit`] receives, as app messages.
pub fn events() -> Subscription<Message> {
    Subscription::run(listen)
}

fn listen() -> mpsc::UnboundedReceiver<Message> {
    let (sender, receiver) = mpsc::unbounded();
    let mut hub = HUB.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    for message in hub.queued.drain(..) {
        let _ = sender.unbounded_send(message);
    }
    hub.sender = Some(sender);
    receiver
}

/// Menu bar commands that map onto the app's own messages. Items that
/// AppKit handles by itself (Hide, Minimize, Full Screen, …) are not here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum MenuCommand {
    CheckForUpdates,
    Settings,
    Quit,
    Open,
    OpenFolder,
    Close,
    Copy,
    SelectAll,
    Find,
    FindNext,
    FindPrevious,
    ShowRendered,
    ShowSource,
    ToggleView,
    ToggleSidebar,
    ActualSize,
    ZoomIn,
    ZoomOut,
    Help,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
impl MenuCommand {
    pub const ALL: [MenuCommand; 19] = [
        Self::CheckForUpdates,
        Self::Settings,
        Self::Quit,
        Self::Open,
        Self::OpenFolder,
        Self::Close,
        Self::Copy,
        Self::SelectAll,
        Self::Find,
        Self::FindNext,
        Self::FindPrevious,
        Self::ShowRendered,
        Self::ShowSource,
        Self::ToggleView,
        Self::ToggleSidebar,
        Self::ActualSize,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::Help,
    ];

    /// The menu item tag that identifies this command (never 0, which is
    /// every item's default tag).
    pub fn tag(self) -> isize {
        Self::ALL
            .iter()
            .position(|command| *command == self)
            .map_or(0, |index| index as isize + 1)
    }

    pub fn from_tag(tag: isize) -> Option<Self> {
        let index = usize::try_from(tag.checked_sub(1)?).ok()?;
        Self::ALL.get(index).copied()
    }

    pub fn message(self) -> Message {
        match self {
            Self::CheckForUpdates => Message::CheckForUpdates,
            Self::Settings => Message::OpenSettings,
            Self::Quit => Message::CloseRequested,
            Self::Open => Message::OpenDialog,
            Self::OpenFolder => Message::OpenFolderDialog,
            Self::Close => Message::CloseActiveFile,
            Self::Copy => Message::CopyShortcut,
            Self::SelectAll => Message::SelectAllShortcut,
            Self::Find => Message::OpenFind,
            Self::FindNext => Message::FindNext,
            Self::FindPrevious => Message::FindPrevious,
            Self::ShowRendered => Message::SetViewMode(ViewMode::Rendered),
            Self::ShowSource => Message::SetViewMode(ViewMode::Source),
            Self::ToggleView => Message::ToggleViewMode,
            Self::ToggleSidebar => Message::ToggleSidebar,
            Self::ActualSize => Message::ResetFontSize,
            Self::ZoomIn => Message::IncreaseFontSize,
            Self::ZoomOut => Message::DecreaseFontSize,
            Self::Help => Message::OpenRepoPage,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MenuCommand;

    #[test]
    fn macos_plist_matches_the_app() {
        let plist = include_str!("../packaging/macos/Info.plist");
        assert!(plist.contains(&format!("<string>{}</string>", crate::APP_ID)));
        assert!(plist.contains("<string>@VERSION@</string>"));

        let (_, extensions) = plist.split_once("public.filename-extension").unwrap();
        let (extensions, _) = extensions.split_once("</array>").unwrap();
        let declared: Vec<&str> = extensions
            .split("<string>")
            .skip(1)
            .filter_map(|item| item.split_once("</string>").map(|(ext, _)| ext))
            .collect();
        assert!(declared.contains(&"md"));
        for extension in declared {
            assert!(
                crate::files::DOCUMENT_EXTENSIONS.contains(&extension),
                "Info.plist declares .{extension}, which Readfence doesn't open"
            );
        }
    }

    #[test]
    fn menu_tags_round_trip() {
        for command in MenuCommand::ALL {
            assert_ne!(command.tag(), 0);
            assert_eq!(MenuCommand::from_tag(command.tag()), Some(command));
        }
        assert_eq!(MenuCommand::from_tag(0), None);
        assert_eq!(MenuCommand::from_tag(-3), None);
        assert_eq!(MenuCommand::from_tag(999), None);
    }
}
