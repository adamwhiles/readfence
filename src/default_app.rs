//! Whether Readfence opens Markdown files by default, and making it so.
//!
//! - macOS: Launch Services, for every content type the system maps `.md`
//!   and `.markdown` to. Needs the app bundle; a bare binary can't be a
//!   default handler.
//! - Linux: `xdg-mime`, after making sure a desktop entry exists.
//! - Windows: apps can't set defaults themselves. Readfence registers
//!   itself for Markdown (per user) and opens the Default Apps page, where
//!   the user picks it.
//!
//! Everything here can block (it runs tools or queries system databases),
//! so the app calls it from a background task.

/// Where things stand for `.md` files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    IsDefault,
    /// Another app (named when known) or nothing opens Markdown files.
    NotDefault {
        current: Option<String>,
    },
    /// Readfence can't become the default from here; the reason says why.
    Unavailable(String),
}

/// What [`make_default`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Readfence is now the default; `previous` restores the old handler.
    Done { previous: Option<String> },
    /// The system settings page is open for the user to finish there.
    OpenedSystemSettings,
}

/// True when the system lets the app set the default in one click (rather
/// than sending the user to system settings).
pub const SETS_DIRECTLY: bool = !cfg!(windows);

pub fn status() -> Status {
    platform::status()
}

pub fn make_default() -> Result<Outcome, String> {
    platform::make_default()
}

/// Puts back the handler [`Outcome::Done`] reported as `previous`.
pub fn restore(previous: Option<String>) -> Result<(), String> {
    platform::restore(previous)
}

/// The friendly name for a desktop entry or ProgID like
/// `org.gnome.TextEditor.desktop` or `Applications\notepad.exe`.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn readable_handler_name(id: &str) -> String {
    let id = id.trim();
    let id = id.strip_suffix(".desktop").unwrap_or(id);
    let id = id.rsplit(['\\', '/']).next().unwrap_or(id);
    let id = id.strip_suffix(".exe").unwrap_or(id);
    // Reverse-DNS ids end in the app's name.
    let name = if id.matches('.').count() >= 2 {
        id.rsplit('.').next().unwrap_or(id)
    } else {
        id
    };
    name.to_string()
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{Outcome, Status};
    use objc2::rc::Retained;
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSBundle, NSString};
    use std::ffi::c_void;

    type CFStringRef = *const c_void;
    const LS_ROLES_ALL: u32 = 0xFFFF_FFFF;

    #[link(name = "CoreServices", kind = "framework")]
    unsafe extern "C" {
        fn LSCopyDefaultRoleHandlerForContentType(
            content_type: CFStringRef,
            role: u32,
        ) -> CFStringRef;
        fn LSSetDefaultRoleHandlerForContentType(
            content_type: CFStringRef,
            role: u32,
            handler_bundle_id: CFStringRef,
        ) -> i32;
        fn UTTypeCreatePreferredIdentifierForTag(
            tag_class: CFStringRef,
            tag: CFStringRef,
            conforming_to: CFStringRef,
        ) -> CFStringRef;
    }

    fn cf(string: &NSString) -> CFStringRef {
        // NSString and CFString are toll-free bridged.
        (string as *const NSString).cast()
    }

    /// Takes ownership of a CFString returned by a Copy/Create function.
    fn owned(string: CFStringRef) -> Option<String> {
        // SAFETY: the caller passes a +1 CFString (or null), which is an
        // NSString we now own.
        let string = unsafe { Retained::from_raw(string as *mut NSString) }?;
        Some(string.to_string())
    }

    /// The content types the system uses for Markdown files right now. An
    /// installed editor may map `.md` to its own type instead of the
    /// common one, so every candidate is covered.
    fn markdown_types() -> Vec<String> {
        let tag_class = NSString::from_str("public.filename-extension");
        let mut types = vec!["net.daringfireball.markdown".to_string()];
        for extension in ["md", "markdown"] {
            let tag = NSString::from_str(extension);
            // SAFETY: valid CFStrings; the result is +1 or null.
            let uti = owned(unsafe {
                UTTypeCreatePreferredIdentifierForTag(cf(&tag_class), cf(&tag), std::ptr::null())
            });
            if let Some(uti) = uti
                && !uti.starts_with("dyn.")
                && !types.contains(&uti)
            {
                types.push(uti);
            }
        }
        types
    }

    fn handler_for(content_type: &str) -> Option<String> {
        let content_type = NSString::from_str(content_type);
        // SAFETY: valid CFString; the result is +1 or null.
        owned(unsafe { LSCopyDefaultRoleHandlerForContentType(cf(&content_type), LS_ROLES_ALL) })
    }

    fn own_bundle_id() -> Option<String> {
        let exe = std::env::current_exe().ok()?;
        crate::updates::enclosing_bundle(&exe)?;
        Some(NSBundle::mainBundle().bundleIdentifier()?.to_string())
    }

    fn app_name(bundle_id: &str) -> String {
        NSWorkspace::sharedWorkspace()
            .URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle_id))
            .and_then(|url| url.path())
            .map(|path| path.to_string())
            .and_then(|path| {
                std::path::Path::new(&path)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
            })
            .unwrap_or_else(|| bundle_id.to_string())
    }

    /// The handler macOS uses for a double-clicked `.md` file.
    fn current_handler() -> Option<String> {
        let types = markdown_types();
        // The `.md` type comes last when it differs from the common one.
        types
            .iter()
            .rev()
            .find_map(|content_type| handler_for(content_type))
    }

    pub fn status() -> Status {
        let Some(own) = own_bundle_id() else {
            return Status::Unavailable(
                "Install Readfence in Applications to make it the default".to_string(),
            );
        };
        match current_handler() {
            Some(handler) if handler.eq_ignore_ascii_case(&own) => Status::IsDefault,
            Some(handler) => Status::NotDefault {
                current: Some(app_name(&handler)),
            },
            None => Status::NotDefault { current: None },
        }
    }

    fn set_handler(bundle_id: &str) -> Result<(), String> {
        let handler = NSString::from_str(bundle_id);
        for content_type in markdown_types() {
            let content_type = NSString::from_str(&content_type);
            // SAFETY: valid CFStrings.
            let status = unsafe {
                LSSetDefaultRoleHandlerForContentType(cf(&content_type), LS_ROLES_ALL, cf(&handler))
            };
            if status != 0 {
                return Err(format!("macOS refused the change (error {status})"));
            }
        }
        Ok(())
    }

    pub fn make_default() -> Result<Outcome, String> {
        let own =
            own_bundle_id().ok_or("Install Readfence in Applications to make it the default")?;
        let previous = current_handler().filter(|handler| !handler.eq_ignore_ascii_case(&own));
        set_handler(&own)?;
        Ok(Outcome::Done { previous })
    }

    pub fn restore(previous: Option<String>) -> Result<(), String> {
        match previous {
            Some(handler) => set_handler(&handler),
            None => Ok(()),
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::{Outcome, Status, readable_handler_name};
    use crate::APP_ID;
    use std::path::PathBuf;
    use std::process::Command;

    const MIME_TYPES: [&str; 2] = ["text/markdown", "text/x-markdown"];

    fn desktop_file_name() -> String {
        format!("{APP_ID}.desktop")
    }

    fn data_dirs() -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Some(home) = dirs::data_dir() {
            dirs.push(home);
        }
        let system = std::env::var("XDG_DATA_DIRS")
            .unwrap_or_else(|_| "/usr/local/share:/usr/share".to_string());
        dirs.extend(
            system
                .split(':')
                .filter(|dir| !dir.is_empty())
                .map(PathBuf::from),
        );
        dirs
    }

    fn find_desktop_entry(name: &str) -> Option<PathBuf> {
        data_dirs()
            .into_iter()
            .map(|dir| dir.join("applications").join(name))
            .find(|path| path.is_file())
    }

    fn query() -> Result<Option<String>, String> {
        let output = Command::new("xdg-mime")
            .args(["query", "default", MIME_TYPES[0]])
            .output()
            .map_err(|_| "xdg-mime isn't installed".to_string())?;
        let handler = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(Some(handler).filter(|handler| !handler.is_empty()))
    }

    fn display_name(desktop_id: &str) -> String {
        find_desktop_entry(desktop_id)
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| {
                text.lines()
                    .find_map(|line| line.strip_prefix("Name=").map(str::to_string))
            })
            .unwrap_or_else(|| readable_handler_name(desktop_id))
    }

    pub fn status() -> Status {
        match query() {
            Err(reason) => Status::Unavailable(reason),
            Ok(Some(handler)) if handler == desktop_file_name() => Status::IsDefault,
            Ok(Some(handler)) => Status::NotDefault {
                current: Some(display_name(&handler)),
            },
            Ok(None) => Status::NotDefault { current: None },
        }
    }

    /// Writes a desktop entry and icon for this binary when none exists,
    /// so there is something for `xdg-mime` to point at.
    fn ensure_desktop_entry() -> Result<(), String> {
        if find_desktop_entry(&desktop_file_name()).is_some() {
            return Ok(());
        }
        let data = dirs::data_dir().ok_or("couldn't find your data folder")?;
        let exe = std::env::current_exe()
            .map_err(|error| format!("couldn't locate Readfence: {error}"))?;
        let exec = exe
            .to_string_lossy()
            .replace('\\', "\\\\")
            .replace('"', "\\\"");
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=Readfence\nGenericName=Markdown Viewer\n\
             Comment=Read Markdown documents\nExec=\"{exec}\" %F\nIcon={APP_ID}\nTerminal=false\n\
             Categories=Office;Viewer;TextTools;Utility;\nMimeType=text/markdown;text/x-markdown;\n\
             StartupWMClass={APP_ID}\n"
        );
        let applications = data.join("applications");
        let icons = data.join("icons/hicolor/512x512/apps");
        std::fs::create_dir_all(&applications)
            .and_then(|()| std::fs::write(applications.join(desktop_file_name()), entry))
            .and_then(|()| std::fs::create_dir_all(&icons))
            .and_then(|()| {
                std::fs::write(
                    icons.join(format!("{APP_ID}.png")),
                    include_bytes!("../assets/icon.png"),
                )
            })
            .map_err(|error| format!("couldn't add Readfence to your applications: {error}"))?;
        let _ = Command::new("update-desktop-database")
            .arg(&applications)
            .status();
        Ok(())
    }

    fn set_handler(desktop_id: &str) -> Result<(), String> {
        let status = Command::new("xdg-mime")
            .arg("default")
            .arg(desktop_id)
            .args(MIME_TYPES)
            .status()
            .map_err(|_| "xdg-mime isn't installed".to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("xdg-mime couldn't change the default".to_string())
        }
    }

    pub fn make_default() -> Result<Outcome, String> {
        ensure_desktop_entry()?;
        let previous = query()?.filter(|handler| *handler != desktop_file_name());
        set_handler(&desktop_file_name())?;
        Ok(Outcome::Done { previous })
    }

    pub fn restore(previous: Option<String>) -> Result<(), String> {
        match previous {
            Some(handler) => set_handler(&handler),
            None => Ok(()),
        }
    }
}

#[cfg(windows)]
mod platform {
    use super::{Outcome, Status, readable_handler_name};
    use std::process::Command;

    const PROG_ID: &str = "Readfence.Markdown";
    const EXTENSIONS: [&str; 4] = [".md", ".markdown", ".mdown", ".mkd"];
    const USER_CHOICE: &str =
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.md\UserChoice";

    fn reg(args: &[&str]) -> Result<String, String> {
        let output = Command::new("reg")
            .args(args)
            .output()
            .map_err(|error| format!("couldn't run reg.exe: {error}"))?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
        }
    }

    fn set(key: &str, name: Option<&str>, value: &str) -> Result<(), String> {
        let mut args = vec!["add", key];
        match name {
            Some(name) => args.extend(["/v", name]),
            None => args.push("/ve"),
        }
        args.extend(["/t", "REG_SZ", "/d", value, "/f"]);
        reg(&args).map(|_| ())
    }

    /// The ProgID Windows uses for a double-clicked `.md` file.
    fn current_prog_id() -> Option<String> {
        let output = reg(&["query", USER_CHOICE, "/v", "ProgId"]).ok()?;
        output.lines().find_map(|line| {
            let mut parts = line.split_whitespace();
            (parts.next()? == "ProgId").then_some(())?;
            parts.next()?; // REG_SZ
            Some(parts.collect::<Vec<_>>().join(" ")).filter(|id| !id.is_empty())
        })
    }

    pub fn status() -> Status {
        match current_prog_id() {
            Some(id) if id.eq_ignore_ascii_case(PROG_ID) => Status::IsDefault,
            Some(id) => Status::NotDefault {
                current: Some(readable_handler_name(&id)),
            },
            None => Status::NotDefault { current: None },
        }
    }

    /// Registers Readfence for Markdown under the current user, so it is
    /// offered in "Open with" and the Default Apps page.
    fn register() -> Result<(), String> {
        let exe = std::env::current_exe()
            .map_err(|error| format!("couldn't locate Readfence: {error}"))?;
        let exe = exe.to_string_lossy();
        let classes = r"HKCU\Software\Classes";
        let prog = format!(r"{classes}\{PROG_ID}");
        set(&prog, None, "Markdown document")?;
        set(
            &format!(r"{prog}\DefaultIcon"),
            None,
            &format!("\"{exe}\",0"),
        )?;
        set(
            &format!(r"{prog}\shell\open\command"),
            None,
            &format!("\"{exe}\" \"%1\""),
        )?;
        let capabilities = r"Software\Readfence\Capabilities";
        set(
            &format!(r"HKCU\{capabilities}"),
            Some("ApplicationName"),
            "Readfence",
        )?;
        set(
            &format!(r"HKCU\{capabilities}"),
            Some("ApplicationDescription"),
            "A focused Markdown reader",
        )?;
        for extension in EXTENSIONS {
            set(
                &format!(r"{classes}\{extension}\OpenWithProgids"),
                Some(PROG_ID),
                "",
            )?;
            set(
                &format!(r"HKCU\{capabilities}\FileAssociations"),
                Some(extension),
                PROG_ID,
            )?;
        }
        set(
            r"HKCU\Software\RegisteredApplications",
            Some("Readfence"),
            capabilities,
        )
    }

    pub fn make_default() -> Result<Outcome, String> {
        register()?;
        open::that_detached("ms-settings:defaultapps?registeredAppUser=Readfence")
            .map_err(|error| format!("couldn't open Default Apps: {error}"))?;
        Ok(Outcome::OpenedSystemSettings)
    }

    pub fn restore(_previous: Option<String>) -> Result<(), String> {
        Err("Windows only changes defaults in Settings → Default Apps".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::readable_handler_name;

    #[test]
    fn names_handlers_readably() {
        assert_eq!(
            readable_handler_name("org.gnome.TextEditor.desktop"),
            "TextEditor"
        );
        assert_eq!(readable_handler_name("typora.desktop"), "typora");
        assert_eq!(
            readable_handler_name(r"Applications\notepad.exe"),
            "notepad"
        );
        assert_eq!(readable_handler_name("VSCode.md"), "VSCode.md");
    }
}
