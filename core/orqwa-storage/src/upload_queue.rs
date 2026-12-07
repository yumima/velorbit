//! A rider's automatic uploads still to go (R336): `profiles/<id>/upload-queue.json`. An
//! upload that could not finish for a passing reason (offline, a sign-in to renew) waits here
//! and is tried again, also after a restart, until it goes up or the platform refuses the ride.
//! Rides are named relative to the data directory where they lie in it, so the queue follows
//! the folder when it syncs to another computer (ADR 0002).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::profiles::{ProfileError, profile_dir, write_atomically};

const QUEUE_FILE: &str = "upload-queue.json";

/// An upload waiting for its turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queued {
    /// The ride's FIT file: relative to the data directory where it lies in it.
    pub fit: PathBuf,
    /// The platform's id.
    pub platform: String,
    /// The ride's name on the platform; empty for the ride's own.
    #[serde(default)]
    pub title: String,
}

impl Queued {
    /// An upload of the ride `fit` in `data_dir` to `platform` as `title`.
    #[must_use]
    pub fn new(data_dir: &Path, fit: &Path, platform: &str, title: &str) -> Self {
        Self {
            fit: fit.strip_prefix(data_dir).unwrap_or(fit).to_owned(),
            platform: platform.to_owned(),
            title: title.to_owned(),
        }
    }

    /// The ride's FIT file on this computer.
    #[must_use]
    pub fn fit_in(&self, data_dir: &Path) -> PathBuf {
        data_dir.join(&self.fit)
    }
}

/// The uploads rider `id` has waiting, oldest first; none if the file is missing or unreadable
/// (a broken queue must not stop the rider's uploads from then on).
#[must_use]
pub fn load(data_dir: &Path, id: &str) -> Vec<Queued> {
    std::fs::read_to_string(profile_dir(data_dir, id).join(QUEUE_FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Writes rider `id`'s waiting uploads; an empty queue removes the file.
///
/// # Errors
/// On file system errors.
pub fn save(data_dir: &Path, id: &str, queue: &[Queued]) -> Result<(), ProfileError> {
    let path = profile_dir(data_dir, id).join(QUEUE_FILE);
    if queue.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        };
    }
    let text = serde_json::to_string_pretty(queue).map_err(std::io::Error::other)?;
    write_atomically(&path, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("velorbit-queue-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("profiles/ann")).unwrap();
        dir
    }

    #[test]
    fn waiting_uploads_are_kept_across_restarts_and_follow_the_data_folder() {
        let dir = data_dir("kept");
        let fit = dir.join("profiles/ann/rides/2026-12-06.fit");
        let queued = Queued::new(&dir, &fit, "strava", "Hawk Hill");

        save(&dir, "ann", std::slice::from_ref(&queued)).unwrap();

        assert_eq!(queued.fit, Path::new("profiles/ann/rides/2026-12-06.fit"));
        assert_eq!(load(&dir, "ann"), std::slice::from_ref(&queued));
        let moved = Path::new("/elsewhere");
        assert_eq!(
            queued.fit_in(moved),
            moved.join("profiles/ann/rides/2026-12-06.fit")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_empty_queue_leaves_no_file_and_a_missing_or_broken_one_is_empty() {
        let dir = data_dir("empty");
        assert_eq!(load(&dir, "ann"), Vec::<Queued>::new());
        save(
            &dir,
            "ann",
            &[Queued::new(&dir, Path::new("/r.fit"), "strava", "")],
        )
        .unwrap();

        save(&dir, "ann", &[]).unwrap();

        assert!(!profile_dir(&dir, "ann").join(QUEUE_FILE).exists());
        std::fs::write(profile_dir(&dir, "ann").join(QUEUE_FILE), "{broken").unwrap();
        assert_eq!(load(&dir, "ann"), Vec::<Queued>::new());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
