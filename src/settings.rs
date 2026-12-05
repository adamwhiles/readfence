//! Preferences the user sets on purpose, kept apart from the session (which
//! records what was open). Stored as a `key=value` file next to `session`,
//! like it, so it needs no dependencies and stays readable.

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Follow the system's appearance, or always use the light or the dark
    /// theme.
    pub theme_mode: ThemeMode,
    /// Display names of the themes chosen for light and for dark mode.
    pub light_theme: Option<String>,
    pub dark_theme: Option<String>,
    /// The single theme that versions before 0.6 stored; the app moves it
    /// into the slot matching its tone and it is not written back.
    pub legacy_theme: Option<String>,
    /// Reopen the previous session's documents at launch.
    pub restore_session: bool,
    /// Hand files from a second launch to the window that is already open
    /// (Windows and Linux; macOS always does this).
    pub single_instance: bool,
    pub load_remote_images: bool,
    pub check_for_updates: bool,
    pub default_prompt: PromptState,
    pub reading_width: ReadingWidth,
    /// The release whose update banner was dismissed; it stays quiet across
    /// launches, and a newer release notifies again.
    pub dismissed_update: Option<String>,
}

/// Which theme applies: the one matching the system's appearance, or a
/// fixed choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// How wide the text column may grow, in multiples of the text size so the
/// line length stays the same when zooming.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReadingWidth {
    Narrow,
    #[default]
    Comfortable,
    Wide,
    Full,
}

impl ReadingWidth {
    pub const ALL: [ReadingWidth; 4] = [Self::Narrow, Self::Comfortable, Self::Wide, Self::Full];

    /// The column's maximum width in ems, or `None` to fill the window.
    pub fn ems(self) -> Option<f32> {
        match self {
            Self::Narrow => Some(36.0),
            Self::Comfortable => Some(44.0),
            Self::Wide => Some(60.0),
            Self::Full => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Narrow => "Narrow",
            Self::Comfortable => "Comfortable",
            Self::Wide => "Wide",
            Self::Full => "Full",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Narrow => "narrow",
            Self::Comfortable => "comfortable",
            Self::Wide => "wide",
            Self::Full => "full",
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::default(),
            light_theme: None,
            dark_theme: None,
            legacy_theme: None,
            restore_session: true,
            single_instance: true,
            load_remote_images: true,
            check_for_updates: true,
            default_prompt: PromptState::Pending,
            reading_width: ReadingWidth::default(),
            dismissed_update: None,
        }
    }
}

/// Whether the one-time "make Readfence the default" prompt was answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptState {
    Pending,
    Dismissed,
    Accepted,
}

fn config_dir() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("readfence"))
}

/// Reads the settings, moving the theme over from the separate `theme`
/// file that versions before 0.6 wrote.
pub fn load() -> Settings {
    let Some(dir) = config_dir() else {
        return Settings::default();
    };
    if let Ok(text) = std::fs::read_to_string(dir.join("settings")) {
        return parse(&text);
    }
    let legacy_theme = dir.join("theme");
    let mut settings = Settings::default();
    if let Ok(theme) = std::fs::read_to_string(&legacy_theme) {
        settings.legacy_theme = Some(theme.trim().to_string()).filter(|theme| !theme.is_empty());
        if save(&settings) {
            let _ = std::fs::remove_file(legacy_theme);
        }
    }
    settings
}

/// Writes the settings; returns whether that worked.
pub fn save(settings: &Settings) -> bool {
    let Some(dir) = config_dir() else {
        return false;
    };
    std::fs::create_dir_all(&dir).is_ok()
        && std::fs::write(dir.join("settings"), serialize(settings)).is_ok()
}

fn parse(text: &str) -> Settings {
    let mut settings = Settings::default();
    let flag = |value: &str, default: bool| match value.trim() {
        "true" => true,
        "false" => false,
        _ => default,
    };
    let name = |value: &str| Some(value.trim().to_string()).filter(|v| !v.is_empty());
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "theme" => settings.legacy_theme = name(value),
            "theme_mode" => {
                settings.theme_mode = ThemeMode::ALL
                    .into_iter()
                    .find(|mode| mode.key() == value.trim())
                    .unwrap_or_default();
            }
            "light_theme" => settings.light_theme = name(value),
            "dark_theme" => settings.dark_theme = name(value),
            "restore_session" => settings.restore_session = flag(value, true),
            "single_instance" => settings.single_instance = flag(value, true),
            "load_remote_images" => settings.load_remote_images = flag(value, true),
            "check_for_updates" => settings.check_for_updates = flag(value, true),
            "default_prompt" => {
                settings.default_prompt = match value.trim() {
                    "dismissed" => PromptState::Dismissed,
                    "accepted" => PromptState::Accepted,
                    _ => PromptState::Pending,
                }
            }
            "reading_width" => {
                settings.reading_width = ReadingWidth::ALL
                    .into_iter()
                    .find(|width| width.key() == value.trim())
                    .unwrap_or_default();
            }
            "dismissed_update" => {
                settings.dismissed_update =
                    Some(value.trim().to_string()).filter(|v| !v.is_empty());
            }
            _ => {}
        }
    }
    settings
}

fn serialize(settings: &Settings) -> String {
    let mut out = String::new();
    out.push_str(&format!("theme_mode={}\n", settings.theme_mode.key()));
    if let Some(theme) = &settings.light_theme {
        out.push_str(&format!("light_theme={theme}\n"));
    }
    if let Some(theme) = &settings.dark_theme {
        out.push_str(&format!("dark_theme={theme}\n"));
    }
    out.push_str(&format!("restore_session={}\n", settings.restore_session));
    out.push_str(&format!("single_instance={}\n", settings.single_instance));
    out.push_str(&format!(
        "load_remote_images={}\n",
        settings.load_remote_images
    ));
    out.push_str(&format!(
        "check_for_updates={}\n",
        settings.check_for_updates
    ));
    out.push_str(match settings.default_prompt {
        PromptState::Pending => "default_prompt=pending\n",
        PromptState::Dismissed => "default_prompt=dismissed\n",
        PromptState::Accepted => "default_prompt=accepted\n",
    });
    out.push_str(&format!("reading_width={}\n", settings.reading_width.key()));
    if let Some(version) = &settings.dismissed_update {
        out.push_str(&format!("dismissed_update={version}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{PromptState, ReadingWidth, Settings, ThemeMode, parse, serialize};

    #[test]
    fn round_trips_settings() {
        let settings = Settings {
            theme_mode: ThemeMode::Dark,
            light_theme: Some("Catppuccin Latte".to_string()),
            dark_theme: Some("Tokyo Night".to_string()),
            legacy_theme: None,
            restore_session: false,
            single_instance: false,
            load_remote_images: false,
            check_for_updates: false,
            default_prompt: PromptState::Dismissed,
            reading_width: ReadingWidth::Wide,
            dismissed_update: Some("0.6.1".to_string()),
        };
        assert_eq!(parse(&serialize(&settings)), settings);
        assert_eq!(parse(&serialize(&Settings::default())), Settings::default());
    }

    #[test]
    fn falls_back_to_defaults() {
        let settings = parse("garbage\nrestore_session=maybe\ntheme=\ndefault_prompt=?\n");
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn reads_the_old_single_theme() {
        let settings = parse("theme=Nord\n");
        assert_eq!(settings.legacy_theme.as_deref(), Some("Nord"));
        // It is never written back.
        assert!(!serialize(&settings).contains("theme=Nord"));
    }
}
