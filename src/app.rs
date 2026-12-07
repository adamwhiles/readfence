use crate::default_app;
use crate::files::{file_watcher, load_paths};
use crate::find::FindState;
use crate::markdown_text::RenderedBlock;
use crate::messages::Message;
use crate::session::{self, Session};
use crate::settings::{self, PromptState, Settings, ThemeMode};
use crate::source_layout::SourceLayout;
use crate::updates::{InstallState, UpdateInfo, UpdateStatus, check_for_updates};
use iced::{
    Event, Subscription, Task, Theme, event,
    keyboard::{self, Key, key::Named},
    mouse,
    widget::{image, svg, text_editor},
    window,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::path::PathBuf;
use std::rc::Rc;

pub const DEFAULT_FONT_SIZE: f32 = 16.0;
pub const MIN_FONT_SIZE: f32 = 12.0;
pub const MAX_FONT_SIZE: f32 = 36.0;

/// Below this window width the sidebar starts hidden and the page margins
/// shrink, so the document keeps a usable column.
pub const NARROW_WIDTH: f32 = 720.0;
/// The docked sidebar's width, its limits when dragged, and the width of
/// the drawer it becomes in a narrow window.
pub const SIDEBAR_WIDTH: f32 = 240.0;
pub const SIDEBAR_MIN: f32 = 180.0;
pub const SIDEBAR_MAX: f32 = 360.0;
pub const DRAWER_WIDTH: f32 = 280.0;
/// The resize handle between the sidebar and the page.
pub const SIDEBAR_HANDLE: f32 = 5.0;

/// The toolbar's height. On macOS it is also the title bar.
pub const TOOLBAR_HEIGHT: f32 = 44.0;

/// How many recently opened documents are remembered.
const MAX_RECENT: usize = 10;

/// A panel that drops down from the toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Popover {
    /// Open and recent documents.
    Switcher,
    /// Text size, reading width and theme ("Aa").
    Appearance,
    /// Everything else ("⋯").
    More,
}

pub struct App {
    pub files: Vec<OpenFile>,
    pub active: usize,
    pub sidebar_visible: bool,
    pub view_mode: ViewMode,
    pub font_size: f32,
    pub theme: Theme,
    pub fullscreen: bool,
    pub window_width: f32,
    pub window_height: f32,
    /// The logical window size to remember: the last size the window
    /// reported, or, until it reports one, the size restored from the
    /// previous session.
    pub window_size: Option<(f32, f32)>,
    pub remote_images: HashMap<String, RemoteImage>,
    /// Newest release known to be ahead of this build; feeds the banner and
    /// the updates menu.
    pub update_notice: Option<UpdateInfo>,
    pub update_status: UpdateStatus,
    /// The running check was asked for, so its result is reported.
    pub manual_update_check: bool,
    pub install_state: InstallState,
    /// Keyboard modifiers as last reported, for shortcuts that arrive
    /// through widgets without modifier information (Enter in the find
    /// field).
    pub modifiers: keyboard::Modifiers,
    pub find: FindState,
    /// A short-lived status bar message: a copy confirmation, a file that
    /// could not be opened, a link that was refused.
    pub notice: Option<Notice>,
    /// Bumped per notice so a stale clear timer cannot erase a newer one.
    pub notice_serial: u64,
    /// Local images referenced by open documents, read once instead of on
    /// every redraw.
    pub local_images: HashMap<PathBuf, LocalImage>,
    /// A heading to jump to once the document it belongs to has opened,
    /// from a link like `other.md#install`.
    pub pending_anchor: Option<(PathBuf, String)>,
    /// A document arrived from the operating system since launch, so the
    /// restored session must not take over which document is active.
    pub opened_from_os: bool,
    pub settings: Settings,
    pub settings_open: bool,
    pub settings_section: SettingsSection,
    /// Whether Readfence opens Markdown files; `None` while checking.
    pub default_status: Option<default_app::Status>,
    pub default_action: DefaultAction,
    /// The one-time "make Readfence the default" card is showing.
    pub default_prompt_visible: bool,
    pub default_prompt_serial: u64,
    /// Remote images waiting for a download slot, and how many are
    /// downloading now (at most [`MAX_REMOTE_DOWNLOADS`]).
    pub remote_queue: std::collections::VecDeque<String>,
    pub remote_in_flight: usize,
    /// The code block whose Copy button shows "Copied", and the serial that
    /// lets a stale timer leave a newer confirmation alone.
    pub copied_block: Option<usize>,
    pub copied_serial: u64,
    /// Files are being dragged over the window.
    pub drop_hover: bool,
    /// The sidebar was opened while the window is narrow; it closes again
    /// when the window is narrow next time.
    pub sidebar_open_narrow: bool,
    /// The sidebar file row under the pointer, which shows its close button.
    pub hovered_file: Option<usize>,
    pub popover: Option<Popover>,
    /// The document switcher's filter.
    pub switcher_query: String,
    /// The docked sidebar's width, and whether its edge is being dragged.
    pub sidebar_width: f32,
    pub sidebar_resizing: bool,
    /// How far the rendered document and the source view are scrolled, and
    /// how far through the visible one the reader is (0 to 1).
    pub scroll_offset: f32,
    pub source_offset: f32,
    pub scroll_fraction: f32,
    /// The heading block of the section being read.
    pub current_heading: Option<usize>,
    /// Every rendered block's top, for the layout key it was measured at.
    pub block_tops: Option<(u64, Vec<f32>)>,
    /// The source view's wrapped line layout, made when drawing.
    pub source_layout: RefCell<Option<Rc<SourceLayout>>>,
    /// The system's appearance is dark.
    pub system_dark: bool,
    /// A theme forced for this run by `READFENCE_THEME`.
    pub forced_theme: Option<Theme>,
    /// Recently opened documents, newest first.
    pub recent: Vec<PathBuf>,
}

/// Remote images download a few at a time rather than all at once.
pub const MAX_REMOTE_DOWNLOADS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsSection {
    #[default]
    General,
    Appearance,
    Updates,
    Shortcuts,
    About,
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 5] = [
        Self::General,
        Self::Appearance,
        Self::Updates,
        Self::Shortcuts,
        Self::About,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Updates => "Updates",
            Self::Shortcuts => "Shortcuts",
            Self::About => "About",
        }
    }
}

/// Progress of the "make Readfence the default" action.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum DefaultAction {
    #[default]
    Idle,
    Working,
    /// Readfence became the default; `previous` is what Undo restores.
    Done {
        previous: Option<String>,
    },
    /// Windows: the Default Apps page is open for the user to finish.
    OpenedSystemSettings,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub tone: NoticeTone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeTone {
    Info,
    Error,
}

pub enum LocalImage {
    Raster(image::Handle),
    /// An SVG with its intrinsic size, when the file declares one.
    Vector {
        handle: svg::Handle,
        size: Option<(f32, f32)>,
    },
    /// Missing, or not an image Readfence can draw; shown as its alt text.
    Missing,
}

impl LocalImage {
    /// Reads the image at `path` once, so drawing never touches the disk.
    pub fn load(path: &Path) -> Self {
        let is_svg = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"));
        if is_svg {
            match std::fs::read(path) {
                Ok(bytes) => Self::Vector {
                    size: svg_dimensions(&bytes),
                    handle: svg::Handle::from_memory(bytes),
                },
                Err(_) => Self::Missing,
            }
        } else if path.is_file() && raster_dimensions_of_file(path).is_some() {
            Self::Raster(image::Handle::from_path(path))
        } else {
            Self::Missing
        }
    }
}

pub enum RemoteImage {
    Loading,
    Raster(image::Handle),
    Vector {
        handle: svg::Handle,
        width: f32,
        height: f32,
    },
    Failed,
}

/// The size of a raster image, read from its header only. `None` when the
/// file isn't an image in a format Readfence can draw (a text file named
/// `.png`, a video), so it gets a placeholder instead of an empty gap.
pub fn raster_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    ::image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}

fn raster_dimensions_of_file(path: &Path) -> Option<(u32, u32)> {
    ::image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}

pub fn looks_like_svg(bytes: &[u8]) -> bool {
    String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).contains("<svg")
}

/// Reads the intrinsic size from an SVG's root tag (`width`/`height`
/// attributes, falling back to the `viewBox`), so vector images can render
/// at their natural size.
pub fn svg_dimensions(bytes: &[u8]) -> Option<(f32, f32)> {
    let content = std::str::from_utf8(bytes).ok()?;
    let start = content.find("<svg")?;
    let end = content[start..].find('>')? + start;
    let tag = &content[start..end];

    if let (Some(width), Some(height)) = (svg_attr(tag, " width"), svg_attr(tag, " height")) {
        return Some((width, height));
    }

    let view_box = svg_attr_value(tag, " viewBox")?;
    let mut parts = view_box
        .split_whitespace()
        .filter_map(|value| value.parse::<f32>().ok())
        .skip(2);
    Some((parts.next()?, parts.next()?))
}

fn svg_attr_value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=\"");
    let start = tag.find(&key)? + key.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

fn svg_attr(tag: &str, name: &str) -> Option<f32> {
    svg_attr_value(tag, name)?
        .trim()
        .trim_end_matches("px")
        .parse()
        .ok()
}

pub struct OpenFile {
    pub path: PathBuf,
    pub content: String,
    pub editor_content: text_editor::Content,
    pub rendered_text: String,
    pub rendered_blocks: Vec<RenderedBlock>,
    /// Tinting for the source view.
    pub source_spans: Vec<crate::markdown_text::RenderedSpan>,
    pub last_modified: Option<std::time::SystemTime>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum ViewMode {
    #[default]
    Rendered,
    Source,
}

impl Default for App {
    fn default() -> Self {
        let window = window::Settings::default().size;
        Self {
            files: Vec::new(),
            active: 0,
            sidebar_visible: true,
            view_mode: ViewMode::default(),
            font_size: DEFAULT_FONT_SIZE,
            theme: Theme::Dark,
            fullscreen: false,
            window_width: window.width,
            window_height: window.height,
            window_size: None,
            remote_images: HashMap::new(),
            update_notice: None,
            update_status: UpdateStatus::Unknown,
            manual_update_check: false,
            install_state: InstallState::Idle,
            modifiers: keyboard::Modifiers::default(),
            find: FindState::default(),
            notice: None,
            notice_serial: 0,
            local_images: HashMap::new(),
            pending_anchor: None,
            opened_from_os: false,
            settings: Settings::default(),
            settings_open: false,
            settings_section: SettingsSection::default(),
            default_status: None,
            default_action: DefaultAction::default(),
            default_prompt_visible: false,
            default_prompt_serial: 0,
            remote_queue: std::collections::VecDeque::new(),
            remote_in_flight: 0,
            copied_block: None,
            copied_serial: 0,
            drop_hover: false,
            sidebar_open_narrow: false,
            hovered_file: None,
            popover: None,
            switcher_query: String::new(),
            sidebar_width: SIDEBAR_WIDTH,
            sidebar_resizing: false,
            scroll_offset: 0.0,
            source_offset: 0.0,
            scroll_fraction: 0.0,
            current_heading: None,
            block_tops: None,
            source_layout: RefCell::new(None),
            system_dark: true,
            forced_theme: None,
            recent: Vec::new(),
        }
    }
}

impl App {
    /// Themes curated to ones whose palettes hold up in the app: readable
    /// contrast between canvas, panel, and accent in both dark and light.
    pub fn available_themes() -> Vec<Theme> {
        vec![
            Theme::Light,
            Theme::Dark,
            Theme::Nightfly,
            Theme::Moonfly,
            Theme::Dracula,
            Theme::Nord,
            Theme::TokyoNight,
            Theme::TokyoNightStorm,
            Theme::CatppuccinMocha,
            Theme::CatppuccinLatte,
            Theme::GruvboxDark,
            Theme::SolarizedDark,
            Theme::KanagawaWave,
            Theme::Oxocarbon,
            Theme::Ferra,
        ]
    }

    /// The curated themes of one tone.
    pub fn themes_for(dark: bool) -> Vec<Theme> {
        Self::available_themes()
            .into_iter()
            .filter(|theme| theme.extended_palette().is_dark == dark)
            .collect()
    }

    /// Whether the dark theme applies.
    pub fn dark_mode(&self) -> bool {
        match self.settings.theme_mode {
            ThemeMode::System => self.system_dark,
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
        }
    }

    /// Sets `theme` from the mode, the system appearance and the theme
    /// chosen for each tone.
    pub fn apply_theme(&mut self) {
        if let Some(theme) = &self.forced_theme {
            self.theme = theme.clone();
            return;
        }
        let dark = self.dark_mode();
        let chosen = if dark {
            self.settings.dark_theme.as_deref()
        } else {
            self.settings.light_theme.as_deref()
        };
        self.theme = chosen
            .and_then(Self::theme_named)
            .filter(|theme| theme.extended_palette().is_dark == dark)
            .unwrap_or(if dark {
                Theme::Moonfly
            } else {
                Theme::CatppuccinLatte
            });
    }

    /// Remembers `theme` for its tone. Choosing a theme whose tone isn't
    /// showing switches to that tone.
    pub fn choose_theme(&mut self, theme: &Theme) {
        let dark = theme.extended_palette().is_dark;
        let name = Some(theme.to_string());
        if dark {
            self.settings.dark_theme = name;
        } else {
            self.settings.light_theme = name;
        }
        if dark != self.dark_mode() {
            self.settings.theme_mode = if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
        }
        self.forced_theme = None;
        self.apply_theme();
    }

    fn theme_named(name: &str) -> Option<Theme> {
        Self::available_themes()
            .into_iter()
            .find(|theme| theme.to_string().eq_ignore_ascii_case(name.trim()))
    }

    /// Writes the settings after a change.
    pub fn save_settings(&self) {
        settings::save(&self.settings);
    }

    pub fn is_narrow(&self) -> bool {
        self.window_width < NARROW_WIDTH
    }

    /// Whether the sidebar is on screen: narrow windows keep it closed
    /// unless it was opened there, as a drawer over the page.
    pub fn sidebar_shown(&self) -> bool {
        if self.is_narrow() {
            self.sidebar_open_narrow
        } else {
            self.sidebar_visible
        }
    }

    /// The sidebar sits beside the page (rather than over it).
    pub fn sidebar_docked(&self) -> bool {
        !self.is_narrow() && self.sidebar_visible
    }

    /// Room at the toolbar's left for the macOS window buttons, which sit in
    /// it.
    pub fn toolbar_inset(&self) -> f32 {
        if cfg!(target_os = "macos") && !self.fullscreen {
            70.0
        } else {
            0.0
        }
    }

    /// Identifies the rendered layout: block positions measured under one
    /// key are wrong under another.
    pub fn layout_key(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.active.hash(&mut hasher);
        if let Some(file) = self.files.get(self.active) {
            file.path.hash(&mut hasher);
            file.content.len().hash(&mut hasher);
        }
        self.font_size.to_bits().hash(&mut hasher);
        self.window_width.to_bits().hash(&mut hasher);
        self.sidebar_docked().hash(&mut hasher);
        self.sidebar_width.to_bits().hash(&mut hasher);
        self.settings
            .reading_width
            .ems()
            .map(f32::to_bits)
            .hash(&mut hasher);
        self.local_images.len().hash(&mut hasher);
        self.remote_images
            .values()
            .filter(|image| !matches!(image, RemoteImage::Loading))
            .count()
            .hash(&mut hasher);
        hasher.finish()
    }

    /// The source view's text size.
    pub fn source_size(&self) -> f32 {
        self.font_size * 0.9
    }

    /// The source view's gutter and text widths for `file`.
    pub fn source_widths(&self, file: &OpenFile) -> (f32, f32) {
        let lines = file.content.split('\n').count().max(1);
        let digits = lines.to_string().len().max(2) as f32;
        let gutter = digits * self.source_size() * 0.6 + 20.0;
        let text = (self.measure() - gutter).max(120.0);
        (gutter, text)
    }

    /// The wrapped line layout of the active document's source, measured
    /// once per text, width and size.
    pub fn source_layout_for(&self, file: &OpenFile) -> Rc<SourceLayout> {
        let (_, width) = self.source_widths(file);
        let size = self.source_size();
        let mut hasher = DefaultHasher::new();
        file.path.hash(&mut hasher);
        file.last_modified.hash(&mut hasher);
        let key = (
            file.content.len(),
            hasher.finish(),
            width.to_bits(),
            size.to_bits(),
        );
        let mut cache = self.source_layout.borrow_mut();
        if let Some(layout) = cache.as_ref().filter(|layout| layout.key == key) {
            return layout.clone();
        }
        let layout = Rc::new(SourceLayout::new(key, &file.content, width, size));
        *cache = Some(layout.clone());
        layout
    }

    /// Adds `paths` to the front of the recent documents.
    pub fn remember_recent(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        for path in paths {
            self.recent.retain(|recent| *recent != path);
            self.recent.insert(0, path);
        }
        self.recent.truncate(MAX_RECENT);
    }

    /// Horizontal page margin on each side of the text column.
    pub fn page_padding(&self) -> f32 {
        if self.is_narrow() { 20.0 } else { 40.0 }
    }

    /// The text column's width: the reading width, or less when the window
    /// leaves less room.
    pub fn measure(&self) -> f32 {
        let sidebar = if self.sidebar_docked() {
            self.sidebar_width + SIDEBAR_HANDLE
        } else {
            0.0
        };
        let available = (self.window_width - sidebar - 2.0 * self.page_padding()).max(240.0);
        match self.settings.reading_width.ems() {
            Some(ems) => (ems * self.font_size).min(available),
            None => available,
        }
    }

    /// Whether the one-time default-viewer prompt should appear.
    pub fn wants_default_prompt(&self) -> bool {
        self.settings.default_prompt == PromptState::Pending
            && matches!(
                self.default_status,
                Some(default_app::Status::NotDefault { .. })
            )
    }

    pub fn new() -> (Self, Task<Message>) {
        // READFENCE_THEME forces a theme for this run by its display name,
        // e.g. "Tokyo Night" (used by automated screenshots). Otherwise the
        // theme follows the mode and the theme chosen for each tone.
        let mut settings = settings::load();
        let forced_theme = std::env::var("READFENCE_THEME")
            .ok()
            .and_then(|name| Self::theme_named(&name));
        // Before 0.6 one theme was stored; it becomes the choice for its
        // tone, and that tone stays fixed so nothing changes on upgrade.
        if let Some(theme) = settings
            .legacy_theme
            .take()
            .as_deref()
            .and_then(Self::theme_named)
        {
            let dark = theme.extended_palette().is_dark;
            if dark {
                settings.dark_theme = Some(theme.to_string());
            } else {
                settings.light_theme = Some(theme.to_string());
            }
            settings.theme_mode = if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
            settings::save(&settings);
        }

        // Reading preferences carry over from the last session.
        let saved = session::load().unwrap_or_default();
        let check_updates = settings.check_for_updates;
        let restore = settings.restore_session;
        let mut app = Self {
            forced_theme,
            // A check starts right below; the menu reports it truthfully.
            update_status: if check_updates {
                UpdateStatus::Checking
            } else {
                UpdateStatus::Unknown
            },
            settings,
            font_size: saved
                .font_size
                .map(|size| size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE))
                .unwrap_or(DEFAULT_FONT_SIZE),
            sidebar_visible: saved.sidebar_visible.unwrap_or(true),
            view_mode: saved.view_mode.unwrap_or_default(),
            window_size: saved.window,
            sidebar_width: saved
                .sidebar_width
                .map(|width| width.clamp(SIDEBAR_MIN, SIDEBAR_MAX))
                .unwrap_or(SIDEBAR_WIDTH),
            recent: saved
                .recent
                .iter()
                .filter(|path| path.is_file())
                .cloned()
                .collect(),
            ..Self::default()
        };
        app.apply_theme();

        // The last session comes back (unless turned off in Settings), and
        // files passed on the command line, e.g. from a file manager's
        // "Open with", join it and come to the front.
        let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
        let mut tasks = vec![iced::system::theme().map(Message::SystemThemeChanged)];
        if restore && !saved.files.is_empty() {
            let active = saved.active.clone();
            tasks.push(Task::perform(load_paths(saved.files), move |files| {
                Message::SessionRestored(files, active)
            }));
        }
        if !paths.is_empty() {
            app.opened_from_os = true;
            tasks.push(Task::perform(load_paths(paths), Message::FilesLoaded));
        }
        if check_updates {
            tasks.push(Task::perform(
                check_for_updates(),
                Message::UpdateCheckCompleted,
            ));
        }
        tasks.push(Task::done(Message::CheckDefaultStatus));

        (app, Task::batch(tasks))
    }

    /// Writes the current documents, preferences, and window size so the
    /// next launch can pick up where this one left off.
    pub fn persist_session(&self) {
        session::save(&Session {
            files: self.files.iter().map(|file| file.path.clone()).collect(),
            active: self.files.get(self.active).map(|file| file.path.clone()),
            font_size: Some(self.font_size),
            sidebar_visible: Some(self.sidebar_visible),
            view_mode: Some(self.view_mode),
            window: self.window_size,
            sidebar_width: Some(self.sidebar_width),
            recent: self.recent.clone(),
        });
    }

    /// The update the banner should announce: a known newer release whose
    /// notice the user has not dismissed.
    pub fn visible_update_notice(&self) -> Option<&UpdateInfo> {
        self.update_notice.as_ref().filter(|notice| {
            self.settings.dismissed_update.as_deref() != Some(notice.version.as_str())
        })
    }

    pub fn title(&self) -> String {
        match self.files.get(self.active) {
            Some(file) => {
                let name = file
                    .path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Untitled");
                format!("{name} — Readfence")
            }
            None => "Readfence".into(),
        }
    }

    pub fn theme(&self) -> Theme {
        self.theme.clone()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let keyboard = event::listen_with(|ev, status, window| match ev {
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                // Shortcut keys must not fire twice when a focused text
                // widget already handled them (Ctrl+C in an editor, Enter
                // in the find field); those only apply when unclaimed.
                let unclaimed = matches!(status, event::Status::Ignored);
                shortcut(&key, modifiers, unclaimed)
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                Some(Message::ModifiersChanged(modifiers))
            }
            Event::Window(window::Event::FileDropped(path)) => Some(Message::FileDropped(path)),
            Event::Window(window::Event::FileHovered(_)) => Some(Message::FilesHovered),
            Event::Window(window::Event::FilesHoveredLeft) => Some(Message::FilesHoveredLeft),
            Event::Window(window::Event::Opened { size, .. }) => {
                Some(Message::WindowOpened(window, size.width, size.height))
            }
            Event::Window(window::Event::Resized(size)) => {
                Some(Message::WindowResized(window, size.width, size.height))
            }
            Event::Window(window::Event::CloseRequested) => Some(Message::CloseRequested),
            _ => None,
        });

        let mut hasher = DefaultHasher::new();
        for f in &self.files {
            f.path.hash(&mut hasher);
        }
        let path_hash = hasher.finish();

        // Re-check for updates periodically so long-running sessions still
        // hear about new releases; the launch check covers the common case.
        let update_timer = if self.settings.check_for_updates {
            iced::time::every(std::time::Duration::from_secs(6 * 60 * 60))
                .map(|_| Message::UpdateCheckTick)
        } else {
            Subscription::none()
        };

        // While the sidebar's edge is dragged, the pointer is followed
        // anywhere in the window.
        let resizing = if self.sidebar_resizing {
            event::listen_with(|ev, _status, _window| match ev {
                Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    Some(Message::SidebarDragged(position.x))
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    Some(Message::SidebarDragEnded)
                }
                _ => None,
            })
        } else {
            Subscription::none()
        };

        Subscription::batch(vec![
            keyboard,
            file_watcher(path_hash),
            update_timer,
            crate::native::events(),
            iced::system::theme_changes().map(Message::SystemThemeChanged),
            resizing,
        ])
    }
}

/// Maps a key press to the action it triggers. The command key is Cmd on
/// macOS and Ctrl elsewhere; letters match regardless of Shift or Caps Lock.
pub fn shortcut(key: &Key, modifiers: keyboard::Modifiers, unclaimed: bool) -> Option<Message> {
    let command = modifiers.command();
    let shift = modifiers.shift();
    let find_step = |back: bool| {
        if back {
            Message::FindPrevious
        } else {
            Message::FindNext
        }
    };

    match key.as_ref() {
        Key::Character(character) if command => match character.to_lowercase().as_str() {
            "o" if shift => Some(Message::OpenFolderDialog),
            "o" => Some(Message::OpenDialog),
            "," => Some(Message::OpenSettings),
            "w" => Some(Message::CloseActiveFile),
            "b" => Some(Message::ToggleSidebar),
            "f" if cfg!(target_os = "macos") && modifiers.control() => {
                Some(Message::ToggleFullscreen)
            }
            "f" => Some(Message::OpenFind),
            "g" => Some(find_step(shift)),
            "u" => Some(Message::ToggleViewMode),
            "0" => Some(Message::ResetFontSize),
            "=" | "+" => Some(Message::IncreaseFontSize),
            "-" | "_" => Some(Message::DecreaseFontSize),
            "c" if unclaimed => Some(Message::CopyShortcut),
            "a" if unclaimed => Some(Message::SelectAllShortcut),
            _ => None,
        },
        Key::Named(Named::F11) => Some(Message::ToggleFullscreen),
        Key::Named(Named::F3) => Some(find_step(shift)),
        Key::Named(Named::Escape) => Some(Message::Escape),
        Key::Named(Named::Enter) if unclaimed => Some(find_step(shift)),
        _ => None,
    }
}

/// How a shortcut is written on this platform: `"⌘O"` on macOS,
/// `"Ctrl+O"` elsewhere. `keys` uses `Mod` for the command key, e.g.
/// `"Mod+Shift+G"`.
pub fn shortcut_label(keys: &str) -> String {
    platform_shortcut_label(keys, cfg!(target_os = "macos"))
}

fn platform_shortcut_label(keys: &str, mac: bool) -> String {
    let parts: Vec<&str> = keys.split('+').collect();
    if !mac {
        return parts
            .iter()
            .map(|part| if *part == "Mod" { "Ctrl" } else { part })
            .collect::<Vec<_>>()
            .join("+");
    }
    // macOS writes modifiers as glyphs in a fixed order (⌃⌥⇧⌘), with no
    // separators, and keeps whole words for non-letter keys like Scroll.
    let mut modifiers = String::new();
    let mut rest = Vec::new();
    for symbol in ["Ctrl", "Alt", "Shift", "Mod"] {
        if parts.contains(&symbol) {
            modifiers.push_str(match symbol {
                "Ctrl" => "⌃",
                "Alt" => "⌥",
                "Shift" => "⇧",
                _ => "⌘",
            });
        }
    }
    for part in parts {
        if !matches!(part, "Ctrl" | "Alt" | "Shift" | "Mod") {
            rest.push(part);
        }
    }
    let key = rest.join("+");
    if !modifiers.is_empty() && key.chars().count() > 1 {
        format!("{modifiers} {key}")
    } else {
        format!("{modifiers}{key}")
    }
}

/// The fullscreen shortcut for this platform.
pub fn fullscreen_shortcut_label() -> String {
    if cfg!(target_os = "macos") {
        shortcut_label("Ctrl+Mod+F")
    } else {
        "F11".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{App, Popover, platform_shortcut_label, raster_dimensions, shortcut};
    use crate::settings::ThemeMode;
    use iced::Theme;

    #[test]
    fn the_theme_follows_the_mode() {
        let mut app = App::default();
        app.settings.dark_theme = Some("Nord".to_string());
        app.settings.light_theme = Some("Light".to_string());
        app.system_dark = false;
        app.apply_theme();
        assert_eq!(app.theme, Theme::Light);
        app.system_dark = true;
        app.apply_theme();
        assert_eq!(app.theme, Theme::Nord);
        app.settings.theme_mode = ThemeMode::Light;
        app.apply_theme();
        assert_eq!(app.theme, Theme::Light);

        // Choosing a dark theme while light is fixed switches to dark.
        app.choose_theme(&Theme::Dracula);
        assert_eq!(app.settings.theme_mode, ThemeMode::Dark);
        assert_eq!(app.theme, Theme::Dracula);

        // A light name in the dark slot falls back to the default.
        app.settings.dark_theme = Some("Light".to_string());
        app.apply_theme();
        assert_eq!(app.theme, Theme::Moonfly);
    }

    #[test]
    fn only_a_manual_update_check_closes_a_panel() {
        let mut app = App {
            popover: Some(Popover::Appearance),
            ..App::default()
        };
        let _ = app.update(Message::UpdateCheckTick);
        assert_eq!(app.popover, Some(Popover::Appearance));
        assert!(!app.manual_update_check);

        let _ = app.update(Message::CheckForUpdates);
        assert_eq!(app.popover, None);
        assert!(app.manual_update_check);

        // A background check in the meantime keeps the manual one's answer.
        let _ = app.update(Message::UpdateCheckTick);
        assert!(app.manual_update_check);
    }
    use crate::messages::Message;
    use iced::keyboard::{Key, Modifiers};

    #[test]
    fn labels_shortcuts_per_platform() {
        assert_eq!(platform_shortcut_label("Mod+O", false), "Ctrl+O");
        assert_eq!(platform_shortcut_label("Mod+O", true), "⌘O");
        assert_eq!(platform_shortcut_label("Mod+Shift+G", true), "⇧⌘G");
        assert_eq!(
            platform_shortcut_label("Mod+Shift+G", false),
            "Ctrl+Shift+G"
        );
        assert_eq!(platform_shortcut_label("Ctrl+Mod+F", true), "⌃⌘F");
        assert_eq!(platform_shortcut_label("Mod+Scroll", true), "⌘ Scroll");
        assert_eq!(platform_shortcut_label("F3", true), "F3");
    }

    #[test]
    fn shortcuts_ignore_case() {
        let command = Modifiers::COMMAND;
        assert!(matches!(
            shortcut(&Key::Character("O".into()), command, true),
            Some(Message::OpenDialog)
        ));
        assert!(matches!(
            shortcut(
                &Key::Character("g".into()),
                command | Modifiers::SHIFT,
                true
            ),
            Some(Message::FindPrevious)
        ));
        assert!(shortcut(&Key::Character("o".into()), Modifiers::empty(), true).is_none());
        // Copy is left to a focused text widget that already handled it.
        assert!(shortcut(&Key::Character("c".into()), command, false).is_none());
    }

    #[test]
    fn only_real_images_count_as_raster() {
        let mut png = Vec::new();
        ::image::RgbaImage::new(3, 2)
            .write_to(
                &mut std::io::Cursor::new(&mut png),
                ::image::ImageFormat::Png,
            )
            .unwrap();
        assert_eq!(raster_dimensions(&png), Some((3, 2)));
        assert_eq!(raster_dimensions(b"text pretending to be a PNG"), None);
        assert_eq!(raster_dimensions(&png[..20]), None);
        assert_eq!(raster_dimensions(b""), None);
    }
}
