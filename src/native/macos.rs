//! macOS integration: the open-documents Apple Event and the menu bar.
//!
//! winit installs no application delegate, so Finder's "open these files"
//! requests would otherwise be dropped. We register our own handler for the
//! open-documents event once AppKit is about to finish launching (AppKit
//! installs its default handlers before that, and ours must replace them),
//! which also catches the files a cold launch was started with. The quit
//! event (Dock → Quit, logging out) is handled the same way so the session
//! is saved before the app exits.

use super::{MenuCommand, emit, open_paths};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationWillFinishLaunchingNotification, NSEventModifierFlags, NSMenu,
    NSMenuItem, NSWindow, NSWindowButton,
};
use objc2_foundation::{
    NSAppleEventDescriptor, NSNotification, NSNotificationCenter, NSPoint, NSString,
};
use std::cell::OnceCell;
use std::path::PathBuf;

const fn four_char_code(code: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*code)
}

const K_CORE_EVENT_CLASS: u32 = four_char_code(b"aevt");
const K_AE_OPEN_DOCUMENTS: u32 = four_char_code(b"odoc");
const K_AE_QUIT_APPLICATION: u32 = four_char_code(b"quit");
const KEY_DIRECT_OBJECT: u32 = four_char_code(b"----");

define_class!(
    // SAFETY: NSObject has no subclassing requirements and `Bridge` does
    // not implement `Drop`.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[name = "ReadfenceNativeBridge"]
    struct Bridge;

    impl Bridge {
        // SAFETY: the signature matches the notification observer contract.
        #[unsafe(method(willFinishLaunching:))]
        fn will_finish_launching(&self, _notification: &NSNotification) {
            let manager = objc2_foundation::NSAppleEventManager::sharedAppleEventManager();
            let handlers = [
                (sel!(handleOpenDocuments:withReplyEvent:), K_AE_OPEN_DOCUMENTS),
                (sel!(handleQuit:withReplyEvent:), K_AE_QUIT_APPLICATION),
            ];
            for (selector, event_id) in handlers {
                // SAFETY: `self` lives for the rest of the process and each
                // selector names a method below taking two descriptors.
                unsafe {
                    let _: () = msg_send![
                        &*manager,
                        setEventHandler: self,
                        andSelector: selector,
                        forEventClass: K_CORE_EVENT_CLASS,
                        andEventID: event_id
                    ];
                }
            }
        }

        // SAFETY: the signature matches what NSAppleEventManager calls.
        #[unsafe(method(handleOpenDocuments:withReplyEvent:))]
        fn handle_open_documents(
            &self,
            event: &NSAppleEventDescriptor,
            _reply: &NSAppleEventDescriptor,
        ) {
            open_paths(document_paths(event));
        }

        // SAFETY: the signature matches what NSAppleEventManager calls.
        #[unsafe(method(handleQuit:withReplyEvent:))]
        fn handle_quit(&self, _event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
            emit(MenuCommand::Quit.message());
        }

        // SAFETY: the signature matches a menu item action.
        #[unsafe(method(menuAction:))]
        fn menu_action(&self, item: &NSMenuItem) {
            if let Some(command) = MenuCommand::from_tag(item.tag()) {
                emit(command.message());
            }
        }
    }
);

thread_local! {
    static BRIDGE: OnceCell<Retained<Bridge>> = const { OnceCell::new() };
}

fn bridge(mtm: MainThreadMarker) -> Retained<Bridge> {
    BRIDGE.with(|cell| {
        cell.get_or_init(|| {
            // SAFETY: plain NSObject initialiser.
            unsafe { msg_send![Bridge::alloc(mtm), init] }
        })
        .clone()
    })
}

/// Call before the event loop starts.
pub fn install_event_handlers() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    // Readfence keeps documents in its sidebar, not in window tabs; this
    // also drops the tab items AppKit would add to the View menu.
    NSWindow::setAllowsAutomaticWindowTabbing(false, mtm);
    let bridge = bridge(mtm);
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: the bridge is kept alive by `BRIDGE` for the whole process,
    // and the selector takes one NSNotification argument.
    unsafe {
        center.addObserver_selector_name_object(
            &bridge,
            sel!(willFinishLaunching:),
            Some(NSApplicationWillFinishLaunchingNotification),
            None,
        );
    }
}

/// Where the first window button sits from the window's left edge.
const WINDOW_BUTTONS_LEFT: f64 = 14.0;

/// Centres the close, minimise and zoom buttons in a title bar
/// `bar_height` points tall, so they sit in the toolbar's row. AppKit lays
/// the title bar out again on resizes and full-screen changes, so this runs
/// after each of them.
pub fn place_window_buttons(bar_height: f64) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    for window in NSApplication::sharedApplication(mtm).windows().iter() {
        let buttons = [
            NSWindowButton::CloseButton,
            NSWindowButton::MiniaturizeButton,
            NSWindowButton::ZoomButton,
        ]
        .map(|kind| window.standardWindowButton(kind));
        let [Some(close), Some(minimize), Some(zoom)] = buttons else {
            continue;
        };
        // The buttons live in the title bar view, inside its container.
        // SAFETY: both are plain view-hierarchy reads on the main thread;
        // the views stay owned by the window while we use them.
        let container = unsafe { close.superview().and_then(|bar| bar.superview()) };
        let Some(container) = container else {
            continue;
        };
        let spacing = minimize.frame().origin.x - close.frame().origin.x;
        let button_height = close.frame().size.height;

        let mut frame = container.frame();
        frame.size.height = bar_height;
        frame.origin.y = window.frame().size.height - bar_height;
        container.setFrame(frame);

        for (index, button) in [close, minimize, zoom].iter().enumerate() {
            button.setFrameOrigin(NSPoint::new(
                WINDOW_BUTTONS_LEFT + index as f64 * spacing,
                ((bar_height - button_height) / 2.0).round(),
            ));
        }
    }
}

fn document_paths(event: &NSAppleEventDescriptor) -> Vec<PathBuf> {
    // SAFETY: `paramDescriptorForKeyword:` takes a four-char code and
    // returns a possibly nil descriptor.
    let list: Option<Retained<NSAppleEventDescriptor>> =
        unsafe { msg_send![event, paramDescriptorForKeyword: KEY_DIRECT_OBJECT] };
    let Some(list) = list else {
        return Vec::new();
    };
    // A single file may arrive as one descriptor instead of a list.
    let count = list.numberOfItems();
    let items: Vec<Retained<NSAppleEventDescriptor>> = if count == 0 {
        vec![list]
    } else {
        // Apple Event lists are indexed from 1.
        (1..=count)
            .filter_map(|index| list.descriptorAtIndex(index))
            .collect()
    };
    items
        .iter()
        .filter_map(|item| item.fileURLValue())
        .filter_map(|url| url.path())
        .map(|path| PathBuf::from(path.to_string()))
        .collect()
}

/// Replaces winit's minimal menu with the standard macOS menus. Call once
/// the window exists, so winit has finished its own menu setup.
pub fn install_menu_bar() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let target = bridge(mtm);
    let main = NSMenu::new(mtm);

    // Readfence
    let app_menu = submenu(mtm, &main, "Readfence");
    add(
        mtm,
        &app_menu,
        "About Readfence",
        Some(sel!(orderFrontStandardAboutPanel:)),
        "",
        None,
    );
    command(
        mtm,
        &app_menu,
        &target,
        "Check for Updates…",
        MenuCommand::CheckForUpdates,
        "",
        Mod::CMD,
    );
    separator(mtm, &app_menu);
    command(
        mtm,
        &app_menu,
        &target,
        "Settings…",
        MenuCommand::Settings,
        ",",
        Mod::CMD,
    );
    separator(mtm, &app_menu);
    let services = NSMenu::new(mtm);
    let services_item = add(mtm, &app_menu, "Services", None, "", None);
    services_item.setSubmenu(Some(&services));
    app.setServicesMenu(Some(&services));
    separator(mtm, &app_menu);
    add(
        mtm,
        &app_menu,
        "Hide Readfence",
        Some(sel!(hide:)),
        "h",
        Some(Mod::CMD),
    );
    add(
        mtm,
        &app_menu,
        "Hide Others",
        Some(sel!(hideOtherApplications:)),
        "h",
        Some(Mod::CMD_OPT),
    );
    add(
        mtm,
        &app_menu,
        "Show All",
        Some(sel!(unhideAllApplications:)),
        "",
        None,
    );
    separator(mtm, &app_menu);
    command(
        mtm,
        &app_menu,
        &target,
        "Quit Readfence",
        MenuCommand::Quit,
        "q",
        Mod::CMD,
    );

    // File
    let file = submenu(mtm, &main, "File");
    command(
        mtm,
        &file,
        &target,
        "Open…",
        MenuCommand::Open,
        "o",
        Mod::CMD,
    );
    command(
        mtm,
        &file,
        &target,
        "Open Folder…",
        MenuCommand::OpenFolder,
        "o",
        Mod::CMD_SHIFT,
    );
    separator(mtm, &file);
    command(
        mtm,
        &file,
        &target,
        "Close Document",
        MenuCommand::Close,
        "w",
        Mod::CMD,
    );

    // Edit
    let edit = submenu(mtm, &main, "Edit");
    command(
        mtm,
        &edit,
        &target,
        "Copy",
        MenuCommand::Copy,
        "c",
        Mod::CMD,
    );
    command(
        mtm,
        &edit,
        &target,
        "Select All",
        MenuCommand::SelectAll,
        "a",
        Mod::CMD,
    );
    separator(mtm, &edit);
    command(
        mtm,
        &edit,
        &target,
        "Find…",
        MenuCommand::Find,
        "f",
        Mod::CMD,
    );
    command(
        mtm,
        &edit,
        &target,
        "Find Next",
        MenuCommand::FindNext,
        "g",
        Mod::CMD,
    );
    command(
        mtm,
        &edit,
        &target,
        "Find Previous",
        MenuCommand::FindPrevious,
        "g",
        Mod::CMD_SHIFT,
    );

    // View
    let view = submenu(mtm, &main, "View");
    command(
        mtm,
        &view,
        &target,
        "Rendered",
        MenuCommand::ShowRendered,
        "",
        Mod::CMD,
    );
    command(
        mtm,
        &view,
        &target,
        "Source",
        MenuCommand::ShowSource,
        "",
        Mod::CMD,
    );
    command(
        mtm,
        &view,
        &target,
        "Switch Rendered and Source",
        MenuCommand::ToggleView,
        "u",
        Mod::CMD,
    );
    separator(mtm, &view);
    command(
        mtm,
        &view,
        &target,
        "Toggle Sidebar",
        MenuCommand::ToggleSidebar,
        "b",
        Mod::CMD,
    );
    separator(mtm, &view);
    command(
        mtm,
        &view,
        &target,
        "Actual Size",
        MenuCommand::ActualSize,
        "0",
        Mod::CMD,
    );
    command(
        mtm,
        &view,
        &target,
        "Zoom In",
        MenuCommand::ZoomIn,
        "=",
        Mod::CMD,
    );
    command(
        mtm,
        &view,
        &target,
        "Zoom Out",
        MenuCommand::ZoomOut,
        "-",
        Mod::CMD,
    );
    separator(mtm, &view);
    // AppKit retitles this between Enter and Exit Full Screen.
    add(
        mtm,
        &view,
        "Enter Full Screen",
        Some(sel!(toggleFullScreen:)),
        "f",
        Some(Mod::CMD_CTRL),
    );

    // Window
    let window = submenu(mtm, &main, "Window");
    add(
        mtm,
        &window,
        "Minimize",
        Some(sel!(performMiniaturize:)),
        "m",
        Some(Mod::CMD),
    );
    add(mtm, &window, "Zoom", Some(sel!(performZoom:)), "", None);
    separator(mtm, &window);
    add(
        mtm,
        &window,
        "Bring All to Front",
        Some(sel!(arrangeInFront:)),
        "",
        None,
    );
    app.setWindowsMenu(Some(&window));

    // Help
    let help = submenu(mtm, &main, "Help");
    command(
        mtm,
        &help,
        &target,
        "Readfence on GitHub",
        MenuCommand::Help,
        "",
        Mod::CMD,
    );
    app.setHelpMenu(Some(&help));

    app.setMainMenu(Some(&main));
}

/// Modifier sets used by the menus.
struct Mod;

impl Mod {
    const CMD: NSEventModifierFlags = NSEventModifierFlags::Command;
    const CMD_SHIFT: NSEventModifierFlags =
        NSEventModifierFlags(NSEventModifierFlags::Command.0 | NSEventModifierFlags::Shift.0);
    const CMD_OPT: NSEventModifierFlags =
        NSEventModifierFlags(NSEventModifierFlags::Command.0 | NSEventModifierFlags::Option.0);
    const CMD_CTRL: NSEventModifierFlags =
        NSEventModifierFlags(NSEventModifierFlags::Command.0 | NSEventModifierFlags::Control.0);
}

fn submenu(mtm: MainThreadMarker, main: &NSMenu, title: &str) -> Retained<NSMenu> {
    let title = NSString::from_str(title);
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &title);
    let item = NSMenuItem::new(mtm);
    item.setTitle(&title);
    item.setSubmenu(Some(&menu));
    main.addItem(&item);
    menu
}

fn separator(mtm: MainThreadMarker, menu: &NSMenu) {
    menu.addItem(&NSMenuItem::separatorItem(mtm));
}

/// An item whose action goes up the responder chain to AppKit.
fn add(
    mtm: MainThreadMarker,
    menu: &NSMenu,
    title: &str,
    action: Option<Sel>,
    key: &str,
    modifiers: Option<NSEventModifierFlags>,
) -> Retained<NSMenuItem> {
    // SAFETY: every selector passed here is a standard AppKit action.
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            action,
            &NSString::from_str(key),
        )
    };
    if let Some(modifiers) = modifiers {
        item.setKeyEquivalentModifierMask(modifiers);
    }
    menu.addItem(&item);
    item
}

/// An item that sends one of the app's own commands.
fn command(
    mtm: MainThreadMarker,
    menu: &NSMenu,
    target: &Bridge,
    title: &str,
    command: MenuCommand,
    key: &str,
    modifiers: NSEventModifierFlags,
) {
    let item = add(
        mtm,
        menu,
        title,
        Some(sel!(menuAction:)),
        key,
        Some(modifiers),
    );
    item.setTag(command.tag());
    let target: &AnyObject = target;
    // SAFETY: the bridge lives for the whole process and implements
    // `menuAction:`.
    unsafe { item.setTarget(Some(target)) };
}
