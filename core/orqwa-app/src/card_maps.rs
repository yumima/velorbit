//! The maps the course cards are drawn on when no course is loaded (R408): a library route has
//! none, and a course prepared earlier may carry a picture that is out of date. A card asks for
//! its map as it comes into view; the maps are made one at a time in the background, never
//! during a ride, and the front end draws each once into a picture that is kept: a course's in
//! its file, a library route's in the cache.

use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use orqwa_osm::Osm;
use orqwa_routes::LocalProjection;
use orqwa_storage::course;
use orqwa_storage::route_library::LibraryRoute;
use orqwa_world::course_map::{CourseMap, Frame};
use tracing::warn;

use crate::authored::WorldRoute;
use crate::{App, AppEvent, JobResult, import};

/// The folder in the cache with the library routes' pictures.
const DIR: &str = "library-maps";
/// How the library's pictures are drawn: raised when they are to be drawn anew.
const STYLE: u32 = 1;
/// How long after a card's map was asked for it may be asked for again, as when the computer
/// was offline: the gallery asks each time it is built, on every letter of a search.
const AGAIN_AFTER: Duration = Duration::from_mins(1);
/// The most points a card's line is drawn with; a recorded ride has tens of thousands.
const LINE_POINTS: usize = 2000;

/// The map of a card, ready to draw under its route.
#[derive(Debug)]
pub struct CardMap {
    /// The course's path or the library route's id.
    pub id: String,
    /// What tells the route it was made of from another that takes its place meanwhile, for
    /// [`App::keep_card_map`].
    pub source: String,
    /// The land around the route.
    pub map: CourseMap,
    /// The route's track, in the map's coordinates.
    pub track: Vec<(f64, f64)>,
    /// A library route's elevation profile (distance, elevation), for its line's colours
    /// (R347); empty for a course, whose line is drawn in one colour.
    pub profile: Vec<[f32; 2]>,
}

/// The maps asked for and the one made last.
#[derive(Default)]
pub(crate) struct CardMaps {
    wanted: VecDeque<String>,
    /// When each was last asked for.
    asked: HashMap<String, Instant>,
    /// One is being made.
    busy: bool,
    ready: Option<Box<CardMap>>,
}

impl CardMaps {
    /// Lets every card ask again at once.
    pub(crate) fn ask_anew(&mut self) {
        self.asked.clear();
    }

    fn want(&mut self, id: &str) {
        if !self.wanted.iter().any(|wanted| wanted == id) {
            self.wanted.push_back(id.to_owned());
        }
    }
}

/// What a card's map is made from.
enum Source {
    Course(PathBuf),
    Route(Box<LibraryRoute>),
}

/// Tells the course at `path` from another put in its place; `None` if it is gone.
fn course_key(path: &Path) -> Option<String> {
    course::route_checksum(path).map(|checksum| format!("{checksum:08x}"))
}

fn track_of(route: &LibraryRoute) -> Vec<(f64, f64)> {
    route
        .track
        .iter()
        .map(|&[east, north]| (f64::from(east), f64::from(north)))
        .collect()
}

/// Tells `route` from what it was before: one that starts, runs or climbs elsewhere now has
/// another key.
fn route_key(route: &LibraryRoute) -> String {
    let mut hasher = DefaultHasher::new();
    STYLE.hash(&mut hasher);
    route.id.hash(&mut hasher);
    for degrees in route.start.iter().flatten() {
        degrees.to_bits().hash(&mut hasher);
    }
    for metres in route.track.iter().chain(&route.profile).flatten() {
        metres.to_bits().hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

/// Where the picture of `route` is kept.
fn picture_path(cache_dir: &Path, route: &LibraryRoute) -> PathBuf {
    cache_dir
        .join(DIR)
        .join(route_key(route))
        .with_extension("png")
}

/// At most [`LINE_POINTS`] of `track`, evenly picked, with its last.
fn thinned(track: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let step = track.len().div_ceil(LINE_POINTS - 1).max(1);
    let mut line: Vec<_> = track.iter().copied().step_by(step).collect();
    if !(track.len().saturating_sub(1)).is_multiple_of(step) {
        line.extend(track.last());
    }
    line
}

impl App {
    /// Asks for the map to draw the card `id` on: the path of a course whose picture is
    /// outdated, or the id of a library route without one. [`AppEvent::CardMapReady`] follows;
    /// nothing does where no map can be had, or for one asked for a moment ago.
    pub fn want_card_map(&mut self, id: &str) {
        let maps = &mut self.card_maps;
        if maps
            .asked
            .get(id)
            .is_some_and(|asked| asked.elapsed() < AGAIN_AFTER)
        {
            return;
        }
        maps.asked.insert(id.to_owned(), Instant::now());
        maps.want(id);
    }

    /// Makes the next map asked for, one at a time and never during a ride.
    pub(crate) fn poll_card_maps(&mut self) {
        while !self.card_maps.busy && self.ride.is_none() {
            let Some(id) = self.card_maps.wanted.pop_front() else {
                return;
            };
            let Some(source) = self.card_map_source(&id) else {
                continue;
            };
            self.card_maps.busy = true;
            let tx = self.jobs_tx.clone();
            let cache = self.cache_dir.clone();
            let online = self.online_course_maps;
            self.runtime.spawn(async move {
                let found = make(id, source, &cache, online).await;
                let _ = tx.send(JobResult::CardMap(found.map(Box::new)));
            });
        }
    }

    /// What the map of the card `id` is made from; `None` if it has its picture by now, or is
    /// nowhere on the map.
    fn card_map_source(&mut self, id: &str) -> Option<Source> {
        if let Some(route) = self.library_route(id) {
            let missing = route.start.is_some() && !picture_path(&self.cache_dir, &route).exists();
            return missing.then(|| Source::Route(Box::new(route)));
        }
        let path = PathBuf::from(id);
        // A world's pictures are its author's (R282).
        if WorldRoute::parse(&path).is_some() || !Self::course_preview_outdated(&path) {
            return None;
        }
        let manifest = course::read_manifest(&path).ok()?;
        manifest
            .video
            .is_none_or(|video| video.located)
            .then_some(Source::Course(path))
    }

    pub(crate) fn card_map_found(&mut self, found: Option<Box<CardMap>>) -> Option<AppEvent> {
        self.card_maps.busy = false;
        self.card_maps.ready = found;
        self.card_maps
            .ready
            .as_ref()
            .map(|ready| AppEvent::CardMapReady(ready.id.clone()))
    }

    /// The map [`AppEvent::CardMapReady`] told of for the card `id`, once.
    pub fn take_card_map(&mut self, id: &str) -> Option<CardMap> {
        self.card_maps
            .ready
            .take_if(|ready| ready.id == id)
            .map(|ready| *ready)
    }

    /// The map picture kept for the library's route `id`, the PNG the app drew.
    pub fn library_picture(&mut self, id: &str) -> Option<Vec<u8>> {
        let route = self.library_route(id)?;
        std::fs::read(picture_path(&self.cache_dir, &route)).ok()
    }

    /// Keeps `png`, the picture the app drew of the [`CardMap`] made of `source` for the card
    /// `id`, and gives the picture the card is to show: this one, or the one the course got on
    /// its own page meanwhile. `None` if the card is gone, or now another route's: that one's
    /// map is made next. A picture that cannot be kept is shown all the same and drawn again
    /// another time; nobody asked for it, so it fails quietly.
    pub fn keep_card_map(&mut self, id: &str, source: &str, png: &[u8]) -> Option<Vec<u8>> {
        let route = self.library_route(id);
        let path = PathBuf::from(id);
        let now = match &route {
            Some(route) => route_key(route),
            None => course_key(&path)?,
        };
        if now != source {
            self.card_maps.want(id);
            return None;
        }
        if let Some(route) = route {
            self.keep_library_picture(&route, png);
        } else if !Self::course_preview_outdated(&path) {
            return Self::course_preview(&path);
        } else if let Err(error) = course::set_preview(&path, png) {
            warn!(%error, "cannot keep a course's map picture");
        }
        Some(png.to_vec())
    }

    fn keep_library_picture(&self, route: &LibraryRoute, png: &[u8]) {
        let path = picture_path(&self.cache_dir, route);
        let partial = path.with_extension("part");
        let kept = std::fs::create_dir_all(self.cache_dir.join(DIR))
            .and_then(|()| std::fs::write(&partial, png))
            .and_then(|()| std::fs::rename(&partial, &path));
        if let Err(error) = kept {
            warn!(%error, "cannot keep a library route's map picture");
        }
    }
}

/// A route to draw a map around.
struct Drawn {
    projection: LocalProjection,
    /// Its track, in metres of the projection.
    track: Vec<(f64, f64)>,
    profile: Vec<[f32; 2]>,
    /// [`CardMap::source`].
    key: String,
    /// Whether the tiles of its land came with it.
    carried: bool,
}

/// The map of the card `id`, made from `source`: a course's from the tiles its file brought
/// along, else, and for a library route, from the cache or, if `online`, OpenFreeMap. `None`
/// unless every tile is there: the picture is kept, blank areas and all.
async fn make(id: String, source: Source, cache: &Path, online: bool) -> Option<CardMap> {
    let drawn = match source {
        Source::Route(route) => {
            let [lat, lon] = route.start?;
            Drawn {
                projection: LocalProjection::at(lat, lon),
                track: track_of(&route),
                key: route_key(&route),
                profile: route.profile,
                carried: false,
            }
        }
        Source::Course(path) => {
            let cache = cache.to_owned();
            tokio::task::spawn_blocking(move || of_course(&path, &cache))
                .await
                .ok()??
        }
    };
    let land = async |offline| {
        let osm = Osm::new(cache.join("osm")).whole();
        let osm = if offline { osm.offline() } else { osm };
        import::land_map(&drawn.projection, &drawn.track, osm, &mut |_, _, _| {}).await
    };
    let mut map = None;
    if drawn.carried {
        map = land(true).await;
    }
    if map.is_none() {
        map = land(!online).await;
    }
    Some(CardMap {
        id,
        source: drawn.key,
        map: *map?,
        track: thinned(&drawn.track),
        profile: drawn.profile,
    })
}

/// The course at `path` to draw a map around. The tiles of its land go from its file into
/// `cache`: only those, as a course holds far more for its world.
fn of_course(path: &Path, cache: &Path) -> Option<Drawn> {
    let key = course_key(path)?;
    let points = orqwa_routes::track_points(&course::route_gpx(path).ok()?).ok()?;
    let &(lat, lon) = points.first()?;
    let projection = LocalProjection::at(lat, lon);
    let track: Vec<_> = points
        .iter()
        .map(|&(lat, lon)| projection.project(lat, lon))
        .collect();
    let zoom = Frame::around(&track)?.zoom(&projection);
    let tile = orqwa_osm::tile_path(Path::new("osm"), zoom, (0, 0));
    course::unpack_under(path, cache, tile.parent()?.parent()?).ok()?;
    Some(Drawn {
        projection,
        track,
        profile: Vec::new(),
        key,
        carried: !course::preview_lacks_land(path),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route_library::Done;
    use crate::tests::{run_until, temp_dir};
    use orqwa_storage::route_library::{self as stored, Catalogue};

    const ID: &str = "rwgps:1";

    /// An app that lists a 15 km route from Meiringen, which starts at `start`, and has the
    /// tiles of the land around it in its cache, all but one of them empty.
    fn app_with_route(name: &str, start: Option<[f64; 2]>) -> App {
        let dir = temp_dir(name);
        let meiringen = (2141, 1445);
        for tile in (2138..=2145).flat_map(|x| (1442..=1448).map(move |y| (x, y))) {
            let path = orqwa_osm::tile_path(&dir.join("cache/osm"), 12, tile);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let land: &[u8] = if tile == meiringen {
                include_bytes!("../../orqwa-osm/tests/data/12_2141_1445.pbf")
            } else {
                b""
            };
            std::fs::write(&path, land).unwrap();
        }
        let mut route: LibraryRoute = serde_json::from_str(
            r#"{"id":"rwgps:1","link":"https://ridewithgps.com/routes/1","name":"Susten",
                "length_m":15000.0,"elevation_gain_m":680.0,"max_grade_percent":11.0,
                "added":"2026-12-07","track":[[0,0],[3263,-2524],[14700,-3080]]}"#,
        )
        .unwrap();
        route.start = start;
        let catalogue = Catalogue {
            format: stored::FORMAT,
            routes: vec![route],
            ..Catalogue::default()
        };
        let text = stored::to_json(&catalogue).unwrap();
        stored::keep(&dir.join("data"), text.as_bytes()).unwrap();
        App::new(dir.join("data"), dir.join("cache")).unwrap()
    }

    #[test]
    fn a_library_card_gets_the_map_of_its_land_once() {
        let mut app = app_with_route("card-map", Some([46.7277, 8.1872]));
        assert_eq!(app.library_picture(ID), None);

        app.want_card_map(ID);
        run_until(&mut app, |e| *e == AppEvent::CardMapReady(ID.to_owned()));
        let found = app.take_card_map(ID).unwrap();

        assert!(found.map.labels.iter().any(|l| l.name == "Meiringen"));
        assert_eq!(found.track.len(), 3);
        assert!(app.take_card_map(ID).is_none(), "drawn once");

        let shown = app.keep_card_map(ID, &found.source, b"PNG");
        assert_eq!(shown.as_deref(), Some(&b"PNG"[..]));
        assert_eq!(app.library_picture(ID).as_deref(), Some(&b"PNG"[..]));
        assert!(app.card_map_source(ID).is_none(), "it has its picture");
    }

    #[test]
    fn a_route_that_runs_elsewhere_now_gets_another_picture() {
        let mut app = app_with_route("card-map-moved", Some([46.7277, 8.1872]));
        let route = app.library_route(ID).unwrap();
        let mut moved = route.clone();
        moved.track[2] = [14_000.0, -3000.0];

        let cache = Path::new("cache");
        assert_ne!(picture_path(cache, &route), picture_path(cache, &moved));
    }

    #[test]
    fn a_route_listed_without_its_start_has_no_map() {
        let mut app = app_with_route("card-map-nowhere", None);

        app.want_card_map(ID);
        app.poll_card_maps();

        assert!(!app.card_maps.busy);
        assert!(app.card_map_source(ID).is_none());

        // The catalogue that places it arrives while its card is in view.
        let mut route = app.library_route(ID).unwrap();
        route.start = Some([46.7277, 8.1872]);
        let catalogue = Catalogue {
            format: stored::FORMAT,
            routes: vec![route],
            ..Catalogue::default()
        };
        app.route_library_done(Done::changed(stored::to_json(&catalogue).unwrap()));
        app.want_card_map(ID);
        run_until(&mut app, |e| *e == AppEvent::CardMapReady(ID.to_owned()));
    }

    #[test]
    fn a_map_with_tiles_missing_is_not_made() {
        let mut app = app_with_route("card-map-partial", Some([46.7277, 8.1872]));
        let mut route = app.library_route(ID).unwrap();
        route.track.push([60_000.0, 40_000.0]);
        let source = Source::Route(Box::new(route));
        let cache = app.cache_dir.clone();

        let made = app
            .runtime
            .block_on(make(ID.to_owned(), source, &cache, false));

        assert!(made.is_none(), "it would be kept with blank areas");
    }

    #[test]
    fn a_long_recording_is_drawn_with_few_points() {
        let track: Vec<_> = (0..20_001).map(|i| (f64::from(i), 0.0)).collect();

        let line = thinned(&track);

        assert!(line.len() <= LINE_POINTS);
        assert_eq!((line[0], *line.last().unwrap()), (track[0], track[20_000]));
        assert_eq!(thinned(&track[..3]), track[..3]);
    }

    #[test]
    fn a_course_without_a_bright_picture_gets_its_map_unopened() {
        let mut app = app_with_route("card-map-course", None);
        let gpx = app.cache_dir.join("susten.gpx");
        std::fs::write(
            &gpx,
            r#"<gpx><trk><trkseg>
            <trkpt lat="46.7277" lon="8.1872"><ele>595</ele></trkpt>
            <trkpt lat="46.7050" lon="8.2300"><ele>625</ele></trkpt>
            <trkpt lat="46.7000" lon="8.3800"><ele>700</ele></trkpt>
        </trkseg></trk></gpx>"#,
        )
        .unwrap();
        app.load_route(gpx, true);
        let events = run_until(&mut app, |e| matches!(e, AppEvent::CourseAdded(_)));
        let Some(AppEvent::CourseAdded(path)) = events.last().cloned() else {
            unreachable!()
        };
        let id = path.display().to_string();

        app.want_card_map(&id);
        run_until(&mut app, |e| *e == AppEvent::CardMapReady(id.clone()));
        let found = app.take_card_map(&id).unwrap();
        assert!(found.map.labels.iter().any(|l| l.name == "Meiringen"));

        // Another course took its place while the map was drawn.
        assert_eq!(app.keep_card_map(&id, "another", b"WRONG"), None);
        assert!(App::course_preview_outdated(&path), "not given a wrong map");

        let shown = app.keep_card_map(&id, &found.source, b"PNG");
        assert_eq!(shown.as_deref(), Some(&b"PNG"[..]));
        assert!(app.card_map_source(&id).is_none(), "it has its picture");
        // Its own page was first: the card shows that one.
        let shown = app.keep_card_map(&id, &found.source, b"LATE");
        assert_eq!(shown.as_deref(), Some(&b"PNG"[..]));
    }
}
