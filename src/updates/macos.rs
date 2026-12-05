//! Updating on macOS, where Readfence is an app bundle. Replacing only the
//! executable inside a signed bundle would break its signature, so the
//! whole `Readfence.app` is swapped for the one in the release zip.
//!
//! A copy that still runs as a bare binary (installed by the 0.5 shell
//! installer into `~/.cargo/bin`) moves itself into Applications instead,
//! leaving a small `readfence` command behind that starts the app.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The release asset holding the universal app bundle.
pub const APP_ASSET: &str = "Readfence-macos-universal.zip";

const APP_NAME: &str = "Readfence.app";

/// Where the update goes, and what to relaunch afterwards.
pub fn destination() -> Result<PathBuf, String> {
    let exe = std::env::current_exe()
        .map_err(|error| format!("couldn't locate the running app: {error}"))?;
    match enclosing_bundle(&exe) {
        Some(bundle) if is_translocated(&bundle) => Err(
            "Readfence is running from a temporary location. Move it to Applications, then try again."
                .to_string(),
        ),
        Some(bundle) => Ok(bundle),
        None => Ok(migration_destination()),
    }
}

/// Installs the bundle in `archive` (the release zip) at `destination`,
/// replacing any bundle already there. When migrating from a bare binary,
/// `shim_at` is that binary's path; it becomes a command-line shim that
/// starts the new bundle.
pub fn install(archive: &[u8], destination: &Path, shim_at: Option<&Path>) -> Result<(), String> {
    let parent = destination
        .parent()
        .ok_or("couldn't work out where to install the update")?;
    std::fs::create_dir_all(parent).map_err(|error| unwritable(parent, &error))?;

    let staging = parent.join(format!(".readfence-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir(&staging).map_err(|error| unwritable(parent, &error))?;
    let result = stage_and_swap(archive, &staging, destination);
    let _ = std::fs::remove_dir_all(&staging);
    result?;

    if !cfg!(test) {
        register_with_launch_services(destination);
    }

    // Leave `readfence` working from the terminal for people who installed
    // the bare binary; it now starts the app bundle.
    if let Some(binary) = shim_at {
        write_cli_shim(binary, destination)?;
    }
    Ok(())
}

fn stage_and_swap(archive: &[u8], staging: &Path, destination: &Path) -> Result<(), String> {
    let zip = staging.join("update.zip");
    std::fs::write(&zip, archive).map_err(|error| format!("couldn't stage the update: {error}"))?;

    // `ditto` keeps the bundle's symlinks, permissions and signature intact.
    let extracted = staging.join("extracted");
    let status = Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(&zip)
        .arg(&extracted)
        .status()
        .map_err(|error| format!("couldn't unpack the update: {error}"))?;
    if !status.success() {
        return Err("couldn't unpack the update".to_string());
    }

    let new_bundle = extracted.join(APP_NAME);
    if !new_bundle.join("Contents/MacOS/readfence").is_file() {
        return Err("the update archive doesn't contain Readfence.app".to_string());
    }
    swap_bundle(&new_bundle, destination, staging)
}

/// Moves `new_bundle` to `destination`, keeping the old bundle until the
/// new one is in place so a failure leaves the app as it was.
fn swap_bundle(new_bundle: &Path, destination: &Path, scratch: &Path) -> Result<(), String> {
    let parent = destination.parent().unwrap_or(Path::new("/"));
    let previous = scratch.join("previous.app");
    let had_previous = destination.exists();
    if had_previous {
        std::fs::rename(destination, &previous).map_err(|error| unwritable(parent, &error))?;
    }
    if let Err(error) = std::fs::rename(new_bundle, destination) {
        if had_previous {
            let _ = std::fs::rename(&previous, destination);
        }
        return Err(unwritable(parent, &error));
    }
    // The running process keeps its open files, so the old bundle can go.
    let _ = std::fs::remove_dir_all(&previous);
    Ok(())
}

/// The `.app` directory containing `exe`, when it is the bundle's main
/// executable (`Readfence.app/Contents/MacOS/readfence`).
pub fn enclosing_bundle(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    let is_bundle = macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("app"));
    is_bundle.then(|| bundle.to_path_buf())
}

/// Gatekeeper runs quarantined apps that were never moved from a read-only
/// random location; they can't update themselves in place.
fn is_translocated(bundle: &Path) -> bool {
    bundle
        .components()
        .any(|component| component.as_os_str() == "AppTranslocation")
}

/// `/Applications/Readfence.app`, or `~/Applications/Readfence.app` when
/// the shared folder isn't writable by this user.
fn migration_destination() -> PathBuf {
    let shared = Path::new("/Applications");
    if is_writable_dir(shared) {
        return shared.join(APP_NAME);
    }
    match std::env::var_os("HOME") {
        Some(home) => PathBuf::from(home).join("Applications").join(APP_NAME),
        None => shared.join(APP_NAME),
    }
}

fn is_writable_dir(directory: &Path) -> bool {
    let probe = directory.join(format!(".readfence-write-test-{}", std::process::id()));
    match std::fs::create_dir(&probe) {
        Ok(()) => {
            let _ = std::fs::remove_dir(&probe);
            true
        }
        Err(_) => false,
    }
}

/// The text of the script that replaces a migrated bare binary.
pub fn cli_shim(bundle: &Path) -> String {
    let executable = bundle.join("Contents/MacOS/readfence");
    let quoted = executable.to_string_lossy().replace('\'', r"'\''");
    format!(
        "#!/bin/sh\n\
         # Readfence now lives in {}. This keeps the `readfence` command working.\n\
         exec '{quoted}' \"$@\"\n",
        bundle.display()
    )
}

fn write_cli_shim(at: &Path, bundle: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let staging = at.with_file_name(format!(".readfence-shim-{}", std::process::id()));
    let result = std::fs::write(&staging, cli_shim(bundle))
        .and_then(|()| std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o755)))
        .and_then(|()| std::fs::rename(&staging, at));
    if result.is_err() {
        let _ = std::fs::remove_file(&staging);
    }
    result.map_err(|error| {
        format!(
            "Readfence was installed in {}, but the `readfence` command couldn't be updated: {error}",
            bundle.display()
        )
    })
}

/// Lets Finder, Spotlight and "Open With" see the new bundle right away.
fn register_with_launch_services(bundle: &Path) {
    let lsregister = "/System/Library/Frameworks/CoreServices.framework/Frameworks/\
                      LaunchServices.framework/Support/lsregister";
    let _ = Command::new(lsregister).arg("-f").arg(bundle).status();
}

fn unwritable(directory: &Path, error: &std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::PermissionDenied {
        format!(
            "Readfence can't write to {} without administrator rights. Download the new version instead.",
            directory.display()
        )
    } else {
        format!(
            "couldn't install the update in {}: {error}",
            directory.display()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{cli_shim, enclosing_bundle, install, is_translocated};
    use std::path::{Path, PathBuf};
    use std::process::Command;

    #[test]
    fn finds_the_enclosing_bundle() {
        assert_eq!(
            enclosing_bundle(Path::new(
                "/Applications/Readfence.app/Contents/MacOS/readfence"
            )),
            Some(PathBuf::from("/Applications/Readfence.app"))
        );
        assert_eq!(
            enclosing_bundle(Path::new("/Users/me/.cargo/bin/readfence")),
            None
        );
        assert_eq!(
            enclosing_bundle(Path::new("/tmp/Readfence.app/Contents/Resources/readfence")),
            None
        );
    }

    #[test]
    fn spots_translocated_bundles() {
        assert!(is_translocated(Path::new(
            "/private/var/folders/x/T/AppTranslocation/ABC/d/Readfence.app"
        )));
        assert!(!is_translocated(Path::new("/Applications/Readfence.app")));
    }

    #[test]
    fn shim_execs_the_bundle() {
        let shim = cli_shim(Path::new("/Users/o'neil/Applications/Readfence.app"));
        assert!(shim.starts_with("#!/bin/sh\n"));
        assert!(shim.contains(
            r#"exec '/Users/o'\''neil/Applications/Readfence.app/Contents/MacOS/readfence' "$@""#
        ));
    }

    /// Builds a release-style zip with `ditto` and installs it over an
    /// existing bundle, the way the updater does after downloading.
    #[test]
    fn installs_a_bundle_from_a_release_zip() {
        let root = std::env::temp_dir().join(format!("readfence-bundle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let make_bundle = |at: &Path, marker: &str| {
            std::fs::create_dir_all(at.join("Contents/MacOS")).unwrap();
            std::fs::write(at.join("Contents/MacOS/readfence"), marker).unwrap();
        };

        let source = root.join("source/Readfence.app");
        make_bundle(&source, "new");
        let zip = root.join("release.zip");
        let status = Command::new("/usr/bin/ditto")
            .args(["-c", "-k", "--keepParent"])
            .arg(&source)
            .arg(&zip)
            .status()
            .unwrap();
        assert!(status.success());

        let installed = root.join("Applications/Readfence.app");
        make_bundle(&installed, "old");
        let old_binary = root.join("bin/readfence");
        std::fs::create_dir_all(old_binary.parent().unwrap()).unwrap();
        std::fs::write(&old_binary, "bare binary").unwrap();
        install(&std::fs::read(&zip).unwrap(), &installed, Some(&old_binary)).unwrap();

        assert_eq!(
            std::fs::read_to_string(installed.join("Contents/MacOS/readfence")).unwrap(),
            "new"
        );
        let leftovers: Vec<_> = std::fs::read_dir(root.join("Applications"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(leftovers, vec![std::ffi::OsString::from("Readfence.app")]);
        assert_eq!(
            std::fs::read_to_string(&old_binary).unwrap(),
            cli_shim(&installed)
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
