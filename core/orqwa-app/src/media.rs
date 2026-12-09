//! Controls the music app the rider listens to (R26), with platform helpers:
//! AppleScript on macOS (Spotify or Music), `playerctl` (MPRIS) on Linux and media keys on
//! Windows. Linux needs `playerctl`; macOS asks for permission to control the chosen app.

use crate::failure::{Failure, Kind};
use std::process::Command;

mod commands;

pub use commands::{MediaCommand, command_line};

/// Sends `command`, waiting for the helper program.
///
/// # Errors
/// A readable message if the system has no way to control music, or no player reacted.
pub fn send(command: MediaCommand) -> Result<(), Failure> {
    let (program, args) = command_line(command)
        .ok_or_else(|| Failure::new(Kind::MusicControl, "music control is not supported here"))?;
    let output = Command::new(&program)
        .args(&args)
        .output()
        .map_err(|e| spawn_failure(&program, &e))?;
    if output.status.success() {
        Ok(())
    } else {
        let error = String::from_utf8_lossy(&output.stderr);
        Err(Failure::new(
            Kind::MusicResponse,
            format!("no music player reacted: {}", error.trim()),
        ))
    }
}

/// Why the helper `program` did not start. Linux distributions do not ship `playerctl` by
/// default, and a missing one is the usual reason music does not answer there: name the fix.
fn spawn_failure(program: &str, error: &std::io::Error) -> Failure {
    let kind = if program == "playerctl" && error.kind() == std::io::ErrorKind::NotFound {
        Kind::Playerctl
    } else {
        Kind::MusicControl
    };
    Failure::new(kind, format!("cannot control music ({program}: {error})"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    #[test]
    fn a_missing_playerctl_says_to_install_it() {
        let missing = spawn_failure("playerctl", &Error::from(ErrorKind::NotFound));
        assert_eq!(missing.kind, Kind::Playerctl);
        assert!(missing.kind.message().contains("apt install playerctl"));
        assert_eq!(
            spawn_failure("playerctl", &Error::from(ErrorKind::PermissionDenied)).kind,
            Kind::MusicControl,
            "installed but not runnable: not a missing package"
        );
        assert_eq!(
            spawn_failure("osascript", &Error::from(ErrorKind::NotFound)).kind,
            Kind::MusicControl
        );
    }
}
