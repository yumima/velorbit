//! The rider's routes at a connected platform (R328), such as Ride with GPS, behind
//! [`RouteSource`]: listed to pick from, and downloaded as GPX for the route import. A platform
//! offers it through [`crate::upload::ActivityUploader::route_source`], so one connected account
//! serves both its uploads and its routes.

use crate::units::Meters;
use crate::upload::{BoxFuture, Credentials, UploadError};

/// A route the rider keeps at a platform, as listed there: enough to pick it, not yet its
/// track.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteRoute {
    /// The platform's id of the route.
    pub id: String,
    /// Its name there.
    pub name: String,
    /// Where it is, e.g. "Portland, OR"; empty where the platform does not say.
    pub place: String,
    /// Its length.
    pub distance: Meters,
    /// How much it climbs.
    pub elevation_gain: Meters,
    /// Its page on the platform.
    pub url: String,
}

/// One page of the rider's routes at a platform.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RoutePage {
    /// The routes on this page, in the platform's order.
    pub routes: Vec<RemoteRoute>,
    /// Whether a further page follows.
    pub more: bool,
}

/// A named group of routes at a platform, such as a collection of saved routes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteCollection {
    /// The platform's id of the collection.
    pub id: String,
    /// Its name there.
    pub name: String,
}

/// A route the rider points to with a link to its page, e.g. one pasted in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteLink {
    /// The platform's id of the route.
    pub id: String,
    /// The code that lets a link open a route that is not public, where the link has one.
    pub privacy_code: Option<String>,
}

/// A platform that keeps the rider's routes (R328). Its operations take the account's
/// credentials as [`crate::upload::ActivityUploader::upload`] does, changed in place where
/// the platform renews them.
pub trait RouteSource: Send + Sync {
    /// Page `page` (from 1) of the rider's own routes, those whose name contains `name` where
    /// it is not empty.
    fn routes<'a>(
        &'a self,
        credentials: &'a mut Credentials,
        page: u32,
        name: &'a str,
    ) -> BoxFuture<'a, Result<RoutePage, UploadError>>;

    /// The rider's collections of routes, their own and those they saved from others.
    fn collections<'a>(
        &'a self,
        credentials: &'a mut Credentials,
    ) -> BoxFuture<'a, Result<Vec<RouteCollection>, UploadError>>;

    /// The routes in the collection with `id`.
    fn collection_routes<'a>(
        &'a self,
        credentials: &'a mut Credentials,
        id: &'a str,
    ) -> BoxFuture<'a, Result<Vec<RemoteRoute>, UploadError>>;

    /// The route a link to its page on this platform points to, such as one the rider pasted;
    /// `None` for anything else.
    fn route_link(&self, text: &str) -> Option<RouteLink>;

    /// The route `link` points to as a GPX file, for the route import.
    fn route_gpx<'a>(
        &'a self,
        credentials: &'a mut Credentials,
        link: &'a RouteLink,
    ) -> BoxFuture<'a, Result<Vec<u8>, UploadError>>;
}
