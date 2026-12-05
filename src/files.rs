use crate::messages::Message;
use iced::Subscription;
use iced::futures::SinkExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Extensions Readfence opens. Plain text is included so notes and logs
/// can be read with the same comfort.
pub const DOCUMENT_EXTENSIONS: &[&str] = &["md", "markdown", "mdown", "mkd", "mkdn", "mdx", "txt"];

/// Files larger than this are refused rather than freezing the window.
pub const MAX_DOCUMENT_BYTES: u64 = 20 * 1024 * 1024;

/// A document read from disk.
#[derive(Debug, Clone)]
pub struct LoadedFile {
    pub path: PathBuf,
    pub content: String,
    pub modified: Option<SystemTime>,
    /// The file was not valid UTF-8 and some bytes were replaced.
    pub lossy: bool,
}

/// Why a requested path was not opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkipReason {
    Unsupported,
    Folder,
    Missing,
    TooLarge(u64),
    Unreadable(String),
}

impl SkipReason {
    pub fn describe(&self) -> String {
        match self {
            Self::Unsupported => "not a Markdown or text file".to_string(),
            Self::Folder => "opening folders isn't supported yet".to_string(),
            Self::Missing => "the file no longer exists".to_string(),
            Self::TooLarge(bytes) => format!(
                "it is {} MB, over the {} MB limit",
                bytes.div_ceil(1024 * 1024),
                MAX_DOCUMENT_BYTES / (1024 * 1024)
            ),
            Self::Unreadable(error) => error.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub path: PathBuf,
    pub reason: SkipReason,
}

/// Everything a load request produced: the documents that opened and the
/// paths that did not, so the user can be told.
#[derive(Debug, Clone, Default)]
pub struct LoadOutcome {
    pub files: Vec<LoadedFile>,
    pub skipped: Vec<Skipped>,
}

pub async fn load_files() -> LoadOutcome {
    let handles = rfd::AsyncFileDialog::new()
        .add_filter("Markdown", DOCUMENT_EXTENSIONS)
        .set_title("Open Markdown Files")
        .pick_files()
        .await
        .unwrap_or_default();

    load_paths(
        handles
            .into_iter()
            .map(|handle| handle.path().to_path_buf())
            .collect(),
    )
    .await
}

/// Asks for a folder and opens the Markdown documents directly inside it,
/// in name order.
pub async fn load_folder() -> LoadOutcome {
    let Some(folder) = rfd::AsyncFileDialog::new()
        .set_title("Open Folder")
        .pick_folder()
        .await
    else {
        return LoadOutcome::default();
    };
    let mut paths: Vec<PathBuf> = match std::fs::read_dir(folder.path()) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && is_supported_document(path))
            .filter(|path| path.extension().is_some_and(|ext| ext != "txt"))
            .collect(),
        Err(_) => Vec::new(),
    };
    paths.sort_by_key(|path| path.file_name().map(|name| name.to_ascii_lowercase()));
    paths.truncate(MAX_FOLDER_DOCUMENTS);
    load_paths(paths).await
}

/// A folder of hundreds of notes opens its first ones rather than all.
const MAX_FOLDER_DOCUMENTS: usize = 100;

pub async fn load_paths(paths: Vec<PathBuf>) -> LoadOutcome {
    let mut outcome = LoadOutcome::default();
    for path in paths {
        match load_path(&path).await {
            Ok(file) => outcome.files.push(file),
            Err(reason) => outcome.skipped.push(Skipped { path, reason }),
        }
    }
    outcome
}

async fn load_path(path: &Path) -> Result<LoadedFile, SkipReason> {
    let metadata = match tokio::fs::metadata(path).await {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(SkipReason::Missing);
        }
        Err(error) => return Err(SkipReason::Unreadable(error.to_string())),
    };
    if metadata.is_dir() {
        return Err(SkipReason::Folder);
    }
    if !is_supported_document(path) {
        return Err(SkipReason::Unsupported);
    }
    if metadata.len() > MAX_DOCUMENT_BYTES {
        return Err(SkipReason::TooLarge(metadata.len()));
    }

    // Absolute paths keep the file list and the saved session valid no
    // matter which directory the app was launched from.
    let path = tokio::fs::canonicalize(path)
        .await
        .unwrap_or_else(|_| path.to_path_buf());
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|error| SkipReason::Unreadable(error.to_string()))?;
    let (content, lossy) = decode(bytes);

    Ok(LoadedFile {
        path,
        content,
        modified: metadata.modified().ok(),
        lossy,
    })
}

/// UTF-8 text, with invalid sequences replaced rather than refusing the
/// whole file. A leading byte-order mark is dropped.
pub fn decode(bytes: Vec<u8>) -> (String, bool) {
    let (mut text, lossy) = match String::from_utf8(bytes) {
        Ok(text) => (text, false),
        Err(error) => (String::from_utf8_lossy(error.as_bytes()).into_owned(), true),
    };
    if text.starts_with('\u{feff}') {
        text.drain(..'\u{feff}'.len_utf8());
    }
    (text, lossy)
}

/// Whether `path` has an extension Readfence opens.
pub fn is_supported_document(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            DOCUMENT_EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

/// A short human summary of the paths a load skipped, or `None` when
/// everything opened.
pub fn skipped_summary(skipped: &[Skipped]) -> Option<String> {
    let first = skipped.first()?;
    let name = first
        .path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| first.path.to_string_lossy().into_owned());
    Some(match skipped.len() {
        1 => format!("Couldn't open {name}: {}", first.reason.describe()),
        count => format!(
            "Couldn't open {count} files ({name}: {})",
            first.reason.describe()
        ),
    })
}

pub fn file_watcher(path_hash: u64) -> Subscription<Message> {
    Subscription::run_with(path_hash, |_hash| {
        iced::stream::channel::<Message>(1, async move |mut output| {
            let mut interval = tokio::time::interval(Duration::from_millis(500));
            loop {
                interval.tick().await;
                let _ = output.send(Message::WatchTick).await;
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{SkipReason, Skipped, decode, is_supported_document, load_paths, skipped_summary};
    use std::path::{Path, PathBuf};

    #[test]
    fn recognizes_markdown_extensions_case_insensitively() {
        for name in [
            "a.md",
            "b.MD",
            "c.markdown",
            "d.mdown",
            "e.mkd",
            "f.mdx",
            "g.txt",
        ] {
            assert!(is_supported_document(Path::new(name)), "{name}");
        }
        for name in ["a.pdf", "Makefile", "notes.md.bak", "app.exe"] {
            assert!(!is_supported_document(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn decodes_invalid_utf8_lossily_and_strips_bom() {
        assert_eq!(decode(b"plain".to_vec()), ("plain".to_string(), false));
        assert_eq!(
            decode(b"\xef\xbb\xbf# Title".to_vec()),
            ("# Title".to_string(), false)
        );
        let (text, lossy) = decode(b"caf\xe9".to_vec());
        assert!(lossy);
        assert_eq!(text, "caf\u{fffd}");
    }

    #[test]
    fn summarizes_skipped_paths() {
        assert_eq!(skipped_summary(&[]), None);
        let one = [Skipped {
            path: PathBuf::from("/x/report.pdf"),
            reason: SkipReason::Unsupported,
        }];
        assert_eq!(
            skipped_summary(&one).unwrap(),
            "Couldn't open report.pdf: not a Markdown or text file"
        );
        let two = [
            one[0].clone(),
            Skipped {
                path: PathBuf::from("/x/gone.md"),
                reason: SkipReason::Missing,
            },
        ];
        assert_eq!(
            skipped_summary(&two).unwrap(),
            "Couldn't open 2 files (report.pdf: not a Markdown or text file)"
        );
    }

    #[test]
    fn reports_why_paths_were_skipped() {
        let dir = std::env::temp_dir().join(format!("readfence-load-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let good = dir.join("good.md");
        let binary = dir.join("tool.exe");
        std::fs::write(&good, "# Hi").unwrap();
        std::fs::write(&binary, "MZ").unwrap();

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let outcome = runtime.block_on(load_paths(vec![
            good.clone(),
            binary.clone(),
            dir.clone(),
            dir.join("missing.md"),
        ]));

        assert_eq!(outcome.files.len(), 1);
        assert_eq!(outcome.files[0].content, "# Hi");
        let reasons: Vec<_> = outcome.skipped.iter().map(|s| s.reason.clone()).collect();
        assert_eq!(
            reasons,
            vec![
                SkipReason::Unsupported,
                SkipReason::Folder,
                SkipReason::Missing
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
