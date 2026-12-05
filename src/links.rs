//! Decides what a click on a link in a document should do.
//!
//! Documents are untrusted input, so link targets are never handed to the
//! operating system unchecked: only web and mail links go to the system
//! opener. In-page anchors scroll to their heading, links to other Markdown
//! files open in Readfence, other local files are revealed in the file
//! manager (never launched), and everything else is refused.

use crate::files::is_supported_document;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// `http`, `https`, or `mailto`: safe to hand to the system opener.
    Web(String),
    /// `#section`: a heading in the current document, by slug.
    Anchor(String),
    /// A Markdown or text file to open in Readfence, with an optional
    /// heading to jump to once it is open.
    Document {
        path: PathBuf,
        anchor: Option<String>,
    },
    /// Any other local file or folder: shown in the file manager, never
    /// opened, since opening could run it.
    LocalFile(PathBuf),
    /// A scheme Readfence does not follow (`javascript:`, `vscode:`, …).
    Blocked(String),
}

/// Classifies `href` from a document that lives in `doc_dir`.
pub fn classify(href: &str, doc_dir: &Path) -> LinkTarget {
    let href = href.trim();
    if href.is_empty() {
        return LinkTarget::Blocked(String::new());
    }

    if let Some(fragment) = href.strip_prefix('#') {
        return LinkTarget::Anchor(normalize_anchor(fragment));
    }

    // Protocol-relative URLs inherit the web.
    if href.starts_with("//") {
        return LinkTarget::Web(format!("https:{href}"));
    }

    if let Some(scheme) = scheme_of(href) {
        return match scheme.to_ascii_lowercase().as_str() {
            "http" | "https" | "mailto" => LinkTarget::Web(href.to_string()),
            "file" => {
                let rest = &href[scheme.len() + 1..];
                let rest = rest.strip_prefix("//").unwrap_or(rest);
                // file://localhost/path and file:///path both mean /path.
                let rest = rest.strip_prefix("localhost").unwrap_or(rest);
                // file:///C:/dir on Windows carries a slash before the drive.
                let rest = match rest.as_bytes() {
                    [b'/', drive, b':', ..] if drive.is_ascii_alphabetic() => &rest[1..],
                    _ => rest,
                };
                local_target(rest, doc_dir)
            }
            _ => LinkTarget::Blocked(href.to_string()),
        };
    }

    local_target(href, doc_dir)
}

/// The scheme of an absolute URL, if `href` has one. A single letter
/// before the colon is a Windows drive (`C:\docs`), not a scheme.
fn scheme_of(href: &str) -> Option<&str> {
    let colon = href.find(':')?;
    let scheme = &href[..colon];
    let mut chars = scheme.chars();
    let valid = scheme.len() > 1
        && chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    valid.then_some(scheme)
}

/// Resolves a path-like link (relative or absolute, possibly with a query or
/// fragment) to a document or a local file.
fn local_target(reference: &str, doc_dir: &Path) -> LinkTarget {
    let (reference, anchor) = match reference.split_once('#') {
        Some((path, fragment)) => (path, Some(normalize_anchor(fragment))),
        None => (reference, None),
    };
    let reference = reference
        .split_once('?')
        .map_or(reference, |(path, _)| path);
    if reference.is_empty() {
        // `?x` or `#` alone: nothing to open beyond the current page.
        return match anchor {
            Some(anchor) => LinkTarget::Anchor(anchor),
            None => LinkTarget::Blocked(String::new()),
        };
    }

    let decoded = percent_decode(reference);
    let path = Path::new(&decoded);
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        doc_dir.join(path)
    };
    let path = lexically_normalize(&path);

    if is_supported_document(&path) {
        LinkTarget::Document {
            path,
            anchor: anchor.filter(|anchor| !anchor.is_empty()),
        }
    } else {
        LinkTarget::LocalFile(path)
    }
}

/// Drops `.` and folds `..` components without touching the file system,
/// so link targets compare equal to the canonical paths of open files.
fn lexically_normalize(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Decodes `%XX` escapes; malformed escapes are kept as written.
pub fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && let (Some(high), Some(low)) = (
                bytes.get(index + 1).copied().and_then(hex_value),
                bytes.get(index + 2).copied().and_then(hex_value),
            )
        {
            out.push(high * 16 + low);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn normalize_anchor(fragment: &str) -> String {
    percent_decode(fragment).to_lowercase()
}

/// The anchor GitHub generates for a heading: lowercased, punctuation
/// removed, spaces turned into hyphens.
pub fn slugify(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

/// Anchors for a document's headings in order, with GitHub's `-1`, `-2`
/// suffixes for repeated titles. Each entry pairs the heading's block index
/// with its anchor.
pub fn heading_anchors<'a>(
    headings: impl IntoIterator<Item = (usize, &'a str)>,
) -> Vec<(usize, String)> {
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut anchors = Vec::new();
    for (block, title) in headings {
        let base = slugify(title);
        let anchor = match seen.get(&base).copied() {
            None => base,
            Some(mut count) => {
                // Skip suffixes that collide with a heading literally named
                // like an earlier duplicate ("Intro-1").
                let candidate = loop {
                    count += 1;
                    let candidate = format!("{base}-{count}");
                    if !seen.contains_key(&candidate) {
                        break candidate;
                    }
                };
                seen.insert(base, count);
                candidate
            }
        };
        seen.entry(anchor.clone()).or_insert(0);
        anchors.push((block, anchor));
    }
    anchors
}

/// Shows `path` in the platform file manager without opening it.
pub fn reveal_in_file_manager(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn()
            .map(|_| ())
    }
    #[cfg(target_os = "windows")]
    {
        let mut select = std::ffi::OsString::from("/select,");
        select.push(path.as_os_str());
        std::process::Command::new("explorer")
            .arg(select)
            .spawn()
            .map(|_| ())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        // Opening the containing folder is safe: a folder is never run.
        let folder = if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        open::that_detached(folder)
    }
}

/// Opens a document in a text editor. Plain "open" would hand a Markdown
/// file back to Readfence when it is the default viewer, so each platform
/// asks for an editor explicitly.
pub fn open_in_editor(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        // The default text editor.
        std::process::Command::new("open")
            .arg("-t")
            .arg(path)
            .spawn()
            .map(|_| ())
    }
    #[cfg(target_os = "windows")]
    {
        // The "Open with" chooser.
        std::process::Command::new("rundll32.exe")
            .arg("shell32.dll,OpenAs_RunDLL")
            .arg(path)
            .spawn()
            .map(|_| ())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        // The application registered for plain text.
        let desktop = std::process::Command::new("xdg-mime")
            .args(["query", "default", "text/plain"])
            .output()
            .ok()
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
            .filter(|name| !name.is_empty() && !name.contains("readfence"));
        match desktop {
            Some(desktop) => std::process::Command::new("gtk-launch")
                .arg(desktop.trim_end_matches(".desktop"))
                .arg(path)
                .spawn()
                .map(|_| ()),
            None => open::that_detached(path),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LinkTarget, classify, heading_anchors, percent_decode, slugify};
    use std::path::{Path, PathBuf};

    fn doc_dir() -> &'static Path {
        Path::new("/docs/guide")
    }

    #[test]
    fn web_and_mail_links_go_to_the_browser() {
        for href in [
            "https://example.com",
            "HTTP://example.com/a?b#c",
            "mailto:someone@example.com",
        ] {
            assert_eq!(classify(href, doc_dir()), LinkTarget::Web(href.to_string()));
        }
        assert_eq!(
            classify("//example.com/x", doc_dir()),
            LinkTarget::Web("https://example.com/x".to_string())
        );
    }

    #[test]
    fn dangerous_or_unknown_schemes_are_blocked() {
        for href in [
            "javascript:alert(1)",
            "vscode://file/etc/passwd",
            "smb://server/share",
            "x-apple.systempreferences:com.apple",
            "ms-settings:",
            "data:text/html,hi",
        ] {
            assert!(
                matches!(classify(href, doc_dir()), LinkTarget::Blocked(_)),
                "{href} should be blocked"
            );
        }
        assert!(matches!(classify("   ", doc_dir()), LinkTarget::Blocked(_)));
    }

    #[test]
    fn anchors_are_decoded_and_lowercased() {
        assert_eq!(
            classify("#Getting-Started", doc_dir()),
            LinkTarget::Anchor("getting-started".to_string())
        );
        assert_eq!(
            classify("#caf%C3%A9", doc_dir()),
            LinkTarget::Anchor("café".to_string())
        );
    }

    #[test]
    fn relative_markdown_links_open_in_readfence() {
        assert_eq!(
            classify("./other.md", doc_dir()),
            LinkTarget::Document {
                path: PathBuf::from("/docs/guide/other.md"),
                anchor: None,
            }
        );
        assert_eq!(
            classify("../README.markdown#Install", doc_dir()),
            LinkTarget::Document {
                path: PathBuf::from("/docs/README.markdown"),
                anchor: Some("install".to_string()),
            }
        );
        assert_eq!(
            classify("my%20notes.MD?plain=1", doc_dir()),
            LinkTarget::Document {
                path: PathBuf::from("/docs/guide/my notes.MD"),
                anchor: None,
            }
        );
    }

    #[test]
    fn other_local_files_are_only_revealed() {
        assert_eq!(
            classify("LICENSE", doc_dir()),
            LinkTarget::LocalFile(PathBuf::from("/docs/guide/LICENSE"))
        );
        assert_eq!(
            classify("file:///Applications/Calculator.app", doc_dir()),
            LinkTarget::LocalFile(PathBuf::from("/Applications/Calculator.app"))
        );
        assert_eq!(
            classify("file://localhost/tmp/run.sh", doc_dir()),
            LinkTarget::LocalFile(PathBuf::from("/tmp/run.sh"))
        );
        assert_eq!(
            classify("/usr/bin/env", doc_dir()),
            LinkTarget::LocalFile(PathBuf::from("/usr/bin/env"))
        );
    }

    #[test]
    fn file_urls_to_markdown_open_in_readfence() {
        assert_eq!(
            classify("file:///docs/notes.md#top", doc_dir()),
            LinkTarget::Document {
                path: PathBuf::from("/docs/notes.md"),
                anchor: Some("top".to_string()),
            }
        );
    }

    #[test]
    fn decodes_percent_escapes() {
        assert_eq!(percent_decode("a%20b"), "a b");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz%41"), "%zzA");
        assert_eq!(percent_decode("%E2%9C%93"), "✓");
    }

    #[test]
    fn slugs_match_github() {
        assert_eq!(slugify("Getting Started"), "getting-started");
        assert_eq!(slugify("0.5.0 - 2026-09-04"), "050---2026-09-04");
        assert_eq!(slugify("What's new?"), "whats-new");
        assert_eq!(slugify("`code` & *emphasis*"), "code--emphasis");
        assert_eq!(slugify("Café au lait"), "café-au-lait");
        assert_eq!(slugify("snake_case-name"), "snake_case-name");
    }

    #[test]
    fn repeated_headings_get_numbered_anchors() {
        let anchors = heading_anchors([(0, "Usage"), (3, "Usage"), (5, "Usage-1"), (7, "Usage")]);
        assert_eq!(
            anchors,
            vec![
                (0, "usage".to_string()),
                (3, "usage-1".to_string()),
                (5, "usage-1-1".to_string()),
                (7, "usage-2".to_string()),
            ]
        );
    }
}
