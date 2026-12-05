//! One Readfence window on Windows and Linux: a second launch hands its
//! files to the window that is already open and exits. (macOS delivers
//! files to the running app by itself.)
//!
//! The running instance listens on a localhost port and writes the port and
//! a random token to a file only this user can read. A new launch reads that
//! file, connects, proves it knows the token, sends its paths, and waits
//! for an acknowledgement. Anything going wrong means "no instance running",
//! and the new launch opens its own window.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_millis(800);
const ACK: &str = "ok";

fn instance_file() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("readfence").join("instance"))
}

/// Tries to give `paths` to a running instance. Returns true when it took
/// them, so this process should exit.
pub fn hand_off(paths: &[PathBuf]) -> bool {
    let Some(file) = instance_file() else {
        return false;
    };
    hand_off_via(&file, paths)
}

fn hand_off_via(file: &Path, paths: &[PathBuf]) -> bool {
    let Ok(text) = std::fs::read_to_string(file) else {
        return false;
    };
    let mut lines = text.lines();
    let (Some(port), Some(token)) = (lines.next(), lines.next()) else {
        return false;
    };
    let Ok(port) = port.trim().parse::<u16>() else {
        return false;
    };
    let address = (Ipv4Addr::LOCALHOST, port).into();
    let Ok(mut stream) = TcpStream::connect_timeout(&address, TIMEOUT) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(TIMEOUT));
    let _ = stream.set_write_timeout(Some(TIMEOUT));

    let mut request = format!("{}\n", token.trim());
    for path in paths {
        // The running instance has its own working directory.
        let absolute = std::path::absolute(path).unwrap_or_else(|_| path.clone());
        request.push_str(&absolute.to_string_lossy());
        request.push('\n');
    }
    request.push('\n');
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply).is_ok() && reply.trim() == ACK
}

/// Starts listening for later launches in a background thread; each
/// request's paths go to `deliver` (possibly empty: "come to the front").
pub fn listen(deliver: impl Fn(Vec<PathBuf>) + Send + 'static) {
    let Some(file) = instance_file() else {
        return;
    };
    listen_via(file, deliver);
}

fn listen_via(file: PathBuf, deliver: impl Fn(Vec<PathBuf>) + Send + 'static) {
    let Ok(listener) = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) else {
        return;
    };
    let Ok(port) = listener.local_addr().map(|address| address.port()) else {
        return;
    };
    let token = random_token();
    if write_private(&file, &format!("{port}\n{token}\n")).is_err() {
        return;
    }
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            if let Some(paths) = read_request(stream, &token) {
                deliver(paths);
            }
        }
    });
}

fn read_request(stream: TcpStream, token: &str) -> Option<Vec<PathBuf>> {
    let _ = stream.set_read_timeout(Some(TIMEOUT));
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    if line.trim_end() != token {
        return None;
    }
    let mut paths = Vec::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).ok()? == 0 {
            break;
        }
        let path = line.trim_end_matches(['\n', '\r']);
        if path.is_empty() {
            break;
        }
        paths.push(PathBuf::from(path));
    }
    let mut stream = stream;
    let _ = writeln!(stream, "{ACK}");
    Some(paths)
}

/// A token nobody else can guess, from the OS's randomly seeded hasher
/// mixed with the time and process id.
fn random_token() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};

    (0..4)
        .map(|round| {
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u32(std::process::id());
            hasher.write_u128(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|elapsed| elapsed.as_nanos())
                    .unwrap_or_default(),
            );
            hasher.write_u8(round);
            format!("{:016x}", hasher.finish())
        })
        .collect()
}

/// Writes `text` to `path`, readable only by this user on Unix (Windows'
/// per-user profile folders already are).
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let staging = path.with_extension(format!("tmp{}", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&staging)?;
    file.write_all(text.as_bytes())?;
    drop(file);
    std::fs::rename(&staging, path)
}

#[cfg(test)]
mod tests {
    use super::{hand_off_via, listen_via};
    use std::path::PathBuf;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn hands_paths_to_the_running_instance() {
        let dir = std::env::temp_dir().join(format!("readfence-instance-{}", std::process::id()));
        let file = dir.join("instance");
        let (sender, receiver) = mpsc::channel();
        listen_via(file.clone(), move |paths| {
            let _ = sender.send(paths);
        });

        // Absolute on every platform, so they arrive unchanged ("/docs/a.md"
        // would gain a drive letter on Windows).
        let paths = vec![dir.join("a.md"), dir.join("b c.md")];
        assert!(hand_off_via(&file, &paths));
        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(2)).unwrap(),
            paths
        );

        // An empty launch just asks the window to come forward.
        assert!(hand_off_via(&file, &[]));
        assert!(
            receiver
                .recv_timeout(Duration::from_secs(2))
                .unwrap()
                .is_empty()
        );

        // A wrong token is ignored and reported as "nobody listening".
        let text = std::fs::read_to_string(&file).unwrap();
        let port = text.lines().next().unwrap();
        std::fs::write(&file, format!("{port}\nnot-the-token\n")).unwrap();
        assert!(!hand_off_via(&file, &paths));
        assert!(receiver.recv_timeout(Duration::from_millis(300)).is_err());

        // A stale file with nobody listening means "start a new window".
        std::fs::write(&file, "1\nwhatever\n").unwrap();
        assert!(!hand_off_via(&file, &paths));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
