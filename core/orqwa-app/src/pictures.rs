//! A ride's pictures (R366): a shot of the world taken on the way, without the HUD, and the
//! summary card the app draws once the ride is saved. Both are kept beside the ride's FIT file
//! and saved together for the rider to add to the post, as platforms take no pictures with an
//! uploaded activity.

use std::path::{Path, PathBuf};

use orqwa_domain::units::Meters;
use orqwa_routes::Climb;
use orqwa_storage::rides;

/// Where along a route of `length` with `climbs` the ride's shot is taken: the top of its
/// biggest climb, the view a rider stops for, or halfway along a route without one.
#[must_use]
pub fn spot(length: Meters, climbs: &[Climb]) -> Meters {
    climbs
        .iter()
        .max_by(|a, b| a.gain.0.total_cmp(&b.gain.0))
        .map_or(Meters(length.0 / 2.0), |climb| climb.end)
}

/// The ride `fit`'s pictures that exist: its shot, then its card.
#[must_use]
pub fn of(fit: &Path) -> Vec<PathBuf> {
    [rides::scene_path(fit), rides::card_path(fit)]
        .into_iter()
        .filter(|path| path.is_file())
        .collect()
}

/// The names the pictures of the ride exported as `fit_name` (a name from
/// [`rides::export_file_name`]) take beside it: "Furka - scene.jpg", "Furka - card.png".
#[must_use]
pub fn export_names(fit_name: &str) -> [String; 2] {
    let stem = fit_name.strip_suffix(".fit").unwrap_or(fit_name);
    [format!("{stem} - scene.jpg"), format!("{stem} - card.png")]
}

#[cfg(test)]
mod tests {
    use super::*;
    use orqwa_domain::units::GradePercent;
    use orqwa_routes::ClimbCategory;

    fn climb(end: f64, gain: f64) -> Climb {
        Climb {
            start: Meters(end - 1_000.0),
            end: Meters(end),
            gain: Meters(gain),
            average_grade: GradePercent(gain / 10.0),
            category: ClimbCategory::Cat4,
        }
    }

    #[test]
    fn the_shot_is_taken_on_top_of_the_biggest_climb_else_halfway() {
        let climbs = [
            climb(3_000.0, 80.0),
            climb(9_000.0, 240.0),
            climb(15_000.0, 120.0),
        ];
        assert_eq!(spot(Meters(20_000.0), &climbs), Meters(9_000.0));
        assert_eq!(spot(Meters(20_000.0), &[]), Meters(10_000.0));
    }

    #[test]
    fn the_pictures_go_by_the_ride_and_export_by_its_title() {
        let dir = std::env::temp_dir().join(format!("orqwa-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fit = dir.join("orqwa-20261209-211900.fit");
        assert_eq!(of(&fit), Vec::<PathBuf>::new());
        rides::save_picture(&rides::card_path(&fit), b"png").unwrap();
        assert_eq!(of(&fit), [dir.join("orqwa-20261209-211900.card.png")]);
        rides::save_picture(&rides::scene_path(&fit), b"jpg").unwrap();
        assert_eq!(
            of(&fit),
            [
                dir.join("orqwa-20261209-211900.scene.jpg"),
                dir.join("orqwa-20261209-211900.card.png")
            ]
        );
        assert_eq!(
            export_names("Page Mill.fit"),
            ["Page Mill - scene.jpg", "Page Mill - card.png"]
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
