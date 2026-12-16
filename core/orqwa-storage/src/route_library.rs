//! The public route library's catalogue (ADR 0102, R346): the routes Velorbit's repository
//! lists for every rider to find and ride, kept on the rider's computer as it last arrived so
//! that it can be browsed offline.
//!
//! The catalogue lists what is needed to choose a route, not the route itself: a route's track
//! comes from where it lives (Ride with GPS) when a rider chooses to ride it. Readers ignore the
//! fields they do not know, so a later Velorbit can add some without leaving older ones behind;
//! only a change in what a known field means raises [`FORMAT`].

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::course::CourseCountry;

/// The catalogue format this Velorbit reads and writes.
pub const FORMAT: u32 = 1;

/// How Velorbit prepares a route's figures for the catalogue: raised when that changes, so the
/// next sync prepares every route again. 1: the steepest grade over 100 m of road.
/// 2: the file's hills where the terrain is coarse (R409). 3: past the cliffs there (R410).
pub const PREPARATION: u32 = 3;

/// The folder under the data directory that holds the library's copy.
const DIR: &str = "library";
/// The catalogue as it arrived.
const CATALOGUE: &str = "routes.json";
/// When it was last asked for, and the tag it came with.
const STATE: &str = "state.json";

/// The library's catalogue.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Catalogue {
    /// Its format, [`FORMAT`] when written by this Velorbit.
    pub format: u32,
    /// Collections whose routes the library takes in as their owners add them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<Source>,
    /// Routes of the sources the maintainer left out (e.g. walks), by id, so that they are not
    /// offered again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<String>,
    /// The routes, by id.
    #[serde(default)]
    pub routes: Vec<LibraryRoute>,
}

/// A collection whose owner shares all its rides with the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    /// The link to it, with its privacy code where it is shared by link.
    pub link: String,
}

/// How a route runs between its start and its finish.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// It ends where it starts, by another way.
    Loop,
    /// It turns and comes back the same way.
    OutAndBack,
    /// It ends somewhere else.
    PointToPoint,
}

/// A route in the library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryRoute {
    /// Where it comes from and which it is there, as a course prepared from it records it
    /// ([`crate::course::Manifest::source`]): `rwgps:<route id>` or `rwgps:trip-<ride id>`.
    pub id: String,
    /// Its page, for the rider to open and for Velorbit to fetch its track from.
    pub link: String,
    /// Its name.
    pub name: String,
    /// Who made it, as they show themselves where it lives.
    #[serde(default)]
    pub creator: String,
    /// Its length in metres.
    pub length_m: f64,
    /// Its total climbing in metres.
    pub elevation_gain_m: f64,
    /// Its steepest climbing gradient in percent.
    pub max_grade_percent: f64,
    /// The countries it passes, in the order it reaches them.
    #[serde(default)]
    pub countries: Vec<CourseCountry>,
    /// The region it starts in, e.g. `Cataluña`; empty if not known.
    #[serde(default)]
    pub region: String,
    /// The town it starts in, e.g. `Girona`; empty if not known.
    #[serde(default)]
    pub place: String,
    /// How it runs; `None` if not known.
    #[serde(default)]
    pub shape: Option<Shape>,
    /// Fingerprint of the route as Velorbit prepares it, to find the rider's rides of it.
    #[serde(default)]
    pub route_key: Option<String>,
    /// Where it starts, latitude and longitude, which places its track on the map (R408);
    /// `None` in an entry from before it was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<[f64; 2]>,
    /// Thinned track for its card: metres east/north of the start.
    #[serde(default)]
    pub track: Vec<[f32; 2]>,
    /// Thinned elevation profile: (distance m, elevation m).
    #[serde(default)]
    pub profile: Vec<[f32; 2]>,
    /// When it joined the library, as a calendar date, `YYYY-MM-DD`.
    pub added: String,
    /// The version of it the figures were made from, as where it lives tells it, so that they
    /// are made again when it changes there.
    #[serde(default)]
    pub revision: String,
    /// The [`PREPARATION`] its figures were made with; 0 for one from before it was recorded.
    #[serde(default)]
    pub prepared_with: u32,
    /// The names of the sources' collections it is in where it lives, e.g. `France 2024`;
    /// empty for a route suggested on its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collections: Vec<String>,
}

impl LibraryRoute {
    /// When it joined the library, in seconds since the Unix epoch; 0 for a date not read.
    #[must_use]
    pub fn added_unix_s(&self) -> u64 {
        unix_days(&self.added).map_or(0, |days| days * 86_400)
    }
}

/// Days since the Unix epoch of a `YYYY-MM-DD` date on or after it.
fn unix_days(date: &str) -> Option<u64> {
    let mut parts = date.splitn(3, '-').map(str::parse::<i64>);
    let (Some(Ok(year)), Some(Ok(month)), Some(Ok(day))) =
        (parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Howard Hinnant's days-from-civil.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let of_cycle = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    u64::try_from(era * 146_097 + of_cycle - 719_468).ok()
}

/// The `YYYY-MM-DD` date of `time`.
#[must_use]
pub fn date_of(time: SystemTime) -> String {
    let days = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400);
    let days = i64::try_from(days).unwrap_or(0) + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The catalogue in `bytes`, as it arrives or is kept.
///
/// # Errors
/// When it is not a catalogue.
pub fn parse(bytes: &[u8]) -> Result<Catalogue, serde_json::Error> {
    serde_json::from_slice(bytes)
}

/// The catalogue as the repository keeps it: one route a line apart, by id, so that a change
/// to the library reads as the routes it changes.
///
/// # Errors
/// Never in practice: a catalogue always serialises.
pub fn to_json(catalogue: &Catalogue) -> Result<String, serde_json::Error> {
    let mut sorted = catalogue.clone();
    sorted.routes.sort_by(|a, b| a.id.cmp(&b.id));
    sorted.skipped.sort();
    sorted.skipped.dedup();
    let mut text = serde_json::to_string_pretty(&sorted)?;
    text.push('\n');
    Ok(text)
}

/// When the catalogue was last asked for and the tag its copy came with.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// When it was last asked for, answered or not, in seconds since the Unix epoch.
    #[serde(default)]
    pub checked_unix_s: u64,
    /// The `ETag` the kept copy came with.
    #[serde(default)]
    pub tag: Option<String>,
}

impl State {
    /// How long ago it was last asked for at `now`; `None` if never.
    #[must_use]
    pub fn since_checked(&self, now: SystemTime) -> Option<Duration> {
        if self.checked_unix_s == 0 {
            return None;
        }
        let checked = SystemTime::UNIX_EPOCH + Duration::from_secs(self.checked_unix_s);
        Some(now.duration_since(checked).unwrap_or_default())
    }
}

fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join(DIR)
}

/// The kept catalogue; `None` if there is none, or none this Velorbit can read.
#[must_use]
pub fn load(data_dir: &Path) -> Option<Catalogue> {
    let bytes = std::fs::read(dir(data_dir).join(CATALOGUE)).ok()?;
    parse(&bytes).ok()
}

/// Keeps `bytes`, a catalogue as it arrived, in place of the copy before.
///
/// # Errors
/// On file system errors.
pub fn keep(data_dir: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_atomically(&dir(data_dir).join(CATALOGUE), bytes)
}

/// When the catalogue was last asked for; the default if never.
#[must_use]
pub fn state(data_dir: &Path) -> State {
    std::fs::read(dir(data_dir).join(STATE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Remembers when the catalogue was last asked for.
///
/// # Errors
/// On file system errors.
pub fn set_state(data_dir: &Path, state: &State) -> std::io::Result<()> {
    let text = serde_json::to_vec(state).map_err(std::io::Error::other)?;
    write_atomically(&dir(data_dir).join(STATE), &text)
}

fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = path.with_extension("part");
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("orqwa-library-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn route(id: &str) -> LibraryRoute {
        LibraryRoute {
            id: id.to_owned(),
            link: format!("https://ridewithgps.com/routes/{id}"),
            name: "Rocacorba".to_owned(),
            creator: "Yu".to_owned(),
            length_m: 71_400.0,
            elevation_gain_m: 1025.0,
            max_grade_percent: 14.0,
            countries: Vec::new(),
            region: "Cataluña".to_owned(),
            place: "Girona".to_owned(),
            shape: Some(Shape::Loop),
            route_key: None,
            start: Some([41.98311, 2.82493]),
            track: vec![[0.0, 0.0], [10.0, 5.0]],
            profile: vec![[0.0, 70.0], [71_400.0, 70.0]],
            added: "2026-12-07".to_owned(),
            revision: "1758897271".to_owned(),
            prepared_with: 1,
            collections: Vec::new(),
        }
    }

    #[test]
    fn a_later_catalogue_s_new_fields_leave_its_routes_readable() {
        let text = r#"{"format":1,"surfaces":["paved"],"routes":[{"id":"rwgps:1",
            "link":"https://ridewithgps.com/routes/1","name":"Sa Calobra","length_m":10.0,
            "elevation_gain_m":680.0,"max_grade_percent":11.0,"added":"2026-12-07",
            "surface":"paved","video":{"url":"x"}}]}"#;

        let catalogue = parse(text.as_bytes()).unwrap();

        assert_eq!(catalogue.routes.len(), 1);
        assert_eq!(catalogue.routes[0].name, "Sa Calobra");
        assert_eq!(catalogue.routes[0].shape, None);
        assert_eq!(catalogue.routes[0].start, None);
    }

    #[test]
    fn the_repository_s_copy_lists_routes_by_id_one_change_at_a_time() {
        let catalogue = Catalogue {
            format: FORMAT,
            sources: Vec::new(),
            skipped: vec!["rwgps:trip-9".to_owned(), "rwgps:trip-9".to_owned()],
            routes: vec![route("rwgps:2"), route("rwgps:1")],
        };

        let text = to_json(&catalogue).unwrap();

        assert!(text.find("rwgps:1").unwrap() < text.find("rwgps:2").unwrap());
        assert_eq!(text.matches("rwgps:trip-9").count(), 1);
        assert!(text.ends_with("}\n"));
        assert_eq!(parse(text.as_bytes()).unwrap().routes[0], route("rwgps:1"));
    }

    #[test]
    fn the_kept_copy_and_when_it_was_asked_for_outlast_a_restart() {
        let data = temp_dir("kept");
        assert_eq!(load(&data), None);
        assert_eq!(state(&data).since_checked(SystemTime::now()), None);

        keep(&data, br#"{"format":1,"routes":[]}"#).unwrap();
        let checked = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        set_state(
            &data,
            &State {
                checked_unix_s: 1_000_000,
                tag: Some("\"v1\"".to_owned()),
            },
        )
        .unwrap();

        assert_eq!(load(&data).unwrap().format, 1);
        let state = state(&data);
        assert_eq!(state.tag.as_deref(), Some("\"v1\""));
        assert_eq!(
            state.since_checked(checked + Duration::from_secs(60)),
            Some(Duration::from_secs(60))
        );
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn dates_count_days_from_the_epoch_both_ways() {
        for date in ["1970-01-01", "2000-02-29", "2026-12-07", "2027-03-01"] {
            let days = unix_days(date).unwrap();
            let time = SystemTime::UNIX_EPOCH + Duration::from_secs(days * 86_400);
            assert_eq!(date_of(time), date);
        }
        assert_eq!(unix_days("2026-12-07"), Some(20_794));
        assert_eq!(route("rwgps:1").added_unix_s(), 20_794 * 86_400);
        assert_eq!(unix_days("7 Dec"), None);
        assert_eq!(unix_days("2026-13-01"), None);
    }
}
