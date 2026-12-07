//! The rider's routes at a connected app, such as Ride with GPS (R335): listed in Courses to
//! pick from, and fetched as a GPX file for the usual route import. Every request is numbered;
//! the screen keeps the answer to its last one only, so a search typed on does not show the
//! routes of an earlier word.

use std::path::PathBuf;
use std::sync::Arc;

use orqwa_domain::upload::{ActivityUploader, Credentials, UploadError};
use orqwa_upload::{RemoteRoute, RouteCollection, RouteLink};

use crate::failure::{Failure, Kind};
use crate::uploads::{Done, with_credentials};
use crate::{App, AppError, AppEvent, JobResult};

/// The folder in the cache that fetched routes wait in until they are imported.
const FETCHED: &str = "fetched-routes";

/// What is asked of the platform.
enum Ask {
    /// A page of the rider's own routes whose name contains the text.
    Mine { page: u32, name: String },
    /// The rider's collections.
    Collections,
    /// The routes of a collection.
    Collection(String),
    /// A route's track.
    Track(RouteLink),
}

/// What the platform gave.
enum Given {
    Routes {
        routes: Vec<RemoteRoute>,
        collections: Vec<RouteCollection>,
        more: bool,
    },
    Track(Vec<u8>),
}

/// A platform's answer to request `request`, for rider `rider`.
pub(crate) struct Answer {
    request: u64,
    rider: String,
    platform: &'static str,
    /// The route's id, for a track.
    id: String,
    result: Result<Given, UploadError>,
}

impl App {
    /// The active rider's connected apps that keep routes (R335), as `(id, name)`.
    #[must_use]
    pub fn route_platforms(&self) -> Vec<(&'static str, &'static str)> {
        let stored =
            orqwa_storage::accounts::load(&self.data_dir, &self.profile.id).unwrap_or_default();
        self.uploads
            .platforms
            .iter()
            .filter(|u| u.route_source().is_some() && stored.contains_key(u.id()))
            .map(|u| (u.id(), u.name()))
            .collect()
    }

    /// Asks `platform` for page `page` (from 1) of the active rider's routes whose name
    /// contains `name`, in the background: [`AppEvent::RemoteRoutes`] or
    /// [`AppEvent::RemoteRoutesFailed`] follows with the request's number, returned here.
    ///
    /// # Errors
    /// [`AppError::UnknownPlatform`] if `platform` keeps no routes.
    pub fn list_routes(&mut self, platform: &str, page: u32, name: &str) -> Result<u64, AppError> {
        let ask = Ask::Mine {
            page: page.max(1),
            name: name.trim().to_owned(),
        };
        self.ask_routes(platform, String::new(), ask)
    }

    /// Asks `platform` for the active rider's collections of routes, as
    /// [`App::list_routes`] does.
    ///
    /// # Errors
    /// [`AppError::UnknownPlatform`] if `platform` keeps no routes.
    pub fn list_route_collections(&mut self, platform: &str) -> Result<u64, AppError> {
        self.ask_routes(platform, String::new(), Ask::Collections)
    }

    /// Asks `platform` for the routes in the rider's collection `id`, as
    /// [`App::list_routes`] does.
    ///
    /// # Errors
    /// [`AppError::UnknownPlatform`] if `platform` keeps no routes.
    pub fn list_collection_routes(&mut self, platform: &str, id: &str) -> Result<u64, AppError> {
        self.ask_routes(platform, String::new(), Ask::Collection(id.to_owned()))
    }

    /// The route on `platform` that `text`, such as a link the rider pasted, points to.
    #[must_use]
    pub fn route_link(&self, platform: &str, text: &str) -> Option<RouteLink> {
        let uploader = self.uploader(platform).ok()?;
        uploader.route_source()?.route_link(text)
    }

    /// The library's course prepared from the route `link` points to on `platform`, if any
    /// (R335): picking that route again opens it.
    #[must_use]
    pub fn course_from_route(&self, platform: &str, link: &RouteLink) -> Option<PathBuf> {
        let source = format!("{platform}:{}", link.id);
        self.courses()
            .into_iter()
            .find(|c| c.manifest.source.as_deref() == Some(source.as_str()))
            .map(|c| c.path)
    }

    /// Fetches the route `link` points to on `platform` as a GPX file, in the background:
    /// [`AppEvent::RouteFetched`] or [`AppEvent::RemoteRoutesFailed`] follows with the
    /// request's number, returned here.
    ///
    /// # Errors
    /// [`AppError::UnknownPlatform`] if `platform` keeps no routes.
    pub fn fetch_route(&mut self, platform: &str, link: RouteLink) -> Result<u64, AppError> {
        self.ask_routes(platform, link.id.clone(), Ask::Track(link))
    }

    fn ask_routes(&mut self, platform: &str, id: String, ask: Ask) -> Result<u64, AppError> {
        let uploader = self.uploader(platform)?;
        if uploader.route_source().is_none() {
            return Err(AppError::UnknownPlatform);
        }
        self.uploads.route_request += 1;
        let request = self.uploads.route_request;
        let tx = self.jobs_tx.clone();
        let lock = Arc::clone(&self.uploads.accounts);
        let data_dir = self.data_dir.clone();
        let rider = self.profile.id.clone();
        self.runtime.spawn(async move {
            // A single route needs no account where the platform shows routes to anyone
            // (R341); the rider's own lists do. Only accounts read and found without this one
            // count: a file that cannot be read is told.
            let anonymous = matches!(ask, Ask::Track(_)) && {
                let _guard = lock
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                orqwa_storage::accounts::load(&data_dir, &rider)
                    .is_ok_and(|accounts| !accounts.contains_key(uploader.id()))
            };
            let result = if anonymous {
                ask_platform(&*uploader, &mut Credentials::new(), ask).await
            } else {
                with_credentials(&data_dir, &lock, &rider, &*uploader, async |credentials| {
                    ask_platform(&*uploader, credentials, ask).await
                })
                .await
            };
            let _ = tx.send(JobResult::Upload(Box::new(Done::Routes(Answer {
                request,
                rider,
                platform: uploader.id(),
                id,
                result,
            }))));
        });
        Ok(request)
    }

    /// Turns a platform's answer into the event the screen waits for; a track is kept in the
    /// cache as a GPX file for the import.
    pub(crate) fn routes_answered(&mut self, answer: Answer) -> AppEvent {
        let Answer {
            request,
            rider,
            platform,
            id,
            result,
        } = answer;
        let failed = |error: &UploadError, kind: Kind| {
            let name = self.uploader(platform).map_or(platform, |u| u.name());
            let why = match error {
                UploadError::Unreachable(why)
                | UploadError::Unauthorized(why)
                | UploadError::Rejected(why)
                | UploadError::InactiveApplication(why) => why.clone(),
            };
            AppEvent::RemoteRoutesFailed {
                request,
                platform: platform.to_owned(),
                message: Failure::new(kind, error).arg(name).arg(why),
                reconnect: matches!(error, UploadError::Unauthorized(_)),
            }
        };
        match result {
            Ok(Given::Routes {
                routes,
                collections,
                more,
            }) => AppEvent::RemoteRoutes {
                request,
                platform: platform.to_owned(),
                routes,
                collections,
                more,
            },
            Ok(Given::Track(gpx)) => match self.keep_fetched(platform, &id, &gpx) {
                Ok(path) => {
                    self.fetched
                        .insert(path.clone(), format!("{platform}:{id}"));
                    AppEvent::RouteFetched { request, path }
                }
                Err(error) => failed(&UploadError::Rejected(error.to_string()), Kind::FetchRoute),
            },
            Err(error) => {
                if matches!(error, UploadError::Unauthorized(_)) {
                    self.needs_reconnect(&rider, platform);
                }
                // Only a track's request carries a route's id.
                let kind = if id.is_empty() {
                    Kind::RemoteRoutes
                } else {
                    Kind::FetchRoute
                };
                failed(&error, kind)
            }
        }
    }

    /// Writes a fetched route's GPX into the cache, named after the platform and route.
    fn keep_fetched(&self, platform: &str, id: &str, gpx: &[u8]) -> std::io::Result<PathBuf> {
        let dir = self.cache_dir.join(FETCHED);
        std::fs::create_dir_all(&dir)?;
        let safe: String = id
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .take(40)
            .collect();
        let path = dir.join(format!("{platform}-{safe}.gpx"));
        std::fs::write(&path, gpx)?;
        Ok(path)
    }
}

async fn ask_platform(
    uploader: &dyn ActivityUploader,
    credentials: &mut Credentials,
    ask: Ask,
) -> Result<Given, UploadError> {
    let source = uploader
        .route_source()
        .ok_or_else(|| UploadError::Rejected(format!("{} keeps no routes.", uploader.name())))?;
    Ok(match ask {
        Ask::Mine { page, name } => {
            let found = source.routes(credentials, page, &name).await?;
            Given::Routes {
                routes: found.routes,
                collections: Vec::new(),
                more: found.more,
            }
        }
        Ask::Collections => Given::Routes {
            routes: Vec::new(),
            collections: source.collections(credentials).await?,
            more: false,
        },
        Ask::Collection(id) => Given::Routes {
            routes: source.collection_routes(credentials, &id).await?,
            collections: Vec::new(),
            more: false,
        },
        Ask::Track(link) => Given::Track(source.route_gpx(credentials, &link).await?),
    })
}

#[cfg(test)]
mod tests {
    use orqwa_domain::route_source::{RoutePage, RouteSource};
    use orqwa_domain::units::Meters;
    use orqwa_domain::upload::{
        Account, Activity, BoxFuture, Browser, Credentials, Field, Uploaded,
    };
    use orqwa_storage::accounts::{self, StoredAccount};

    use super::*;
    use crate::tests::{run_until, temp_dir};

    const GPX: &str = r#"<gpx><trk><trkseg><trkpt lat="46.9" lon="7.4"/></trkseg></trk></gpx>"#;

    /// A platform that keeps routes for the key `good` and refuses any other.
    struct Routes;

    fn route(id: &str, name: &str) -> RemoteRoute {
        RemoteRoute {
            id: id.to_owned(),
            name: name.to_owned(),
            place: "Bern".to_owned(),
            distance: Meters(12_000.0),
            elevation_gain: Meters(300.0),
            url: format!("https://routes.example/{id}"),
        }
    }

    fn signed_in(credentials: &Credentials) -> Result<(), UploadError> {
        if credentials.get("key").is_some_and(|k| k == "good") {
            Ok(())
        } else {
            Err(UploadError::Unauthorized(
                "Connect Routes again.".to_owned(),
            ))
        }
    }

    impl ActivityUploader for Routes {
        fn id(&self) -> &'static str {
            "routes"
        }
        fn name(&self) -> &'static str {
            "Routes"
        }
        fn fields(&self) -> &'static [Field] {
            &[]
        }
        fn help(&self) -> &'static str {
            ""
        }
        fn help_url(&self) -> &'static str {
            ""
        }
        fn connect(
            &self,
            _: Credentials,
            _: Browser,
        ) -> BoxFuture<'_, Result<Account, UploadError>> {
            Box::pin(async { Err(UploadError::Rejected("not here".to_owned())) })
        }
        fn upload<'a>(
            &'a self,
            _: &'a mut Credentials,
            _: &'a Activity,
        ) -> BoxFuture<'a, Result<Uploaded, UploadError>> {
            Box::pin(async { Err(UploadError::Rejected("not here".to_owned())) })
        }
        fn route_source(&self) -> Option<&dyn RouteSource> {
            Some(self)
        }
    }

    impl RouteSource for Routes {
        fn routes<'a>(
            &'a self,
            credentials: &'a mut Credentials,
            page: u32,
            name: &'a str,
        ) -> BoxFuture<'a, Result<RoutePage, UploadError>> {
            Box::pin(async move {
                signed_in(credentials)?;
                let all = [route("1", "Gurten"), route("2", "Hawk Hill")];
                Ok(RoutePage {
                    routes: all
                        .into_iter()
                        .filter(|r| r.name.to_lowercase().contains(&name.to_lowercase()))
                        .collect(),
                    more: page == 1 && name.is_empty(),
                })
            })
        }
        fn collections<'a>(
            &'a self,
            credentials: &'a mut Credentials,
        ) -> BoxFuture<'a, Result<Vec<RouteCollection>, UploadError>> {
            Box::pin(async move {
                signed_in(credentials)?;
                Ok(vec![RouteCollection {
                    id: "c1".to_owned(),
                    name: "Alps".to_owned(),
                }])
            })
        }
        fn collection_routes<'a>(
            &'a self,
            credentials: &'a mut Credentials,
            _: &'a str,
        ) -> BoxFuture<'a, Result<Vec<RemoteRoute>, UploadError>> {
            Box::pin(async move {
                signed_in(credentials)?;
                Ok(vec![route("3", "Grimsel")])
            })
        }
        fn route_link(&self, text: &str) -> Option<RouteLink> {
            text.strip_prefix("https://routes.example/")
                .map(|id| RouteLink {
                    id: id.to_owned(),
                    privacy_code: None,
                })
        }
        fn route_gpx<'a>(
            &'a self,
            credentials: &'a mut Credentials,
            link: &'a RouteLink,
        ) -> BoxFuture<'a, Result<Vec<u8>, UploadError>> {
            Box::pin(async move {
                // Route 9 is public: anyone may fetch it.
                if !(credentials.is_empty() && link.id == "9") {
                    signed_in(credentials)?;
                }
                Ok(GPX.as_bytes().to_vec())
            })
        }
    }

    fn app(name: &str, key: Option<&str>) -> (App, PathBuf) {
        let dir = temp_dir(name);
        let mut app = App::new(dir.join("data"), dir.join("cache")).unwrap();
        app.set_upload_platforms(vec![Arc::new(Routes)]);
        if let Some(key) = key {
            let account = StoredAccount {
                label: "Ann".to_owned(),
                credentials: Credentials::from([("key".to_owned(), key.to_owned())]),
                ..StoredAccount::default()
            };
            accounts::save(
                &app.data_dir,
                &app.profile().id,
                &accounts::Accounts::from([("routes".to_owned(), account)]),
            )
            .unwrap();
        }
        (app, dir)
    }

    fn answer(app: &mut App) -> AppEvent {
        run_until(app, |e| {
            matches!(
                e,
                AppEvent::RemoteRoutes { .. }
                    | AppEvent::RouteFetched { .. }
                    | AppEvent::RemoteRoutesFailed { .. }
            )
        })
        .pop()
        .unwrap()
    }

    #[test]
    fn only_connected_apps_that_keep_routes_offer_them() {
        let (app, dir) = app("route-platforms", None);
        assert_eq!(app.route_platforms(), [] as [(&str, &str); 0]);
        let (app, other) = self::app("route-platforms-on", Some("good"));

        assert_eq!(app.route_platforms(), [("routes", "Routes")]);
        std::fs::remove_dir_all(dir).unwrap();
        std::fs::remove_dir_all(other).unwrap();
    }

    #[test]
    fn the_riders_routes_and_collections_are_listed_by_request() {
        let (mut app, dir) = app("route-list", Some("good"));

        let first = app.list_routes("routes", 1, " hawk ").unwrap();
        let found = answer(&mut app);
        let second = app.list_route_collections("routes").unwrap();
        let collections = answer(&mut app);
        app.list_collection_routes("routes", "c1").unwrap();
        let in_collection = answer(&mut app);

        assert!(second > first, "each request has its own number");
        assert_eq!(
            found,
            AppEvent::RemoteRoutes {
                request: first,
                platform: "routes".to_owned(),
                routes: vec![route("2", "Hawk Hill")],
                collections: Vec::new(),
                more: false,
            }
        );
        assert!(
            matches!(&collections, AppEvent::RemoteRoutes { collections, .. } if collections[0].name == "Alps"),
            "{collections:?}"
        );
        assert!(
            matches!(&in_collection, AppEvent::RemoteRoutes { routes, .. } if routes[0].name == "Grimsel"),
            "{in_collection:?}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_picked_or_pasted_route_arrives_as_a_gpx_file_to_import() {
        let (mut app, dir) = app("route-fetch", Some("good"));
        let link = app
            .route_link("routes", "https://routes.example/2")
            .unwrap();
        assert_eq!(
            app.route_link("routes", "https://elsewhere.example/2"),
            None
        );

        let request = app.fetch_route("routes", link).unwrap();
        let event = answer(&mut app);

        let AppEvent::RouteFetched {
            request: answered,
            path,
        } = event
        else {
            panic!("{event:?}");
        };
        assert_eq!(answered, request);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), GPX);
        assert_eq!(
            app.fetched.get(&path).map(String::as_str),
            Some("routes:2"),
            "the course made from it will name the route it came from"
        );
        let link = app
            .route_link("routes", "https://routes.example/2")
            .unwrap();
        assert_eq!(
            app.course_from_route("routes", &link),
            None,
            "none made yet"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_public_route_arrives_without_an_account_but_the_riders_own_routes_need_one() {
        let (mut app, dir) = app("route-public", None);
        let link = app
            .route_link("routes", "https://routes.example/9")
            .unwrap();

        app.fetch_route("routes", link).unwrap();
        let fetched = answer(&mut app);
        app.list_routes("routes", 1, "").unwrap();
        let listed = answer(&mut app);

        assert!(
            matches!(fetched, AppEvent::RouteFetched { .. }),
            "{fetched:?}"
        );
        assert!(
            matches!(
                listed,
                AppEvent::RemoteRoutesFailed {
                    reconnect: true,
                    ..
                }
            ),
            "{listed:?}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_sign_in_turned_down_asks_to_connect_again() {
        let (mut app, dir) = app("route-refused", Some("revoked"));
        let rider = app.profile().id.clone();

        app.list_routes("routes", 1, "").unwrap();
        let event = answer(&mut app);

        assert!(
            matches!(&event, AppEvent::RemoteRoutesFailed { reconnect: true, message, .. }
                if message.kind == Kind::RemoteRoutes),
            "{event:?}"
        );
        assert!(app.accounts(&rider)[0].needs_reconnect);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_route_picked_again_is_the_course_made_from_it_whatever_its_name() {
        let (mut app, dir) = app("route-again", Some("good"));
        let path = crate::tests::write_route(&dir);
        app.fetched.insert(path.clone(), "routes:2".to_owned());
        app.name_next_import("Renamed by the rider", false);

        app.load_route(path, true);
        let events = run_until(&mut app, |e| matches!(e, AppEvent::CourseAdded(_)));

        let Some(AppEvent::CourseAdded(course)) = events.last() else {
            panic!("{events:?}");
        };
        let link = app
            .route_link("routes", "https://routes.example/2")
            .unwrap();
        assert_eq!(
            app.course_from_route("routes", &link).as_ref(),
            Some(course)
        );
        let other = app
            .route_link("routes", "https://routes.example/3")
            .unwrap();
        assert_eq!(app.course_from_route("routes", &other), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
