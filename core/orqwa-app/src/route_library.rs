//! The public route library (R346, ADR 0102): routes the Velorbit repository lists for every
//! rider, shown in Courses beside the rider's own as a second collection, searched, filtered
//! and sorted the same way. Its catalogue is downloaded when the rider first opens it, then
//! again at most once a day while they use it, and kept for offline browsing. A route is fetched
//! from where it lives only when the rider rides it, and from then on is also one of their own.
//!
//! Riders contribute through the repository: Velorbit opens a prefilled GitHub issue, which
//! the repository's workflow turns into a change to the catalogue for the maintainer to accept.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use orqwa_domain::route_source::RouteLink;
use orqwa_routes::Route;
use orqwa_storage::course::{CourseCountry, FORMAT_VERSION, Manifest};
use orqwa_storage::route_library::{self as stored, Catalogue, State};
pub use orqwa_storage::route_library::{LibraryRoute, Shape};
use orqwa_update::{Fetched, UpdateError};
use tracing::warn;

use crate::failure::{Failure, Kind};
use crate::{App, AppEvent, CourseEntry, JobResult, PREVIEW_POINTS, library, thin, view};

/// How often the catalogue is asked for again while the rider uses it.
pub const CHECK_EVERY: Duration = Duration::from_hours(24);
/// The platform the library's routes come from, as connected apps name it.
pub const PLATFORM: &str = "rwgps";
/// Where riders suggest a route or report a problem with one.
const ISSUES: &str = "https://github.com/hanlexon/velorbit/issues/new";
/// A recorded ride slower than this while moving, in km/h, was on foot (R346): a walk or a
/// hike, never a road ride, however steep.
pub const WALKING_KMH: f64 = 8.0;
/// A collection's rides shorter than this, in metres, stay out of the library (R368): the way to
/// the café or the start of a ride, recorded along with a trip.
pub const SHORTEST_M: f64 = 10_000.0;

/// What recording devices name an activity other than a ride: `Menton Running`.
const OTHER_SPORTS: [&str; 4] = ["running", "walking", "hiking", "swimming"];

/// Whether the route or recorded ride `facts` tell of is no bike ride (R346, R368), which the
/// library leaves out: recorded slower than anyone rides for long, named after another sport
/// by the device that recorded it, or planned for other sports only.
#[must_use]
pub fn is_no_ride(facts: &orqwa_upload::rwgps::PageFacts) -> bool {
    let slow = facts.moving_kmh.is_some_and(|kmh| kmh < WALKING_KMH);
    let name = facts.name.trim().to_lowercase();
    let named = facts.moving_kmh.is_some()
        && OTHER_SPORTS
            .iter()
            .any(|sport| name.split_whitespace().next_back() == Some(sport));
    let planned = !facts.activities.is_empty()
        && !facts
            .activities
            .iter()
            .any(|activity| activity.starts_with("cycling"));
    slow || named || planned
}

/// Whether a ride of `length_m` metres is too short to come into the library with its
/// collection (R368).
#[must_use]
pub fn is_too_short(length_m: f64) -> bool {
    length_m < SHORTEST_M
}

/// What the app knows of the library.
pub(crate) struct LibraryState {
    /// Where the catalogue is asked for: the repository, except in tests.
    pub(crate) source: String,
    /// The catalogue kept, once read.
    catalogue: Option<Arc<Catalogue>>,
    /// Whether the kept copy was read from disk yet.
    read: bool,
    /// A request is under way.
    pub(crate) busy: bool,
    /// When the library was last looked at in this run, by the rider or the daily check;
    /// `None` until the rider opens it, so that Velorbit never asks for it unasked before.
    looked: Option<Instant>,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self {
            source: orqwa_update::ROUTE_LIBRARY.to_owned(),
            catalogue: None,
            read: false,
            busy: false,
            looked: None,
        }
    }
}

/// A finished request for the catalogue.
#[derive(Debug)]
pub(crate) struct Done {
    asked: bool,
    result: Result<Fetched, UpdateError>,
}

#[cfg(test)]
impl Done {
    /// A changed catalogue that came on its own.
    pub(crate) fn changed(body: String) -> Self {
        let (body, tag) = (body.into_bytes(), None);
        let result = Ok(Fetched::Changed { body, tag });
        Self {
            asked: false,
            result,
        }
    }
}

impl App {
    /// The kept catalogue, read from disk the first time.
    fn catalogue(&mut self) -> Option<Arc<Catalogue>> {
        if !self.route_library.read {
            self.route_library.read = true;
            self.route_library.catalogue = stored::load(&self.data_dir).map(Arc::new);
        }
        self.route_library.catalogue.clone()
    }

    /// Asks for the library's catalogue in the background, unless it was asked for in the last
    /// [`CHECK_EVERY`] and the rider did not ask (`asked`); whether it does. The rider opening
    /// the library counts as looking at it: from then on it is asked for daily while Velorbit
    /// runs. [`AppEvent::RouteLibraryUpdated`] follows a new catalogue, or one the rider asked
    /// for; [`AppEvent::RouteLibraryFailed`] a failure the rider asked about or with no copy
    /// kept.
    pub fn refresh_route_library(&mut self, asked: bool) -> bool {
        self.route_library.looked = Some(Instant::now());
        if self.route_library.busy {
            return false;
        }
        let state = stored::state(&self.data_dir);
        let recent = state
            .since_checked(SystemTime::now())
            .is_some_and(|since| since < CHECK_EVERY);
        if !asked && (recent || self.ride.is_some()) && self.catalogue().is_some() {
            return false;
        }
        self.route_library.busy = true;
        let source = self.route_library.source.clone();
        // A tag without the copy it names would leave the rider without one.
        let tag = self.catalogue().and(state.tag);
        let tx = self.jobs_tx.clone();
        self.runtime.spawn(async move {
            let result = orqwa_update::fetch_if_changed(&source, tag.as_deref()).await;
            let _ = tx.send(JobResult::Library(Done { asked, result }));
        });
        true
    }

    /// Asks again once a day while the rider uses the library, never during a ride.
    pub(crate) fn poll_route_library(&mut self) {
        if self
            .route_library
            .looked
            .is_some_and(|looked| looked.elapsed() >= CHECK_EVERY)
            && self.ride.is_none()
        {
            self.refresh_route_library(false);
        }
    }

    /// Takes in what the request for the catalogue brought.
    pub(crate) fn route_library_done(&mut self, done: Done) -> Option<AppEvent> {
        self.route_library.busy = false;
        let Done { asked, result } = done;
        let before = self.catalogue();
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let failed = |error: String| {
            warn!(%error, "cannot get the route library");
            (asked || before.is_none())
                .then(|| AppEvent::RouteLibraryFailed(Failure::new(Kind::RouteLibrary, error)))
        };
        let (catalogue, tag) = match result {
            Ok(Fetched::Changed { body, tag }) => match stored::parse(&body) {
                Ok(catalogue) => {
                    if let Err(error) = stored::keep(&self.data_dir, &body) {
                        warn!(%error, "cannot keep the route library");
                    }
                    (Arc::new(catalogue), tag)
                }
                Err(error) => return failed(error.to_string()),
            },
            Ok(Fetched::Unchanged) => match &before {
                Some(catalogue) => (Arc::clone(catalogue), stored::state(&self.data_dir).tag),
                None => return failed("no catalogue came".to_owned()),
            },
            Err(error) => return failed(error.to_string()),
        };
        let state = State {
            checked_unix_s: now,
            tag,
        };
        if let Err(error) = stored::set_state(&self.data_dir, &state) {
            warn!(%error, "cannot remember when the route library was checked");
        }
        // The first copy brings nothing new: it is the library.
        let new = before.as_ref().map_or(0, |before| {
            catalogue
                .routes
                .iter()
                .filter(|route| !before.routes.iter().any(|old| old.id == route.id))
                .count()
        });
        let changed = before.as_ref() != Some(&catalogue);
        self.route_library.catalogue = Some(Arc::clone(&catalogue));
        if changed {
            // Routes may have moved, or be placed on the map only now.
            self.card_maps.ask_anew();
        }
        (asked || changed).then(|| AppEvent::RouteLibraryUpdated {
            routes: catalogue.routes.len(),
            new,
        })
    }

    /// Whether the library's catalogue is kept on this computer, to browse.
    pub fn has_route_library(&mut self) -> bool {
        self.catalogue().is_some()
    }

    /// Whether the catalogue is being asked for.
    #[must_use]
    pub fn route_library_busy(&self) -> bool {
        self.route_library.busy
    }

    /// The library as Courses shows it (R346), for `query` as for the rider's own courses:
    /// each route with the time the rider is estimated to take, and when they last rode it,
    /// a course prepared from it counting as it.
    pub fn route_library(&mut self, query: &library::CourseQuery) -> library::Gallery {
        let Some(catalogue) = self.catalogue() else {
            return library::Gallery::default();
        };
        let ridden = self.last_ridden();
        let courses = self.courses();
        let routes = catalogue
            .routes
            .iter()
            .map(|route| {
                let entry = course_entry(route);
                let estimated = self.card_estimate(&entry);
                let own = courses
                    .iter()
                    .find(|course| course.manifest.source.as_deref() == Some(route.id.as_str()));
                let last_ridden = [
                    route.route_key.as_ref(),
                    own.and_then(|c| c.manifest.route_key.as_ref()),
                ]
                .into_iter()
                .flatten()
                .filter_map(|key| ridden.get(key).copied())
                .max();
                library::LibraryCourse {
                    entry,
                    estimated,
                    last_ridden,
                    in_progress: own.is_some_and(|c| self.course_continuation(c).is_some()),
                    keywords: [&route.place, &route.region, &route.creator]
                        .into_iter()
                        .chain(&route.collections)
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .join(" "),
                    collections: route.collections.clone(),
                }
            })
            .collect();
        library::gallery(routes, query, self.profile.profile.units)
    }

    /// The library's collections the rider's course made from `source` is in (R368); none for
    /// any other course.
    pub(crate) fn library_collections(&mut self, source: Option<&str>) -> Vec<String> {
        let Some((id, catalogue)) = source.zip(self.catalogue()) else {
            return Vec::new();
        };
        catalogue
            .routes
            .iter()
            .find(|route| route.id == id)
            .map(|route| route.collections.clone())
            .unwrap_or_default()
    }

    /// The library's route `id`, as its catalogue lists it.
    pub fn library_route(&mut self, id: &str) -> Option<LibraryRoute> {
        self.catalogue()?
            .routes
            .iter()
            .find(|route| route.id == id)
            .cloned()
    }

    /// The link to fetch the library's route `id` with, as a pasted one would be (R341).
    pub fn library_route_link(&mut self, id: &str) -> Option<RouteLink> {
        let route = self.library_route(id)?;
        self.route_link(PLATFORM, &route.link)
    }

    /// The rider's course prepared from the library's route `id`, if they have one: riding it
    /// again opens that.
    #[must_use]
    pub fn library_course(&self, id: &str) -> Option<PathBuf> {
        self.courses()
            .into_iter()
            .find(|course| course.manifest.source.as_deref() == Some(id))
            .map(|course| course.path)
    }

    /// The page that shares the rider's course at `path` with the library (R346): a new issue
    /// in the repository with the link to the route it was prepared from filled in. `None` for
    /// a course not prepared from a route on [`PLATFORM`], or one the library lists already.
    pub fn library_share_page(&mut self, path: &std::path::Path) -> Option<String> {
        let course = self.courses().into_iter().find(|c| c.path == path)?;
        let source = course.manifest.source?;
        let id = source.strip_prefix(PLATFORM)?.strip_prefix(':')?;
        if self.library_route(&source).is_some() {
            return None;
        }
        let link = orqwa_upload::rwgps::page_url(&RouteLink {
            id: id.to_owned(),
            privacy_code: None,
        })?;
        Some(suggest_page(&link))
    }
}

/// The page that suggests a route for the library (R346), with `link` filled in if not empty.
#[must_use]
pub fn suggest_page(link: &str) -> String {
    let mut page = format!("{ISSUES}?template=library-route.yml&labels=library");
    if !link.is_empty() {
        page.push_str("&link=");
        page.push_str(&encode(link));
    }
    page
}

/// The page that reports a problem with the library's route `id` and `name` (R346).
#[must_use]
pub fn report_page(id: &str, name: &str) -> String {
    format!(
        "{ISSUES}?template=library-problem.yml&labels=library&route={}&title={}",
        encode(id),
        encode(&format!("Library: {name}"))
    )
}

/// `text` for a URL's query: everything but unreserved characters percent-encoded.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// A library route as a course card shows it: its id as path, its figures in the manifest.
fn course_entry(route: &LibraryRoute) -> CourseEntry {
    CourseEntry {
        path: PathBuf::from(&route.id),
        manifest: Manifest {
            format: FORMAT_VERSION,
            generator: String::new(),
            name: route.name.clone(),
            length_m: route.length_m,
            elevation_gain_m: route.elevation_gain_m,
            max_grade_percent: route.max_grade_percent,
            created_unix_s: route.added_unix_s(),
            attribution: Vec::new(),
            route_key: route.route_key.clone(),
            track: route.track.clone(),
            profile: route.profile.clone(),
            video: None,
            countries: Some(route.countries.clone()),
            map_detail: Vec::new(),
            source: Some(route.id.clone()),
        },
        world: None,
    }
}

/// What the library tells of a route beyond the route itself.
#[derive(Debug, Clone, Default)]
pub struct About {
    /// Its id, `rwgps:<id>` or `rwgps:trip-<id>`.
    pub id: String,
    /// Its page.
    pub link: String,
    /// Its name.
    pub name: String,
    /// Who made it.
    pub creator: String,
    /// The town and region it starts in.
    pub place: String,
    /// The region it starts in.
    pub region: String,
    /// How it runs, as the site names it: `loop`, `out_and_back` or `point_to_point`.
    pub shape: String,
    /// Its version where it lives.
    pub revision: String,
    /// When it joined the library, `YYYY-MM-DD`.
    pub added: String,
    /// The collections it is in where it lives.
    pub collections: Vec<String>,
}

/// The catalogue entry of `route`, prepared as Velorbit prepares a route to ride it, with
/// what `about` tells and the countries it passes (R346).
#[must_use]
pub fn catalogue_entry(route: &Route, countries: Vec<CourseCountry>, about: About) -> LibraryRoute {
    let shape = match about.shape.as_str() {
        "loop" => Some(Shape::Loop),
        "out_and_back" => Some(Shape::OutAndBack),
        "point_to_point" => Some(Shape::PointToPoint),
        _ => None,
    };
    LibraryRoute {
        id: about.id,
        link: about.link,
        name: about.name,
        creator: about.creator,
        length_m: route.length().0.round(),
        elevation_gain_m: route.elevation_gain().0.round(),
        max_grade_percent: (route.max_grade().0 * 10.0).round() / 10.0,
        countries,
        region: about.region,
        place: about.place,
        shape,
        route_key: Some(route.key()),
        start: Some(start_of(route.origin())),
        track: rounded(&view::track(route, PREVIEW_POINTS)),
        profile: rounded(&view::elevation_profile(route, PREVIEW_POINTS)),
        added: about.added,
        revision: about.revision,
        prepared_with: orqwa_storage::route_library::PREPARATION,
        collections: about.collections,
    }
}

/// Where a route starts, as the catalogue keeps it: to about a metre, as its track is.
#[must_use]
pub fn start_of((lat, lon): (f64, f64)) -> [f64; 2] {
    [lat, lon].map(|degrees| (degrees * 1e5).round() / 1e5)
}

/// `points` thinned as a course card's are, to the metre: enough for a card, and the
/// catalogue stays small.
fn rounded(points: &[(f64, f64)]) -> Vec<[f32; 2]> {
    thin(points)
        .into_iter()
        .map(|[x, y]| [x.round(), y.round()])
        .collect()
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};

    use super::*;
    use crate::tests::temp_dir;

    fn route(id: &str, name: &str, km: f64, gain: f64) -> LibraryRoute {
        LibraryRoute {
            id: id.to_owned(),
            link: format!(
                "https://ridewithgps.com/trips/{}",
                id.trim_start_matches("rwgps:trip-")
            ),
            name: name.to_owned(),
            creator: "Yu".to_owned(),
            length_m: km * 1000.0,
            elevation_gain_m: gain,
            max_grade_percent: 9.0,
            countries: vec![CourseCountry {
                code: "ES".to_owned(),
                names: [("en".to_owned(), "Spain".to_owned())].into(),
            }],
            region: "Illes Balears".to_owned(),
            place: "Sóller".to_owned(),
            shape: Some(Shape::OutAndBack),
            route_key: None,
            start: None,
            track: vec![[0.0, 0.0], [100.0, 100.0]],
            #[allow(clippy::cast_possible_truncation)] // a test's whole kilometres and metres
            profile: vec![[0.0, 10.0], [(km * 1000.0) as f32, 10.0 + gain as f32]],
            added: "2026-12-07".to_owned(),
            revision: "1".to_owned(),
            prepared_with: 1,
            collections: Vec::new(),
        }
    }

    fn catalogue(routes: Vec<LibraryRoute>) -> String {
        stored::to_json(&Catalogue {
            format: stored::FORMAT,
            sources: Vec::new(),
            skipped: Vec::new(),
            routes,
        })
        .unwrap()
    }

    /// A stand-in for the repository answering each request with the next of `answers`, and
    /// telling the requests it was sent.
    fn repository(
        answers: Vec<(&'static str, String)>,
    ) -> (String, std::sync::mpsc::Receiver<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let site = format!("http://{}/routes.json", listener.local_addr().unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for (head, body) in answers {
                let (mut socket, _) = listener.accept().unwrap();
                let mut request = [0; 4096];
                let read = socket.read(&mut request).unwrap();
                let _ = tx.send(String::from_utf8_lossy(&request[..read]).to_lowercase());
                let reply = format!(
                    "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(reply.as_bytes()).unwrap();
            }
        });
        (site, rx)
    }

    fn app(
        name: &str,
        answers: Vec<(&'static str, String)>,
    ) -> (App, std::sync::mpsc::Receiver<String>) {
        let dir = temp_dir(name);
        let mut app = App::new(dir.join("data"), dir.join("cache")).unwrap();
        let (site, requests) = repository(answers);
        app.route_library.source = site;
        (app, requests)
    }

    fn settle(app: &mut App) -> Vec<AppEvent> {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut events = Vec::new();
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
            events.extend(app.update(Duration::from_millis(10)));
            if !app.route_library.busy {
                return events;
            }
        }
        panic!("the library's request never finished");
    }

    fn names(gallery: &library::Gallery) -> Vec<String> {
        gallery
            .groups
            .iter()
            .flat_map(|group| &group.cards)
            .map(|card| card.summary.entry.manifest.name.clone())
            .collect()
    }

    #[test]
    fn the_library_arrives_when_first_opened_and_is_kept_for_offline_browsing() {
        let first = catalogue(vec![
            route("rwgps:trip-1", "Sa Calobra", 74.0, 2029.0),
            route("rwgps:trip-2", "Port de Pollença", 56.0, 953.0),
        ]);
        let (mut app, _requests) = app("library-first", vec![("200 OK\r\nETag: \"a\"", first)]);
        assert!(!app.has_route_library());
        assert_eq!(app.route_library(&library::CourseQuery::default()).total, 0);

        assert!(app.refresh_route_library(false));
        let events = settle(&mut app);

        assert!(
            matches!(
                events.as_slice(),
                [AppEvent::RouteLibraryUpdated { routes: 2, new: 0 }]
            ),
            "{events:?}"
        );
        let gallery = app.route_library(&library::CourseQuery::default());
        assert_eq!(names(&gallery), ["Port de Pollença", "Sa Calobra"]);
        let data = app.data_dir.clone();
        app.shutdown();
        assert_eq!(stored::load(&data).unwrap().routes.len(), 2, "kept offline");
        assert_eq!(stored::state(&data).tag.as_deref(), Some("\"a\""));
    }

    #[test]
    fn the_library_is_asked_for_once_a_day_unless_the_rider_asks() {
        let one = catalogue(vec![route("rwgps:trip-1", "Sa Calobra", 74.0, 2029.0)]);
        let two = catalogue(vec![
            route("rwgps:trip-1", "Sa Calobra", 74.0, 2029.0),
            route("rwgps:trip-3", "Cap de Formentor", 40.0, 700.0),
        ]);
        let (mut app, requests) = app(
            "library-daily",
            vec![
                ("200 OK\r\nETag: \"a\"", one),
                ("304 Not Modified", String::new()),
                ("200 OK\r\nETag: \"b\"", two),
            ],
        );
        assert!(app.refresh_route_library(false));
        settle(&mut app);

        assert!(!app.refresh_route_library(false), "not again the same day");
        assert!(app.refresh_route_library(true), "asked");
        let unchanged = settle(&mut app);
        assert!(app.refresh_route_library(true));
        let grown = settle(&mut app);

        assert!(
            matches!(
                unchanged.as_slice(),
                [AppEvent::RouteLibraryUpdated { routes: 1, new: 0 }]
            ),
            "the rider asked, so is told: {unchanged:?}"
        );
        assert!(
            matches!(
                grown.as_slice(),
                [AppEvent::RouteLibraryUpdated { routes: 2, new: 1 }]
            ),
            "{grown:?}"
        );
        let asked: Vec<String> = requests.try_iter().collect();
        assert!(!asked[0].contains("if-none-match"));
        assert!(asked[1].contains("if-none-match: \"a\""), "{}", asked[1]);
        app.shutdown();
    }

    #[test]
    fn a_failure_is_told_only_when_asked_or_with_nothing_to_browse() {
        let one = catalogue(vec![route("rwgps:trip-1", "Sa Calobra", 74.0, 2029.0)]);
        let (mut app, _requests) = app(
            "library-failure",
            vec![
                ("500 Oops", String::new()),
                ("200 OK", one),
                ("200 OK", "not a catalogue".to_owned()),
                ("500 Oops", String::new()),
            ],
        );
        app.refresh_route_library(false);
        let nothing_yet = settle(&mut app);
        app.refresh_route_library(false);
        settle(&mut app);
        app.refresh_route_library(true);
        let broken = settle(&mut app);
        stored::set_state(&app.data_dir, &State::default()).unwrap();
        app.refresh_route_library(false);
        let quiet = settle(&mut app);

        let told = |events: &[AppEvent]| matches!(events, [AppEvent::RouteLibraryFailed(f)] if f.kind == Kind::RouteLibrary);
        assert!(told(&nothing_yet), "{nothing_yet:?}");
        assert!(told(&broken), "{broken:?}");
        assert!(
            quiet.is_empty(),
            "unasked, with a copy to browse: {quiet:?}"
        );
        assert_eq!(
            names(&app.route_library(&library::CourseQuery::default())),
            ["Sa Calobra"],
            "a broken catalogue never replaces a good one"
        );
        app.shutdown();
    }

    #[test]
    fn runs_hikes_and_swims_are_no_rides_but_a_slow_climb_is() {
        use orqwa_upload::rwgps::PageFacts;
        let recorded = |name: &str, kmh: f64| PageFacts {
            name: name.to_owned(),
            moving_kmh: Some(kmh),
            ..PageFacts::default()
        };
        let planned = |activities: &[&str]| PageFacts {
            name: "Tiger Leaping Gorge".to_owned(),
            activities: activities.iter().map(|&a| a.to_owned()).collect(),
            ..PageFacts::default()
        };
        assert!(is_no_ride(&recorded("09/28/25", 4.2)));
        assert!(is_no_ride(&recorded("Menton Running", 11.5)));
        assert!(is_no_ride(&recorded("Menton Open Water Swimming", 3.4)));
        assert!(!is_no_ride(&recorded(
            "Le Bourg-d'Oisans Road Cycling",
            8.6
        )));
        assert!(!is_no_ride(&recorded("Running late to Nice", 22.0)));
        assert!(is_no_ride(&planned(&["walking:hiking"])));
        assert!(!is_no_ride(&planned(&["cycling:road", "walking:hiking"])));
        // Not told: the maintainer sees it in review.
        assert!(!is_no_ride(&planned(&[])));
    }

    #[test]
    fn rides_of_a_collection_under_ten_kilometres_stay_out() {
        assert!(is_too_short(9_080.0));
        assert!(!is_too_short(10_000.0));
        assert!(!is_too_short(14_962.0));
    }

    #[test]
    fn collections_group_the_library_and_the_rider_s_courses_made_from_it() {
        let dir = temp_dir("library-collections");
        let mut ventoux = route("rwgps:trip-1", "Ventoux", 88.0, 1904.0);
        ventoux.collections = vec!["France 2024".to_owned()];
        let text = catalogue(vec![
            ventoux,
            route("rwgps:trip-2", "Sa Calobra", 74.0, 2029.0),
        ]);
        stored::keep(&dir.join("data"), text.as_bytes()).unwrap();
        let mut app = App::new(dir.join("data"), dir.join("cache")).unwrap();

        let grouped = app.route_library(&library::CourseQuery {
            view: library::View {
                group: library::GroupKey::Collection,
                ..library::View::default()
            },
            ..library::CourseQuery::default()
        });
        let labels: Vec<&str> = grouped.groups.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(labels, ["France 2024", ""]);
        let searched = app.route_library(&library::CourseQuery {
            search: "france 2024".to_owned(),
            ..library::CourseQuery::default()
        });
        assert_eq!(names(&searched), ["Ventoux"]);
        assert_eq!(
            app.library_collections(Some("rwgps:trip-1")),
            ["France 2024"]
        );
        assert_eq!(app.library_collections(None), Vec::<String>::new());
        app.shutdown();
    }

    #[test]
    fn the_library_is_searched_by_place_and_creator_and_filtered_as_courses_are() {
        let dir = temp_dir("library-search");
        let mut girona = route("rwgps:trip-4", "Rocacorba", 71.0, 1025.0);
        girona.place = "Girona".to_owned();
        girona.region = "Cataluña".to_owned();
        let text = catalogue(vec![
            route("rwgps:trip-1", "Sa Calobra", 74.0, 2029.0),
            route("rwgps:trip-2", "Pla de Mallorca", 30.0, 60.0),
            girona,
        ]);
        stored::keep(&dir.join("data"), text.as_bytes()).unwrap();
        let mut app = App::new(dir.join("data"), dir.join("cache")).unwrap();

        let search = |app: &mut App, words: &str| {
            names(&app.route_library(&library::CourseQuery {
                search: words.to_owned(),
                ..library::CourseQuery::default()
            }))
        };
        assert_eq!(search(&mut app, "girona"), ["Rocacorba"]);
        assert_eq!(search(&mut app, "cataluña"), ["Rocacorba"]);
        assert_eq!(
            search(&mut app, "SÓLLER"),
            ["Pla de Mallorca", "Sa Calobra"]
        );
        assert_eq!(search(&mut app, "yu").len(), 3);
        let mountains = app.route_library(&library::CourseQuery {
            terrains: vec![library::Terrain::Mountainous],
            ..library::CourseQuery::default()
        });
        assert_eq!(names(&mountains), ["Sa Calobra"]);
        let unridden = app.route_library(&library::CourseQuery {
            unridden: true,
            ..library::CourseQuery::default()
        });
        assert_eq!(unridden.total, 3);
        assert_eq!(names(&unridden).len(), 3, "none ridden yet");
        let card = &mountains.groups[0].cards[0].summary;
        assert!(card.estimated.is_some(), "estimated for this rider");
        assert_eq!(card.entry.manifest.source.as_deref(), Some("rwgps:trip-1"));
        assert_eq!(
            app.library_route("rwgps:trip-1").map(|r| r.place),
            Some("Sóller".to_owned())
        );
        app.shutdown();
    }

    #[test]
    fn a_library_route_is_fetched_by_its_link_as_a_pasted_one() {
        let dir = temp_dir("library-link");
        let mut private = route("rwgps:5", "Shared", 10.0, 10.0);
        private.link = "https://ridewithgps.com/routes/5?privacy_code=Ab".to_owned();
        let text = catalogue(vec![route("rwgps:trip-9", "Ride", 10.0, 10.0), private]);
        stored::keep(&dir.join("data"), text.as_bytes()).unwrap();
        let mut app = App::new(dir.join("data"), dir.join("cache")).unwrap();

        let trip = app.library_route_link("rwgps:trip-9").unwrap();
        let shared = app.library_route_link("rwgps:5").unwrap();

        assert_eq!(trip.id, "trip-9");
        assert_eq!(shared.id, "5");
        assert_eq!(shared.privacy_code.as_deref(), Some("Ab"));
        assert_eq!(app.library_course("rwgps:trip-9"), None, "not ridden yet");
        app.shutdown();
    }

    #[test]
    fn suggestions_and_reports_open_the_repository_s_forms_filled_in() {
        assert_eq!(
            suggest_page("https://ridewithgps.com/routes/5?privacy_code=A b"),
            "https://github.com/hanlexon/velorbit/issues/new?template=library-route.yml\
             &labels=library&link=https%3A%2F%2Fridewithgps.com%2Froutes%2F5%3Fprivacy_code%3DA%20b"
        );
        assert_eq!(
            suggest_page(""),
            "https://github.com/hanlexon/velorbit/issues/new?template=library-route.yml&labels=library"
        );
        assert_eq!(
            report_page("rwgps:trip-1", "Sóller"),
            "https://github.com/hanlexon/velorbit/issues/new?template=library-problem.yml\
             &labels=library&route=rwgps%3Atrip-1&title=Library%3A%20S%C3%B3ller"
        );
    }
}
