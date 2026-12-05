#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod chrome;
mod default_app;
mod files;
mod find;
mod fonts;
mod icons;
mod links;
mod markdown_text;
mod messages;
mod native;
mod selection_group;
mod session;
mod settings;
mod settings_view;
mod single_instance;
mod source_layout;
mod styles;
mod tokens;
mod update;
mod updates;
mod view;
mod zoom_area;

use app::App;

/// The bundle id on macOS and the app id (Wayland app_id, X11 WM_CLASS,
/// desktop entry name) on Linux.
pub const APP_ID: &str = "com.readfence.Readfence";
use iced::window;

fn main() -> iced::Result {
    // On Windows and Linux a second launch hands its files to the open
    // window and exits (macOS does this by itself).
    if cfg!(not(target_os = "macos")) && settings::load().single_instance {
        let paths: Vec<std::path::PathBuf> = std::env::args_os()
            .skip(1)
            .map(std::path::PathBuf::from)
            .collect();
        if single_instance::hand_off(&paths) {
            return Ok(());
        }
        single_instance::listen(|paths| native::emit(messages::Message::InstanceRequest(paths)));
    }

    let mut builder = iced::application(App::new, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        .settings(iced::Settings {
            // The Wayland app_id and X11 WM_CLASS, so the window matches a
            // `com.readfence.Readfence.desktop` entry (icon and name).
            id: Some(APP_ID.into()),
            fonts: fonts::bundled(),
            default_font: fonts::BODY,
            ..iced::Settings::default()
        });

    // Reopen at the size the window had when it was last closed.
    let size = session::load()
        .and_then(|session| session.window)
        .map(|(width, height)| iced::Size::new(width, height))
        .unwrap_or(window::Settings::default().size);

    builder = builder.window(window::Settings {
        icon: load_icon(),
        size,
        position: window::Position::Centered,
        min_size: Some(iced::Size::new(520.0, 400.0)),
        // Closing goes through the app so the session can be saved first.
        exit_on_close_request: false,
        // The toolbar is the title bar: the window's content runs under a
        // transparent, untitled title bar, beside the window buttons.
        #[cfg(target_os = "macos")]
        platform_specific: window::settings::PlatformSpecific {
            title_hidden: true,
            titlebar_transparent: true,
            fullsize_content_view: true,
        },
        ..Default::default()
    });

    // Must be in place before AppKit finishes launching, so documents a
    // cold launch from Finder was started with are not lost.
    #[cfg(target_os = "macos")]
    native::macos::install_event_handlers();

    builder.run()
}

fn load_icon() -> Option<window::Icon> {
    const ICON_BYTES: &[u8] = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory(ICON_BYTES).ok()?;
    let img = img
        .resize(32, 32, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let (w, h) = (img.width(), img.height());
    window::icon::from_rgba(img.into_raw(), w, h).ok()
}
