//! Group rides planned ahead (R425): `group-rides.json` next to `computer.toml`, not in the data
//! directory. Riders may share that between computers (R30), and each would open the lobby.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::profiles::{ProfileError, write_atomically};

/// The file's name, in the directory of `computer.toml`.
pub const FILE: &str = "group-rides.json";

/// The file. A later format is left alone rather than read wrongly and overwritten.
#[derive(Serialize, Deserialize)]
struct Stored<R> {
    format: u32,
    rides: R,
}

const FORMAT: u32 = 1;

/// A planned ride, of the rider's own or a friend's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedRide {
    /// The plan's identifier, in hexadecimal.
    pub id: String,
    /// The profile it belongs to.
    pub profile: String,
    /// Raised with every change by the organizer.
    pub revision: u32,
    /// The start, in seconds since the Unix epoch.
    pub start_unix_s: u64,
    /// The organizer's name.
    pub organizer: String,
    /// The course's or workout's name.
    pub activity: String,
    /// The course's key, in hexadecimal, if the ride has a course.
    #[serde(default)]
    pub course_key: Option<String>,
    /// The organizer called it off; listed until removed.
    #[serde(default)]
    pub cancelled: bool,
    /// What only one side of the plan knows.
    pub side: Side,
}

/// Whose ride it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// The rider organizes it.
    Organizer {
        /// The course's file.
        #[serde(default)]
        course: Option<PathBuf>,
        /// The workout's id in the library.
        #[serde(default)]
        workout: Option<String>,
        /// Where everyone rides, by its stable key.
        mode: String,
        /// Whether to look up internet addresses.
        lookup: bool,
        /// The friends who answered, in the order of their first answers.
        #[serde(default)]
        friends: Vec<Friend>,
    },
    /// A friend organizes it.
    Friend {
        /// This rider's identifier in answers to this plan, in hexadecimal.
        rider: String,
        /// This rider's answer, once given.
        #[serde(default)]
        answer: Option<Answered>,
        /// Who joins, as the organizer's plan named them.
        #[serde(default)]
        riders: Vec<String>,
    },
}

/// A friend who answered the organizer's plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Friend {
    /// Their identifier in answers to this plan, in hexadecimal.
    pub id: String,
    /// Their name.
    pub name: String,
    /// What they answered.
    pub answer: Answered,
}

/// An answer, which counts only for the start it was given for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answered {
    /// Whether they join.
    pub going: bool,
    /// The start answered for, in seconds since the Unix epoch.
    pub start_unix_s: u64,
}

/// The rides planned on this computer; none without a file.
///
/// # Errors
/// If the file cannot be read or is of another format: saving over it would lose the plans.
pub fn load(file: &Path) -> Result<Vec<PlannedRide>, ProfileError> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let stored: Stored<serde_json::Value> =
        serde_json::from_str(&text).map_err(std::io::Error::other)?;
    if stored.format != FORMAT {
        return Err(std::io::Error::other("planned rides of a newer velo^orbit").into());
    }
    Ok(serde_json::from_value(stored.rides).map_err(std::io::Error::other)?)
}

/// Writes the rides planned on this computer.
///
/// # Errors
/// On file system errors.
pub fn save(file: &Path, rides: &[PlannedRide]) -> Result<(), ProfileError> {
    let stored = Stored {
        format: FORMAT,
        rides,
    };
    let text = serde_json::to_string_pretty(&stored).map_err(std::io::Error::other)?;
    write_atomically(file, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("velorbit-planned-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(FILE)
    }

    fn ride(side: Side) -> PlannedRide {
        PlannedRide {
            id: "01".repeat(16),
            profile: "ann".into(),
            revision: 1,
            start_unix_s: 1_798_800_000,
            organizer: "Ann".into(),
            activity: "Hawk Hill".into(),
            course_key: None,
            cancelled: false,
            side,
        }
    }

    #[test]
    fn planned_rides_are_kept_across_restarts() {
        let file = file("kept");
        assert_eq!(load(&file).unwrap(), []);
        let answer = Answered {
            going: true,
            start_unix_s: 1_798_800_000,
        };
        let rides = [
            ride(Side::Organizer {
                course: Some("/courses/hawk.oqc".into()),
                workout: None,
                mode: "internet".into(),
                lookup: true,
                friends: vec![Friend {
                    id: "02".repeat(16),
                    name: "Ben".into(),
                    answer,
                }],
            }),
            ride(Side::Friend {
                rider: "03".repeat(16),
                answer: Some(answer),
                riders: vec!["Ben".into()],
            }),
        ];
        save(&file, &rides).unwrap();
        assert_eq!(load(&file).unwrap(), rides);
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_broken_or_newer_file_is_reported_rather_than_taken_for_no_plans() {
        let file = file("broken");
        for text in ["{broken", r#"{"format": 2, "rides": {"new": true}}"#] {
            std::fs::write(&file, text).unwrap();
            assert!(load(&file).is_err(), "{text}");
        }
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
}
