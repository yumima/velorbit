//! A ride's pictures (R366, R432): shots of the world taken on the way, without the HUD, and the
//! summary card the app draws once the ride is saved. Both are kept beside the ride's FIT file
//! and saved together for the rider to add to the post, as platforms take no pictures with an
//! uploaded activity.

use std::path::{Path, PathBuf};

use orqwa_domain::units::Meters;
use orqwa_routes::{Climb, LocalProjection, Route};
use orqwa_storage::rides;

/// How far round the route's start and finish the card hides it at the least, in a straight line:
/// as far as Strava's privacy zones commonly reach. Along the road would not do, as a winding
/// street can end near where it began.
const HIDDEN: Meters = Meters(500.0);
/// How far the middle of what is hidden lies from the start or finish itself, from and to. With the
/// home in the middle, the line's two loose ends on a round trip would lie as far from it, and so
/// give it away.
const ASIDE: (f64, f64) = (150.0, 350.0);

/// The stretch of `route` the summary card shows, from and to along it: without its ends near
/// where it starts and finishes, often the rider's home, which Strava's privacy zones hide on
/// the activity's map but not in its pictures. `None` for a route that never leaves them.
#[must_use]
pub fn shown(route: &Route) -> Option<(Meters, Meters)> {
    let projection = LocalProjection::for_route(route);
    let points = route.points();
    let place = |p: &orqwa_routes::RoutePoint| projection.project(p.lat, p.lon);
    let aside = aside(&route.key());
    let hidden = HIDDEN.0 + ASIDE.1;
    let ends = [points.first()?, points.last()?].map(|end| {
        let (e, n) = place(end);
        (e + aside.0, n + aside.1)
    });
    let clear = |p: &&orqwa_routes::RoutePoint| {
        let (e, n) = place(p);
        ends.iter()
            .all(|end| (e - end.0).hypot(n - end.1) >= hidden)
    };
    let from = points.iter().find(clear)?.distance;
    let to = points.iter().rev().find(clear)?.distance;
    (from.0 < to.0).then_some((from, to))
}

/// How far east and north the hidden circles of the route `key` lie off its start and finish: the
/// same every time, or several cards of a route would tell, and from a key made of the whole
/// route, which its card does not show.
fn aside(key: &str) -> (f64, f64) {
    // FNV-1a, whose outcome stays the same across Rust versions, unlike the standard hasher's.
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    let share = |bits: u64| f64::from(u16::try_from(bits & 0xffff).unwrap_or_default()) / 65_536.0;
    let angle = share(hash >> 16) * std::f64::consts::TAU;
    let distance = ASIDE.0 + (ASIDE.1 - ASIDE.0) * share(hash >> 40);
    (distance * angle.cos(), distance * angle.sin())
}

/// Where along a route of `length` with `climbs` the ride's shot is taken: the top of its
/// biggest climb, the view a rider stops for, or halfway along a route without one.
#[must_use]
pub fn spot(length: Meters, climbs: &[Climb]) -> Meters {
    climbs
        .iter()
        .max_by(|a, b| a.gain.0.total_cmp(&b.gain.0))
        .map_or(Meters(length.0 / 2.0), |climb| climb.end)
}

/// The views a ride's shots of the world are taken from, as their files are named: behind the
/// rider or as they look on, through their eyes, and from the drone.
pub const VIEWS: [&str; 3] = ["scene", "rider", "drone"];

/// Where the ride `fit`'s pictures are kept: its shots in the order of [`VIEWS`], then its card.
#[must_use]
pub fn paths(fit: &Path) -> Vec<PathBuf> {
    VIEWS
        .iter()
        .map(|view| rides::view_path(fit, view))
        .chain([rides::card_path(fit)])
        .collect()
}

/// The ride `fit`'s pictures that exist, in the order of [`paths`].
#[must_use]
pub fn of(fit: &Path) -> Vec<PathBuf> {
    paths(fit)
        .into_iter()
        .filter(|path| path.is_file())
        .collect()
}

/// The names the pictures of the ride exported as `fit_name` (a name from
/// [`rides::export_file_name`]) take beside it, in the order of [`paths`]: "Furka - scene.jpg" to
/// "Furka - card.png".
#[must_use]
pub fn export_names(fit_name: &str) -> Vec<String> {
    let stem = fit_name.strip_suffix(".fit").unwrap_or(fit_name);
    VIEWS
        .iter()
        .map(|view| format!("{stem} - {view}.jpg"))
        .chain([format!("{stem} - card.png")])
        .collect()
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

    /// A route through `places`, metres east and north of 46° N 7° E, with a point every 50 m.
    async fn route_through(places: &[(f64, f64)]) -> Route {
        use std::fmt::Write as _;
        let mut xml = String::from("<gpx><trk><trkseg>");
        for leg in places.windows(2) {
            let ((e0, n0), (e1, n1)) = (leg[0], leg[1]);
            let mut along = 0.0;
            while along < 1.0 {
                let (e, n) = (e0 + (e1 - e0) * along, n0 + (n1 - n0) * along);
                let lat = 46.0 + n / 111_195.0;
                let lon = 7.0 + e / (111_195.0 * 46f64.to_radians().cos());
                let _ = write!(
                    xml,
                    r#"<trkpt lat="{lat}" lon="{lon}"><ele>500</ele></trkpt>"#
                );
                along += 50.0 / (e1 - e0).hypot(n1 - n0);
            }
        }
        xml.push_str("</trkseg></trk></gpx>");
        Route::from_gpx(&xml, None).await.unwrap()
    }

    /// The nearest the shown stretch's ends come to the route's start and finish.
    fn nearest_end(route: &Route) -> f64 {
        let (from, to) = shown(route).unwrap();
        let projection = LocalProjection::for_route(route);
        let at = |d: Meters| {
            let p = route.position(d);
            projection.project(p.lat, p.lon)
        };
        let ends = [at(Meters(0.0)), at(route.length())];
        [at(from), at(to)]
            .iter()
            .flat_map(|p| ends.iter().map(move |e| (p.0 - e.0).hypot(p.1 - e.1)))
            .fold(f64::INFINITY, f64::min)
    }

    #[tokio::test]
    async fn the_card_hides_the_route_near_its_start_and_finish() {
        let there = route_through(&[(0.0, 0.0), (5_000.0, 0.0)]).await;
        let (from, to) = shown(&there).unwrap();
        assert!((500.0..=1_250.0).contains(&from.0), "{from:?}");
        let hidden = there.length().0 - to.0;
        assert!((500.0..=1_250.0).contains(&hidden), "{hidden}");
        assert!(nearest_end(&there) >= 499.0);
    }

    #[tokio::test]
    async fn a_start_that_winds_round_the_house_is_hidden_until_it_is_well_away() {
        // 800 m of road that ends 200 m from the door, then away.
        let winding = route_through(&[
            (0.0, 0.0),
            (300.0, 0.0),
            (300.0, 200.0),
            (0.0, 200.0),
            (0.0, 6_000.0),
        ])
        .await;
        assert!(shown(&winding).unwrap().0.0 > 1_000.0);
        assert!(nearest_end(&winding) >= 499.0);
    }

    #[tokio::test]
    async fn a_finish_near_the_start_hides_both_from_either_end() {
        // Home again by another road, stopping 400 m short of the door.
        let round = route_through(&[
            (0.0, 0.0),
            (3_000.0, 0.0),
            (3_000.0, 3_000.0),
            (0.0, 3_000.0),
            (0.0, 400.0),
        ])
        .await;
        assert!(nearest_end(&round) >= 499.0);
    }

    #[tokio::test]
    async fn how_far_the_loose_ends_lie_from_the_home_tells_nothing() {
        // Round trips from one door, out north or south and home from the east.
        let mut all = Vec::new();
        for side in [-4_000.0, -3_500.0, -3_000.0, 3_000.0, 3_500.0, 4_000.0] {
            let round = route_through(&[
                (0.0, 0.0),
                (0.0, side),
                (4_000.0, side),
                (4_000.0, 0.0),
                (0.0, 0.0),
            ])
            .await;
            let (from, to) = shown(&round).unwrap();
            assert_eq!(shown(&round), Some((from, to)), "the same on every card");
            let away = [from.0, round.length().0 - to.0];
            assert!(away.iter().all(|d| *d >= 499.0), "{away:?}");
            all.extend(away);
        }
        let (least, most) = all
            .iter()
            .fold((f64::INFINITY, 0.0_f64), |(l, m), &d| (l.min(d), m.max(d)));
        assert!(most - least > 250.0, "{all:?}");
    }

    #[tokio::test]
    async fn a_route_that_stays_near_its_start_is_not_shown_at_all() {
        let block = route_through(&[(0.0, 0.0), (300.0, 0.0), (300.0, 300.0), (0.0, 10.0)]).await;
        assert_eq!(shown(&block), None);
    }

    #[test]
    fn the_pictures_go_by_the_ride_and_export_by_its_title() {
        let dir = std::env::temp_dir().join(format!("orqwa-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fit = dir.join("orqwa-20261209-211900.fit");
        assert_eq!(of(&fit), Vec::<PathBuf>::new());
        // Velorbit 0.9.4's card has the whole route on it.
        rides::save_picture(&rides::whole_route_card_path(&fit), b"old").unwrap();
        assert_eq!(of(&fit), Vec::<PathBuf>::new());
        rides::save_picture(&rides::card_path(&fit), b"png").unwrap();
        assert_eq!(of(&fit), [dir.join("orqwa-20261209-211900.summary.png")]);
        rides::save_picture(&rides::view_path(&fit, "drone"), b"jpg").unwrap();
        assert_eq!(
            of(&fit),
            [
                dir.join("orqwa-20261209-211900.drone.jpg"),
                dir.join("orqwa-20261209-211900.summary.png")
            ]
        );
        assert_eq!(
            export_names("Page Mill.fit"),
            [
                "Page Mill - scene.jpg",
                "Page Mill - rider.jpg",
                "Page Mill - drone.jpg",
                "Page Mill - card.png"
            ]
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
