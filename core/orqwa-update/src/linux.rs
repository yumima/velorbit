//! Updating Velorbit's AppImage in place (R268, R343, ADR 0023): the new release's AppImage is
//! copied beside the running one and renamed over it, then started once this Velorbit has quit.
//! Linux lets a running program's file be replaced so; the old one keeps running from its
//! already open copy until it quits.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::UpdateError;

/// The first bytes of every ELF program, an `AppImage` too.
const ELF: &[u8] = b"\x7fELF";

/// The AppImage the running Velorbit was started from, where the rider may replace it.
fn app_image() -> Option<PathBuf> {
    crate::desktop::running_app_image()
}

/// Whether Velorbit can replace its own AppImage: started from one, in a folder it may write.
pub(crate) fn can_install(_app: &Path) -> bool {
    app_image().is_some_and(|image| writable_beside(&image))
}

/// Whether a file can be created beside `image`: the only check that also holds for ACLs,
/// read-only mounts and root.
fn writable_beside(image: &Path) -> bool {
    let Some(parent) = image.parent() else {
        return false;
    };
    let probe = parent.join(format!(".velorbit-probe-{}", std::process::id()));
    if std::fs::write(&probe, b"").is_err() {
        return false;
    }
    let _ = std::fs::remove_file(&probe);
    true
}

/// Puts the AppImage `download` in place of the running one and, with `restart`, starts it once
/// this Velorbit has quit. Until the rename, any failure leaves Velorbit as it was; the running
/// Velorbit goes on from its open copy either way.
pub(crate) fn install(download: &Path, _app: &Path, restart: bool) -> Result<(), UpdateError> {
    let image = app_image().ok_or_else(|| {
        UpdateError::Install("velo^orbit was not started from its AppImage".into())
    })?;
    put_in_place(download, &image)?;
    if restart {
        start_when_quit(&image, std::process::id());
    }
    Ok(())
}

/// Puts `download` in place of `image` and removes the download.
fn put_in_place(download: &Path, image: &Path) -> Result<(), UpdateError> {
    replace(download, image)?;
    let _ = std::fs::remove_file(download);
    Ok(())
}

/// Replaces `image` with the AppImage `download`, through a file beside it renamed into place.
fn replace(download: &Path, image: &Path) -> Result<(), UpdateError> {
    use std::io::Read;
    use std::os::unix::fs::PermissionsExt;
    let failed =
        |what: &str, e: &dyn std::fmt::Display| UpdateError::Install(format!("{what}: {e}"));
    let mut head = [0u8; 4];
    std::fs::File::open(download)
        .and_then(|mut f| f.read_exact(&mut head))
        .map_err(|e| failed("cannot read the update", &e))?;
    if head != ELF {
        return Err(UpdateError::Install("the update is not an AppImage".into()));
    }
    let fresh = image.with_extension("AppImage.new");
    let result = std::fs::copy(download, &fresh)
        .map_err(|e| failed("cannot make room for it", &e))
        .and_then(|_| {
            std::fs::set_permissions(&fresh, std::fs::Permissions::from_mode(0o755))
                .map_err(|e| failed("cannot make it executable", &e))
        })
        .and_then(|()| {
            std::fs::rename(&fresh, image)
                .map_err(|e| failed("cannot put the new velo^orbit in place", &e))
        });
    if result.is_err() {
        let _ = std::fs::remove_file(&fresh);
    }
    result
}

/// Starts `image` once the process `running` has exited. Started at once, the new Velorbit
/// would share the rider's files and the trainer's connection with the one still quitting. The
/// update is in place either way: a rider whose Velorbit does not start again opens it as usual.
fn start_when_quit(image: &Path, running: u32) {
    let start = Command::new("sh")
        .arg("-c")
        .arg("while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec \"$0\"")
        .arg(image)
        .arg(running.to_string())
        .spawn();
    if let Err(error) = start {
        tracing::warn!(%error, "updated, but cannot start velo^orbit again");
    }
}

/// Starts the AppImage, already replaced by an update, once this Velorbit has quit.
pub(crate) fn start_again_when_quit() -> Result<(), UpdateError> {
    let image = app_image().ok_or_else(|| {
        UpdateError::Install("velo^orbit was not started from its AppImage".into())
    })?;
    start_when_quit(&image, std::process::id());
    Ok(())
}

/// Removes what an interrupted update left beside the AppImage.
pub(crate) fn clean_up(_app: &Path) {
    if let Some(image) = app_image() {
        let _ = std::fs::remove_file(image.with_extension("AppImage.new"));
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "velorbit-linux-update-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn an_update_replaces_the_app_image_and_stays_executable() {
        let dir = scratch("replace");
        let image = dir.join("Velorbit.AppImage");
        std::fs::write(&image, b"\x7fELF old").unwrap();
        let download = dir.join("Velorbit-0.9.0.AppImage");
        std::fs::write(&download, b"\x7fELF new").unwrap();

        replace(&download, &image).unwrap();

        assert_eq!(std::fs::read(&image).unwrap(), b"\x7fELF new");
        let mode = std::fs::metadata(&image).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0o111, "it still starts");
        assert!(!image.with_extension("AppImage.new").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_download_that_is_no_app_image_leaves_velorbit_as_it_was() {
        let dir = scratch("refuse");
        let image = dir.join("Velorbit.AppImage");
        std::fs::write(&image, b"\x7fELF old").unwrap();
        let download = dir.join("error-page.html");
        std::fs::write(&download, b"<html>rate limited</html>").unwrap();

        assert!(replace(&download, &image).is_err());

        assert_eq!(std::fs::read(&image).unwrap(), b"\x7fELF old");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
