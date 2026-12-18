//! Ride with GPS (R1, R29): the rider's routes to ride, and their rides uploaded as trips.
//!
//! Its OAuth needs a client secret, which an open-source app cannot keep, and Ride with GPS
//! serves no route, not even a public one, without a signed-in user. So the rider connects
//! with an API key of their own (an API client on Ride with GPS, free and without review) and
//! signs in once with their email and password, which Ride with GPS trades for an
//! authentication token: the API's documented way for an application of one user. ORQWA
//! keeps the key and the token on the rider's computer; the password is sent once and never
//! stored. Tokens do not expire, so nothing is renewed.

use std::fmt::Write as _;
use std::time::Duration;

use reqwest::StatusCode;
use serde_json::Value;

use crate::{
    Account, Activity, ActivityUploader, BoxFuture, Browser, Credentials, Field, RemoteRoute,
    RouteCollection, RouteLink, RoutePage, RouteSource, UploadError, Uploaded, cannot_reach,
    client, describe, multipart, query,
};
use orqwa_domain::units::Meters;

const NAME: &str = "Ride with GPS";
const SITE: &str = "https://ridewithgps.com";
/// The keys the API key and the token are stored under.
const API_KEY: &str = "api_key";
const AUTH_TOKEN: &str = "auth_token";
/// What the rider types in, only to sign in.
const EMAIL: &str = "email";
const PASSWORD: &str = "password";
/// Routes per page of the rider's list: one screen of cards, few requests.
const PAGE_SIZE: &str = "50";
/// How long an upload's processing is waited for, in polls, and how often.
const POLLS: u32 = 30;
const POLL: Duration = Duration::from_secs(2);
// Labels and help are translated by the front end.
// i18n-begin
const FIELDS: &[Field] = &[
    Field {
        key: API_KEY,
        label: "API key",
        secret: true,
    },
    Field {
        key: EMAIL,
        label: "Email",
        secret: false,
    },
    Field {
        key: PASSWORD,
        label: "Password",
        secret: true,
    },
];
const HELP: &str = "On Ride with GPS, open the API clients page and create a client (any name will do), then copy its API key here. Sign in with your Ride with GPS email and password once: velo^orbit keeps a sign-in token on this computer, never the password.";
// i18n-end

/// The rider's routes on Ride with GPS, and uploads there.
#[derive(Debug, Clone)]
pub struct RideWithGps {
    site: String,
    poll: Duration,
}

impl Default for RideWithGps {
    fn default() -> Self {
        Self::new()
    }
}

impl RideWithGps {
    /// Ride with GPS itself.
    #[must_use]
    pub fn new() -> Self {
        Self {
            site: SITE.to_owned(),
            poll: POLL,
        }
    }

    /// Ride with GPS at another address, e.g. a stand-in for tests, polled without waiting.
    #[must_use]
    pub fn with_site(site: &str) -> Self {
        Self {
            site: site.trim_end_matches('/').to_owned(),
            poll: Duration::ZERO,
        }
    }

    /// Trades the rider's email and password for a token of the API key `key`; the rider's
    /// name and the token.
    async fn sign_in(
        &self,
        key: &str,
        email: &str,
        password: &str,
    ) -> Result<(String, String), UploadError> {
        let body = serde_json::json!({ "user": { "email": email, "password": password } });
        let answer = client()?
            .post(format!("{}/api/v1/auth_tokens.json", self.site))
            .header("x-rwgps-api-key", key)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .send()
            .await
            .map_err(|e| cannot_reach(NAME, &e))?;
        if answer.status() == StatusCode::UNAUTHORIZED {
            return Err(UploadError::Unauthorized(format!(
                "{NAME} does not accept this API key, email and password: check them and try \
                 again."
            )));
        }
        let json = answered(answer).await?;
        let token = json.get("auth_token").unwrap_or(&Value::Null);
        let auth_token = text(token, "auth_token")
            .filter(|t| !t.is_empty())
            .ok_or_else(|| unexpected("no sign-in token"))?;
        let user = token.get("user").unwrap_or(&Value::Null);
        let full_name = [text(user, "first_name"), text(user, "last_name")]
            .into_iter()
            .flatten()
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let label = text(user, "display_name")
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(ToOwned::to_owned)
            .or_else(|| (!full_name.is_empty()).then_some(full_name))
            .unwrap_or_else(|| email.to_owned());
        Ok((label, auth_token.to_owned()))
    }

    /// A GET of `path` (with its query) as the rider with `credentials`.
    async fn get(
        &self,
        credentials: &Credentials,
        path: &str,
    ) -> Result<reqwest::Response, UploadError> {
        let (key, token) = signed_in(credentials)?;
        client()?
            .get(format!("{}{path}", self.site))
            .header("x-rwgps-api-key", key)
            .header("x-rwgps-auth-token", token)
            .send()
            .await
            .map_err(|e| cannot_reach(NAME, &e))
    }

    /// The route `link` points to, fetched without an account: Ride with GPS shows a public
    /// route's page, and a private one's with its privacy code, to anyone, track included,
    /// though only signed-in riders may export it. The GPX is made from that track.
    async fn public_route_gpx(&self, link: &RouteLink) -> Result<Vec<u8>, UploadError> {
        gpx_of(&self.public_page(link).await?)
    }

    /// The page of the route or recorded ride `link` points to, as the site's JSON, read without
    /// an account (R341): its name, place, figures and track points. The route library (ADR
    /// 0102) reads routes this way to list them.
    ///
    /// # Errors
    /// [`UploadError::Rejected`] for a route shown only to its owner or not there;
    /// [`UploadError::Unreachable`] when the site cannot be reached.
    pub async fn public_page(&self, link: &RouteLink) -> Result<Value, UploadError> {
        let mut url = format!("{}/{}.json", self.site, page_path(link)?);
        if let Some(code) = &link.privacy_code {
            url.push('?');
            url.push_str(&query(&[("privacy_code", code)]));
        }
        let page = public_json(&url).await.map_err(|refused| match refused {
            Refused::Private => UploadError::Rejected(format!(
                "{NAME} shows this route only to its owner. Ask them for a link to share it, or \
                 connect your {NAME} account if it is yours."
            )),
            Refused::Missing => UploadError::Rejected(format!(
                "{NAME} has no route at this link: check that it is the whole link."
            )),
            Refused::Other(error) => error,
        })?;
        Ok(page.get("route").cloned().unwrap_or(page))
    }

    /// The routes and recorded rides in the collection `link` points to, in its order, read
    /// without an account as its page shows them to anyone with the link (ADR 0102).
    ///
    /// # Errors
    /// [`UploadError::Rejected`] for a collection shown only to its owner or not there;
    /// [`UploadError::Unreachable`] when the site cannot be reached.
    pub async fn public_collection(
        &self,
        link: &CollectionLink,
    ) -> Result<PublicCollection, UploadError> {
        let mut pairs = vec![("extras", "collection_items")];
        if let Some(code) = &link.privacy_code {
            pairs.push(("privacy_code", code));
        }
        let url = format!(
            "{}/collections/{}.json?{}",
            self.site,
            link.id,
            query(&pairs)
        );
        let page = public_json(&url).await.map_err(|refused| match refused {
            Refused::Private | Refused::Missing => UploadError::Rejected(format!(
                "{NAME} does not show this collection without its whole link."
            )),
            Refused::Other(error) => error,
        })?;
        let collection = page.get("collection").unwrap_or(&Value::Null);
        let mut items: Vec<(i64, RouteLink)> = page
            .get("extras")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|extra| extra.get("collection_item"))
            .filter(|item| item.get("deleted").and_then(Value::as_bool) != Some(true))
            .filter_map(|item| {
                let id = number(item, "item_id")?;
                let id = match text(item, "item_type")? {
                    "Route" => id,
                    "Trip" => format!("{TRIP}{id}"),
                    _ => return None,
                };
                let position = item.get("position").and_then(Value::as_i64).unwrap_or(0);
                Some((
                    position,
                    RouteLink {
                        id,
                        privacy_code: None,
                    },
                ))
            })
            .collect();
        // Items the owner never reordered all stand at 0, in the order the site lists them.
        items.sort_by_key(|(position, _)| *position);
        Ok(PublicCollection {
            name: text(collection, "title")
                .unwrap_or_default()
                .trim()
                .to_owned(),
            creator: text(collection, "byline_name")
                .unwrap_or_default()
                .trim()
                .to_owned(),
            links: items.into_iter().map(|(_, link)| link).collect(),
        })
    }

    async fn get_json(&self, credentials: &Credentials, path: &str) -> Result<Value, UploadError> {
        answered(self.get(credentials, path).await?).await
    }

    async fn send(
        &self,
        credentials: &Credentials,
        activity: &Activity,
    ) -> Result<Uploaded, UploadError> {
        let (key, token) = signed_in(credentials)?;
        let (content_type, body) = multipart(
            &[("name", &activity.name)],
            (
                "file",
                &format!("{}.fit", activity.external_id),
                &activity.fit,
            ),
        );
        let answer = client()?
            .post(format!("{}/api/v1/trips.json", self.site))
            .header("x-rwgps-api-key", key)
            .header("x-rwgps-auth-token", token)
            .header(reqwest::header::CONTENT_TYPE, content_type)
            .body(body)
            .send()
            .await
            .map_err(|e| cannot_reach(NAME, &e))?;
        let mut task = answered(answer)
            .await?
            .get("task")
            .cloned()
            .ok_or_else(|| unexpected("no upload task"))?;
        // Ride with GPS processes the file in the background; the task tells when it is done.
        let id = number(&task, "id").ok_or_else(|| unexpected("an upload task without id"))?;
        let mut polls = 0;
        // Ride with GPS documents `pending` and `completed`; anything but pending is final.
        while text(&task, "status") == Some("pending") {
            if polls == POLLS {
                return Err(UploadError::Rejected(format!(
                    "{NAME} is still processing the ride: try the upload again later."
                )));
            }
            polls += 1;
            tokio::time::sleep(self.poll).await;
            task = self
                .get_json(credentials, &format!("/api/v1/tasks/{id}.json"))
                .await?
                .get("task")
                .cloned()
                .ok_or_else(|| unexpected("no upload task"))?;
        }
        self.trip_of(&task)
    }

    /// The trip a completed upload `task` made, or the one Ride with GPS already had.
    fn trip_of(&self, task: &Value) -> Result<Uploaded, UploadError> {
        let trip = |entry: &Value| {
            (text(entry, "item_type") == Some("trip"))
                .then(|| number(entry, "item_id"))
                .flatten()
        };
        let list = |key: &str| {
            task.get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        };
        // A ride uploaded before is a duplicate that names the trip it already is.
        let existing = list("errors").find(|e| text(e, "code") == Some("duplicate"));
        if let Some(id) = list("items")
            .find_map(trip)
            .or_else(|| existing.and_then(trip))
        {
            return Ok(Uploaded {
                url: format!("{}/trips/{id}", self.site),
                id,
            });
        }
        let why = list("errors")
            .find_map(|e| text(e, "message"))
            .unwrap_or("it made no trip of the file");
        Err(UploadError::Rejected(format!(
            "{NAME} refused the ride: {why}."
        )))
    }

    /// The routes of a page of the rider's list, or of a collection.
    fn routes_in(&self, list: Option<&Value>) -> Vec<RemoteRoute> {
        list.and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|route| {
                let id = number(route, "id")?;
                let place = [text(route, "locality"), text(route, "administrative_area")]
                    .into_iter()
                    .flatten()
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
                let metres =
                    |key: &str| Meters(route.get(key).and_then(Value::as_f64).unwrap_or(0.0));
                Some(RemoteRoute {
                    name: text(route, "name").unwrap_or("Route").to_owned(),
                    place,
                    distance: metres("distance"),
                    elevation_gain: metres("elevation_gain"),
                    url: text(route, "html_url")
                        .map_or_else(|| format!("{}/routes/{id}", self.site), ToOwned::to_owned),
                    id,
                })
            })
            .collect()
    }
}

/// A text field of a JSON object, if it is there.
fn text<'a>(json: &'a Value, key: &str) -> Option<&'a str> {
    json.get(key).and_then(Value::as_str)
}

/// An id field of a JSON object as text; Ride with GPS's ids are numbers.
fn number(json: &Value, key: &str) -> Option<String> {
    match json.get(key)? {
        Value::Number(number) => Some(number.to_string()),
        Value::String(id) if !id.is_empty() => Some(id.clone()),
        _ => None,
    }
}

/// What marks a recorded ride's id in a [`RouteLink`]: Ride with GPS numbers its routes and
/// its trips apart, and both can be ridden.
const TRIP: &str = "trip-";

/// A collection on Ride with GPS a link points to, with the privacy code a shared link to a
/// private one carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionLink {
    /// Its id.
    pub id: String,
    /// The code in a shared link.
    pub privacy_code: Option<String>,
}

/// A collection as its page shows it to anyone with the link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicCollection {
    /// Its title.
    pub name: String,
    /// The name its owner shows on the site.
    pub creator: String,
    /// Its routes and recorded rides, in order; recorded rides' ids start with `trip-`.
    pub links: Vec<RouteLink>,
}

/// Why the site refused a page asked for without an account.
enum Refused {
    /// Shown only to its owner (or a sign-in page instead).
    Private,
    /// Not there.
    Missing,
    /// Anything else.
    Other(UploadError),
}

/// The site's JSON at `url`, asked for without an account.
async fn public_json(url: &str) -> Result<Value, Refused> {
    let answer = client()
        .map_err(Refused::Other)?
        .get(url)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| Refused::Other(cannot_reach(NAME, &e)))?;
    // No account is involved, so no refusal here is a reason to connect one again.
    let status = answer.status();
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => return Err(Refused::Private),
        StatusCode::NOT_FOUND | StatusCode::GONE => return Err(Refused::Missing),
        _ => {}
    }
    let body = answer
        .text()
        .await
        .map_err(|e| Refused::Other(cannot_reach(NAME, &e)))?;
    if !status.is_success() {
        return Err(Refused::Other(UploadError::Rejected(format!(
            "{NAME} refused: {} ({status}).",
            describe(&body)
        ))));
    }
    // A page that is not JSON, such as a sign-in page, means it is not shown to anyone.
    serde_json::from_str(&body).map_err(|_| Refused::Private)
}

/// The site's path of the route or recorded ride `link` points to, without `.json`.
fn page_path(link: &RouteLink) -> Result<String, UploadError> {
    let (kind, id) = match link.id.strip_prefix(TRIP) {
        Some(id) => ("trips", id),
        None => ("routes", link.id.as_str()),
    };
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err(unexpected("a route id that is not a number"));
    }
    Ok(format!("{kind}/{id}"))
}

/// The page on Ride with GPS of the route or recorded ride `link` points to, with its privacy
/// code, for a rider to open; `None` for an id that is neither.
#[must_use]
pub fn page_url(link: &RouteLink) -> Option<String> {
    let mut url = format!("{SITE}/{}", page_path(link).ok()?);
    if let Some(code) = &link.privacy_code {
        url.push('?');
        url.push_str(&query(&[("privacy_code", code)]));
    }
    Some(url)
}

/// What a route's or recorded ride's page tells beyond its track, for the route library.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PageFacts {
    /// Its name.
    pub name: String,
    /// The town it starts in; empty if not told.
    pub place: String,
    /// The region it starts in; empty if not told.
    pub region: String,
    /// Its country's ISO code, e.g. `ES`; empty if not told.
    pub country: String,
    /// `loop`, `out_and_back` or `point_to_point`; empty if not told.
    pub shape: String,
    /// When it last changed there, as the site tells it, to see that it changed.
    pub revision: String,
    /// For a recorded ride, its average speed while moving in km/h, which tells a ride from a
    /// walk; `None` for a planned route or without times.
    pub moving_kmh: Option<f64>,
    /// For a planned route, what it is for, e.g. `cycling:road` or `walking:hiking`; empty if
    /// not told, as for every recorded ride.
    pub activities: Vec<String>,
}

/// What `page`, as [`RideWithGps::public_page`] gives it, tells beyond its track.
#[must_use]
pub fn page_facts(page: &Value) -> PageFacts {
    let field = |key: &str| text(page, key).unwrap_or_default().trim().to_owned();
    let revision = match page.get("updated_at") {
        Some(Value::String(at)) => at.clone(),
        Some(Value::Number(at)) => at.to_string(),
        _ => String::new(),
    };
    PageFacts {
        name: field("name"),
        place: field("locality"),
        region: field("administrative_area"),
        country: field("country_code").to_ascii_uppercase(),
        shape: field("track_type"),
        revision,
        moving_kmh: moving_kmh(page),
        activities: page
            .get("activity_types")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|activity| activity.as_str().map(str::to_owned))
            .collect(),
    }
}

/// The average speed of a recorded ride's track while moving, in km/h: over the steps between
/// points a minute or less apart that cover half a metre a second or more, so that stops and
/// gaps leave it as it was ridden.
#[allow(clippy::cast_precision_loss)] // seconds of a ride
fn moving_kmh(page: &Value) -> Option<f64> {
    let points: Vec<(f64, f64, i64)> = page
        .get("track_points")?
        .as_array()?
        .iter()
        .filter_map(|point| {
            Some((
                point.get("y")?.as_f64()?,
                point.get("x")?.as_f64()?,
                point.get("t")?.as_i64()?,
            ))
        })
        .collect();
    let (mut metres, mut seconds) = (0.0, 0.0);
    for pair in points.windows(2) {
        let ((lat_a, lon_a, t_a), (lat_b, lon_b, t_b)) = (pair[0], pair[1]);
        let step = (t_b - t_a) as f64;
        let north = (lat_b - lat_a) * 111_320.0;
        let east = (lon_b - lon_a) * 111_320.0 * lat_a.to_radians().cos();
        let distance = north.hypot(east);
        if step > 0.0 && step <= 60.0 && distance / step >= 0.5 {
            metres += distance;
            seconds += step;
        }
    }
    (seconds > 0.0).then(|| metres / seconds * 3.6)
}

/// The GPX track of a route's or recorded ride's page, as [`RideWithGps::public_page`] gives
/// it.
///
/// # Errors
/// [`UploadError::Rejected`] for a page without a track.
pub fn page_gpx(page: &Value) -> Result<Vec<u8>, UploadError> {
    gpx_of(page)
}

/// A GPX track of a route's page as JSON: its name, and its track points' `y` latitude, `x`
/// longitude and `e` elevation in metres.
fn gpx_of(page: &Value) -> Result<Vec<u8>, UploadError> {
    let route = page.get("route").unwrap_or(page);
    let mut points = String::new();
    for point in route
        .get("track_points")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let coordinate = |key: &str, limit: f64| {
            point
                .get(key)
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite() && v.abs() <= limit)
        };
        let (Some(lat), Some(lon)) = (coordinate("y", 90.0), coordinate("x", 180.0)) else {
            continue;
        };
        let _ = write!(points, "<trkpt lat=\"{lat}\" lon=\"{lon}\">");
        if let Some(ele) = point
            .get("e")
            .and_then(Value::as_f64)
            .filter(|e| e.is_finite())
        {
            let _ = write!(points, "<ele>{ele}</ele>");
        }
        points.push_str("</trkpt>");
    }
    if points.is_empty() {
        return Err(UploadError::Rejected(format!(
            "{NAME} has no track for this route."
        )));
    }
    let name = text(route, "name").map(str::trim).unwrap_or_default();
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gpx version=\"1.1\" creator=\"Velorbit\" \
         xmlns=\"http://www.topografix.com/GPX/1/1\"><trk><name>{}</name><trkseg>{points}</trkseg>\
         </trk></gpx>\n",
        escape(name)
    )
    .into_bytes())
}

/// `text` as XML character data, without the control characters XML 1.0 does not allow.
fn escape(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r'))
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn unexpected(what: &str) -> UploadError {
    UploadError::Rejected(format!("{NAME} answered something unexpected ({what})."))
}

/// The API key and token in `credentials`, if the account is signed in.
fn signed_in(credentials: &Credentials) -> Result<(&str, &str), UploadError> {
    let get = |key: &str| {
        credentials
            .get(key)
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
    };
    get(API_KEY)
        .zip(get(AUTH_TOKEN))
        .ok_or_else(|| UploadError::Unauthorized(format!("Connect your {NAME} account.")))
}

/// The JSON of a successful answer, or what went wrong.
async fn answered(answer: reqwest::Response) -> Result<Value, UploadError> {
    let status = answer.status();
    let body = answer.text().await.map_err(|e| cannot_reach(NAME, &e))?;
    accepted(status, &body)?;
    serde_json::from_str(&body).map_err(|e| unexpected(&e.to_string()))
}

/// What went wrong, unless the answer is a success.
fn accepted(status: StatusCode, body: &str) -> Result<(), UploadError> {
    match status {
        StatusCode::UNAUTHORIZED => Err(UploadError::Unauthorized(format!(
            "{NAME} no longer accepts the sign-in: connect the account again."
        ))),
        StatusCode::FORBIDDEN => Err(UploadError::Rejected(format!(
            "{NAME} does not allow this to your account ({status})."
        ))),
        status if status.is_success() => Ok(()),
        status => Err(UploadError::Rejected(format!(
            "{NAME} refused: {} ({status}).",
            describe(body)
        ))),
    }
}

/// The route a Ride with GPS link points to: `ridewithgps.com/routes/<id>`, or a recorded
/// ride's `ridewithgps.com/trips/<id>` (its id then starting `trip-`), with or without the
/// scheme and `www.`, and the `privacy_code` a shared link to a private one carries.
#[must_use]
pub fn parse_link(text: &str) -> Option<RouteLink> {
    let (kind, id, privacy_code) = parse_site_link(text, &["routes", "trips"])?;
    let id = if kind == "trips" {
        format!("{TRIP}{id}")
    } else {
        id
    };
    Some(RouteLink { id, privacy_code })
}

/// The collection a Ride with GPS link points to: `ridewithgps.com/collections/<id>`, with the
/// privacy code of a shared link.
#[must_use]
pub fn parse_collection_link(text: &str) -> Option<CollectionLink> {
    let (_, id, privacy_code) = parse_site_link(text, &["collections"])?;
    Some(CollectionLink { id, privacy_code })
}

/// The kind (one of `kinds`), numeric id and privacy code of a link to `ridewithgps.com/<kind>/<id>`.
fn parse_site_link<'a>(text: &str, kinds: &[&'a str]) -> Option<(&'a str, String, Option<String>)> {
    let text = text.trim();
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))
        .unwrap_or(text);
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let rest = rest.strip_prefix("ridewithgps.com/")?;
    let (kind, rest) = kinds
        .iter()
        .find_map(|kind| Some((*kind, rest.strip_prefix(kind)?.strip_prefix('/')?)))?;
    let (path, params) = rest.split_once('?').unwrap_or((rest, ""));
    let id: String = path.chars().take_while(char::is_ascii_digit).collect();
    let after = &path[id.len()..];
    if id.is_empty() || !(after.is_empty() || after.starts_with(['/', '#', '.'])) {
        return None;
    }
    let privacy_code = params
        .split(['&', '#'])
        .find_map(|pair| pair.strip_prefix("privacy_code="))
        .map(crate::decode)
        .filter(|code| !code.is_empty());
    Some((kind, id, privacy_code))
}

impl ActivityUploader for RideWithGps {
    fn id(&self) -> &'static str {
        "rwgps"
    }

    fn name(&self) -> &'static str {
        NAME
    }

    fn fields(&self) -> &'static [Field] {
        FIELDS
    }

    fn help(&self) -> &'static str {
        HELP
    }

    fn help_url(&self) -> &'static str {
        "https://ridewithgps.com/api/api_clients"
    }

    fn connect(
        &self,
        entered: Credentials,
        _browser: Browser,
    ) -> BoxFuture<'_, Result<Account, UploadError>> {
        Box::pin(async move {
            let field = |key: &str| entered.get(key).map_or("", |v| v.trim());
            let (key, email) = (field(API_KEY), field(EMAIL));
            // A password may begin or end with a space.
            let password = entered.get(PASSWORD).map_or("", String::as_str);
            if key.is_empty() || email.is_empty() || password.is_empty() {
                return Err(UploadError::Unauthorized(format!(
                    "Enter your {NAME} API key, email and password."
                )));
            }
            let (label, token) = self.sign_in(key, email, password).await?;
            Ok(Account {
                label,
                credentials: Credentials::from([
                    (API_KEY.to_owned(), key.to_owned()),
                    (AUTH_TOKEN.to_owned(), token),
                ]),
            })
        })
    }

    fn upload<'a>(
        &'a self,
        credentials: &'a mut Credentials,
        activity: &'a Activity,
    ) -> BoxFuture<'a, Result<Uploaded, UploadError>> {
        Box::pin(async move { self.send(credentials, activity).await })
    }

    /// Riders connect Ride with GPS for its routes; their rides go there when they ask.
    fn uploads_by_default(&self) -> bool {
        false
    }

    fn route_source(&self) -> Option<&dyn RouteSource> {
        Some(self)
    }
}

impl RouteSource for RideWithGps {
    fn routes<'a>(
        &'a self,
        credentials: &'a mut Credentials,
        page: u32,
        name: &'a str,
    ) -> BoxFuture<'a, Result<RoutePage, UploadError>> {
        Box::pin(async move {
            let page = page.max(1).to_string();
            let mut pairs = vec![("page", page.as_str()), ("page_size", PAGE_SIZE)];
            if !name.trim().is_empty() {
                pairs.push(("name", name.trim()));
            }
            let json = self
                .get_json(
                    credentials,
                    &format!("/api/v1/routes.json?{}", query(&pairs)),
                )
                .await?;
            let more = json
                .pointer("/meta/pagination/next_page_url")
                .is_some_and(|next| !next.is_null());
            Ok(RoutePage {
                routes: self.routes_in(json.get("routes")),
                more,
            })
        })
    }

    fn collections<'a>(
        &'a self,
        credentials: &'a mut Credentials,
    ) -> BoxFuture<'a, Result<Vec<RouteCollection>, UploadError>> {
        Box::pin(async move {
            let json = self
                .get_json(credentials, "/api/v1/collections.json?page_size=200")
                .await?;
            Ok(json
                .get("collections")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|collection| {
                    Some(RouteCollection {
                        id: number(collection, "id")?,
                        name: text(collection, "name")
                            .filter(|n| !n.trim().is_empty())
                            .unwrap_or("Collection")
                            .to_owned(),
                    })
                })
                .collect())
        })
    }

    fn collection_routes<'a>(
        &'a self,
        credentials: &'a mut Credentials,
        id: &'a str,
    ) -> BoxFuture<'a, Result<Vec<RemoteRoute>, UploadError>> {
        Box::pin(async move {
            if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
                return Err(unexpected("a collection id that is not a number"));
            }
            let json = self
                .get_json(credentials, &format!("/api/v1/collections/{id}.json"))
                .await?;
            Ok(self.routes_in(json.pointer("/collection/routes")))
        })
    }

    fn route_link(&self, text: &str) -> Option<RouteLink> {
        parse_link(text)
    }

    fn route_gpx<'a>(
        &'a self,
        credentials: &'a mut Credentials,
        link: &'a RouteLink,
    ) -> BoxFuture<'a, Result<Vec<u8>, UploadError>> {
        Box::pin(async move {
            page_path(link)?;
            // The API exports routes; a recorded ride's page is read as anyone sees it.
            if signed_in(credentials).is_err() || link.id.starts_with(TRIP) {
                return self.public_route_gpx(link).await;
            }
            let mut path = format!("/api/v1/routes/{}.gpx", link.id);
            if let Some(code) = &link.privacy_code {
                path.push('?');
                path.push_str(&query(&[("privacy_code", code)]));
            }
            let answer = self.get(credentials, &path).await?;
            let status = answer.status();
            // A sign-in the site no longer takes still lets a route shown to anyone be ridden
            // (R341); the account asks to be connected again on its next use.
            if status == StatusCode::UNAUTHORIZED {
                return self.public_route_gpx(link).await;
            }
            if matches!(status, StatusCode::FORBIDDEN | StatusCode::NOT_FOUND) {
                return Err(UploadError::Rejected(format!(
                    "{NAME} does not show this route to your account: it may be private, or \
                     the link may lack its privacy code."
                )));
            }
            let bytes = answer.bytes().await.map_err(|e| cannot_reach(NAME, &e))?;
            accepted(status, &String::from_utf8_lossy(&bytes))?;
            Ok(bytes.to_vec())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::serve;

    fn no_browser() -> Browser {
        Browser {
            open: Box::new(|url| panic!("opened {url}")),
            connected_page: String::new(),
            failed_page: String::new(),
        }
    }

    fn entered(key: &str, email: &str, password: &str) -> Credentials {
        Credentials::from([
            (API_KEY.to_owned(), key.to_owned()),
            (EMAIL.to_owned(), email.to_owned()),
            (PASSWORD.to_owned(), password.to_owned()),
        ])
    }

    fn signed_in_as() -> Credentials {
        Credentials::from([
            (API_KEY.to_owned(), "k3y".to_owned()),
            (AUTH_TOKEN.to_owned(), "t0ken".to_owned()),
        ])
    }

    fn request_text(raw: &[u8]) -> String {
        String::from_utf8_lossy(raw).into_owned()
    }

    fn activity() -> Activity {
        Activity {
            fit: vec![14, 16, 0xD4, 0x08, b'.', b'F', b'I', b'T'],
            name: "Hawk Hill".to_owned(),
            description: "Ridden indoors on velo^orbit".to_owned(),
            external_id: "orqwa-20261206-071500".to_owned(),
            along_route: true,
        }
    }

    #[tokio::test]
    async fn connecting_signs_in_once_and_keeps_the_token_but_never_the_password() {
        let (site, served) = serve(vec![(
            "201 Created",
            r#"{"auth_token":{"auth_token":"t0ken","api_key":"k3y",
                "user":{"id":7,"first_name":"Ann","last_name":"Rider","display_name":"Ann R."}}}"#
                .to_owned(),
        )])
        .await;

        let account = RideWithGps::with_site(&site)
            .connect(entered(" k3y ", "ann@example.com", "pa ss"), no_browser())
            .await
            .unwrap();

        assert_eq!(account.label, "Ann R.");
        assert_eq!(account.credentials, signed_in_as());
        let request = request_text(&served.await.unwrap()[0]);
        assert!(request.starts_with("POST /api/v1/auth_tokens.json "));
        assert!(request.contains("x-rwgps-api-key: k3y\r\n"));
        assert!(request.contains(r#""password":"pa ss""#), "sent as typed");
    }

    #[tokio::test]
    async fn a_wrong_password_asks_to_check_the_fields() {
        let (site, _served) = serve(vec![("401 Unauthorized", "{}".to_owned())]).await;

        let error = RideWithGps::with_site(&site)
            .connect(entered("k3y", "ann@example.com", "wrong"), no_browser())
            .await
            .unwrap_err();

        assert!(matches!(error, UploadError::Unauthorized(_)));
    }

    #[tokio::test]
    async fn connecting_needs_every_field() {
        let error = RideWithGps::new()
            .connect(entered("k3y", "", "pw"), no_browser())
            .await
            .unwrap_err();

        assert!(matches!(error, UploadError::Unauthorized(_)));
    }

    #[tokio::test]
    async fn routes_are_listed_a_page_at_a_time_with_their_place_and_size() {
        let (site, served) = serve(vec![(
            "200 OK",
            r#"{"routes":[{"id":123,"name":"Forest Park loop","locality":"Portland",
                "administrative_area":"OR","distance":40237,"elevation_gain":457,
                "html_url":"https://ridewithgps.com/routes/123"},{"name":"no id"}],
                "meta":{"pagination":{"next_page_url":"https://ridewithgps.com/api/v1/routes.json?page=3"}}}"#
                .to_owned(),
        )])
        .await;

        let page = RideWithGps::with_site(&site)
            .routes(&mut signed_in_as(), 2, " Forest park ")
            .await
            .unwrap();

        assert_eq!(
            page.routes,
            [RemoteRoute {
                id: "123".to_owned(),
                name: "Forest Park loop".to_owned(),
                place: "Portland, OR".to_owned(),
                distance: Meters(40237.0),
                elevation_gain: Meters(457.0),
                url: "https://ridewithgps.com/routes/123".to_owned(),
            }]
        );
        assert!(page.more);
        let request = request_text(&served.await.unwrap()[0]);
        assert!(
            request.starts_with("GET /api/v1/routes.json?page=2&page_size=50&name=Forest%20park ")
        );
        assert!(request.contains("x-rwgps-auth-token: t0ken\r\n"));
    }

    #[tokio::test]
    async fn the_last_page_says_so() {
        let (site, _served) = serve(vec![(
            "200 OK",
            r#"{"routes":[],"meta":{"pagination":{"next_page_url":null}}}"#.to_owned(),
        )])
        .await;

        let page = RideWithGps::with_site(&site)
            .routes(&mut signed_in_as(), 1, "")
            .await
            .unwrap();

        assert!(!page.more);
    }

    #[tokio::test]
    async fn saved_routes_come_from_collections() {
        let (site, served) = serve(vec![
            (
                "200 OK",
                r#"{"collections":[{"id":5,"name":"Alps"},{"id":6,"name":null}]}"#.to_owned(),
            ),
            (
                "200 OK",
                r#"{"collection":{"id":5,"routes":[{"id":9,"name":"Galibier","distance":18100,
                    "elevation_gain":1245}]}}"#
                    .to_owned(),
            ),
        ])
        .await;
        let rwgps = RideWithGps::with_site(&site);
        let mut credentials = signed_in_as();

        let collections = rwgps.collections(&mut credentials).await.unwrap();
        let routes = rwgps
            .collection_routes(&mut credentials, "5")
            .await
            .unwrap();

        assert_eq!(
            collections,
            [
                RouteCollection {
                    id: "5".to_owned(),
                    name: "Alps".to_owned()
                },
                RouteCollection {
                    id: "6".to_owned(),
                    name: "Collection".to_owned()
                },
            ]
        );
        assert_eq!(routes[0].name, "Galibier");
        assert_eq!(routes[0].url, format!("{site}/routes/9"));
        let requests = served.await.unwrap();
        assert!(request_text(&requests[1]).starts_with("GET /api/v1/collections/5.json "));
    }

    #[test]
    fn links_to_routes_are_recognised_as_riders_paste_them() {
        let link = |id: &str, code: Option<&str>| {
            Some(RouteLink {
                id: id.to_owned(),
                privacy_code: code.map(ToOwned::to_owned),
            })
        };
        assert_eq!(
            parse_link("https://ridewithgps.com/routes/123"),
            link("123", None)
        );
        assert_eq!(
            parse_link(" ridewithgps.com/routes/123/ "),
            link("123", None)
        );
        assert_eq!(
            parse_link("http://www.ridewithgps.com/routes/123#map"),
            link("123", None)
        );
        assert_eq!(
            parse_link("https://ridewithgps.com/routes/123?privacy_code=aB%2Bc&lang=en"),
            link("123", Some("aB+c"))
        );
        assert_eq!(
            parse_link("https://ridewithgps.com/trips/123?privacy_code=x"),
            link("trip-123", Some("x")),
            "a recorded ride"
        );
        assert_eq!(parse_link("https://ridewithgps.com/collections/123"), None);
        assert_eq!(parse_link("https://ridewithgps.com/routesX/123"), None);
        assert_eq!(parse_link("https://ridewithgps.com/routes/12x"), None);
        assert_eq!(parse_link("https://example.com/routes/123"), None);
        assert_eq!(parse_link("123"), None);
    }

    #[tokio::test]
    async fn a_route_downloads_as_gpx_with_its_privacy_code() {
        let (site, served) = serve(vec![("200 OK", "<gpx/>".to_owned())]).await;

        let gpx = RideWithGps::with_site(&site)
            .route_gpx(
                &mut signed_in_as(),
                &RouteLink {
                    id: "123".to_owned(),
                    privacy_code: Some("a b".to_owned()),
                },
            )
            .await
            .unwrap();

        assert_eq!(gpx, b"<gpx/>");
        let request = request_text(&served.await.unwrap()[0]);
        assert!(request.starts_with("GET /api/v1/routes/123.gpx?privacy_code=a%20b "));
    }

    #[tokio::test]
    async fn a_route_not_shown_to_the_rider_is_refused_not_a_reason_to_reconnect() {
        let (site, _served) = serve(vec![("403 Forbidden", "{}".to_owned())]).await;

        let error = RideWithGps::with_site(&site)
            .route_gpx(
                &mut signed_in_as(),
                &RouteLink {
                    id: "123".to_owned(),
                    privacy_code: None,
                },
            )
            .await
            .unwrap_err();

        assert!(matches!(error, UploadError::Rejected(_)));
    }

    #[tokio::test]
    async fn without_an_account_a_route_comes_from_its_public_page() {
        let page = r#"{"id":45,"name":"Page Mill & Skyline <loop>","track_points":[
            {"x":-122.12968,"y":37.40166,"e":27.1,"d":0.0},
            {"x":-122.1295,"y":37.4016,"d":17.2},
            {"x":"bad","y":37.4}]}"#;
        let (site, served) = serve(vec![("200 OK", page.to_owned())]).await;

        let gpx = RideWithGps::with_site(&site)
            .route_gpx(
                &mut Credentials::new(),
                &RouteLink {
                    id: "45".to_owned(),
                    privacy_code: Some("abc".to_owned()),
                },
            )
            .await
            .unwrap();

        let gpx = String::from_utf8(gpx).unwrap();
        assert!(gpx.contains("<name>Page Mill &amp; Skyline &lt;loop&gt;</name>"));
        assert!(gpx.contains(
            r#"<trkpt lat="37.40166" lon="-122.12968"><ele>27.1</ele></trkpt><trkpt lat="37.4016" lon="-122.1295"></trkpt></trkseg>"#
        ));
        let request = request_text(&served.await.unwrap()[0]);
        assert!(request.starts_with("GET /routes/45.json?privacy_code=abc "));
        assert!(!request.to_lowercase().contains("x-rwgps"));
    }

    #[tokio::test]
    async fn without_an_account_a_wrong_link_or_a_sign_in_page_is_told_as_such() {
        let link = RouteLink {
            id: "45".to_owned(),
            privacy_code: None,
        };
        let (site, _served) = serve(vec![("404 Not Found", "{}".to_owned())]).await;
        let missing = RideWithGps::with_site(&site)
            .route_gpx(&mut Credentials::new(), &link)
            .await
            .unwrap_err();
        let (site, _served) = serve(vec![("200 OK", "<html>Log in</html>".to_owned())]).await;
        let login = RideWithGps::with_site(&site)
            .route_gpx(&mut Credentials::new(), &link)
            .await
            .unwrap_err();

        assert!(matches!(missing, UploadError::Rejected(ref why) if why.contains("no route")));
        assert!(matches!(login, UploadError::Rejected(ref why) if why.contains("owner")));
    }

    #[tokio::test]
    async fn a_sign_in_no_longer_taken_still_rides_a_public_route() {
        let page = r#"{"name":"Loop\u0001","track_points":[{"x":7.4,"y":46.9}]}"#;
        let (site, served) = serve(vec![
            ("401 Unauthorized", "{}".to_owned()),
            ("200 OK", page.to_owned()),
        ])
        .await;

        let gpx = RideWithGps::with_site(&site)
            .route_gpx(
                &mut signed_in_as(),
                &RouteLink {
                    id: "45".to_owned(),
                    privacy_code: None,
                },
            )
            .await
            .unwrap();

        assert!(
            String::from_utf8(gpx)
                .unwrap()
                .contains("<name>Loop</name>")
        );
        let requests = served.await.unwrap();
        assert!(request_text(&requests[1]).starts_with("GET /routes/45.json "));
    }

    #[tokio::test]
    async fn without_an_account_a_private_route_says_whom_to_ask() {
        let (site, _served) = serve(vec![("401 Unauthorized", "{}".to_owned())]).await;

        let error = RideWithGps::with_site(&site)
            .route_gpx(
                &mut Credentials::new(),
                &RouteLink {
                    id: "45".to_owned(),
                    privacy_code: None,
                },
            )
            .await
            .unwrap_err();

        assert!(matches!(error, UploadError::Rejected(ref why) if why.contains("owner")));
    }

    #[tokio::test]
    async fn a_recorded_ride_comes_from_its_public_page_even_when_signed_in() {
        let page = r#"{"id":7,"name":"Sóller","track_points":[{"x":2.7,"y":39.7,"e":40.0}]}"#;
        let (site, served) = serve(vec![("200 OK", page.to_owned())]).await;
        let link = parse_link("https://ridewithgps.com/trips/7").unwrap();

        let gpx = RideWithGps::with_site(&site)
            .route_gpx(&mut signed_in_as(), &link)
            .await
            .unwrap();

        assert!(
            String::from_utf8(gpx)
                .unwrap()
                .contains("<name>Sóller</name>")
        );
        let request = request_text(&served.await.unwrap()[0]);
        assert!(request.starts_with("GET /trips/7.json "), "{request}");
        assert_eq!(
            page_url(&link).as_deref(),
            Some("https://ridewithgps.com/trips/7")
        );
    }

    #[tokio::test]
    async fn a_collection_lists_its_routes_and_rides_in_order_without_an_account() {
        let page = r#"{"collection":{"id":5,"title":" Girona ","byline_name":"Yu"},
            "extras":[
              {"type":"collection_item","collection_item":{"item_id":9,"item_type":"Trip","position":2}},
              {"type":"collection_item","collection_item":{"item_id":8,"item_type":"Route","position":1}},
              {"type":"collection_item","collection_item":{"item_id":6,"item_type":"Segment","position":0}},
              {"type":"collection_item","collection_item":{"item_id":4,"item_type":"Route","deleted":true}}]}"#;
        let (site, served) = serve(vec![("200 OK", page.to_owned())]).await;
        let link =
            parse_collection_link("https://ridewithgps.com/collections/5?privacy_code=Ab").unwrap();

        let collection = RideWithGps::with_site(&site)
            .public_collection(&link)
            .await
            .unwrap();

        assert_eq!(collection.name, "Girona");
        assert_eq!(collection.creator, "Yu");
        let ids: Vec<&str> = collection.links.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(ids, ["8", "trip-9"]);
        let request = request_text(&served.await.unwrap()[0]);
        assert!(
            request.starts_with("GET /collections/5.json?extras=collection_items&privacy_code=Ab "),
            "{request}"
        );
    }

    #[test]
    fn a_page_tells_its_place_shape_and_a_walk_from_a_ride() {
        let ride = serde_json::json!({
            "name": " Girona ", "locality": "Girona", "administrative_area": "Cataluña",
            "country_code": "es", "track_type": "loop", "updated_at": 1_758_897_271,
            "track_points": [
                {"y": 42.0, "x": 2.8, "t": 0},
                {"y": 42.001, "x": 2.8, "t": 20},
                {"y": 42.001, "x": 2.8, "t": 600},
                {"y": 42.002, "x": 2.8, "t": 620},
            ]
        });
        let walk = serde_json::json!({"track_points": [
            {"y": 42.0, "x": 2.8, "t": 0}, {"y": 42.0001, "x": 2.8, "t": 10}]});
        let route = serde_json::json!({"name": "Sa Calobra", "updated_at": "2025-09-01T10:00:00Z",
            "activity_types": ["cycling:generic", "cycling:road"],
            "track_points": [{"y": 39.8, "x": 2.8}]});

        let facts = page_facts(&ride);

        assert_eq!(facts.name, "Girona");
        assert_eq!(facts.country, "ES");
        assert_eq!(facts.shape, "loop");
        assert_eq!(facts.revision, "1758897271");
        // 111 m in 20 s twice; the 580 s stop does not count.
        let kmh = facts.moving_kmh.unwrap();
        assert!((kmh - 20.04).abs() < 0.1, "{kmh}");
        assert!(page_facts(&walk).moving_kmh.unwrap() < 5.0);
        assert_eq!(page_facts(&route).moving_kmh, None);
        assert_eq!(
            page_facts(&route).activities,
            ["cycling:generic", "cycling:road"]
        );
        assert_eq!(facts.activities, Vec::<String>::new());
        assert_eq!(page_facts(&route).revision, "2025-09-01T10:00:00Z");
    }

    #[tokio::test]
    async fn a_collection_not_shown_to_anyone_says_so() {
        let (site, _served) = serve(vec![("404 Not Found", "{}".to_owned())]).await;
        let link = parse_collection_link("ridewithgps.com/collections/5").unwrap();

        let error = RideWithGps::with_site(&site)
            .public_collection(&link)
            .await
            .unwrap_err();

        assert!(matches!(error, UploadError::Rejected(ref why) if why.contains("collection")));
    }

    #[tokio::test]
    async fn a_ride_uploads_as_a_trip_once_processed() {
        let (site, served) = serve(vec![
            (
                "202 Accepted",
                r#"{"task":{"id":77,"status":"pending","items":[],"errors":[]}}"#.to_owned(),
            ),
            (
                "200 OK",
                r#"{"task":{"id":77,"status":"completed",
                    "items":[{"item_type":"trip","item_id":4242}],"errors":[]}}"#
                    .to_owned(),
            ),
        ])
        .await;

        let uploaded = RideWithGps::with_site(&site)
            .upload(&mut signed_in_as(), &activity())
            .await
            .unwrap();

        assert_eq!(uploaded.id, "4242");
        assert_eq!(uploaded.url, format!("{site}/trips/4242"));
        let requests = served.await.unwrap();
        let first = request_text(&requests[0]);
        assert!(first.starts_with("POST /api/v1/trips.json "));
        assert!(first.contains("filename=\"orqwa-20261206-071500.fit\""));
        assert!(first.contains("name=\"name\"\r\n\r\nHawk Hill\r\n"));
        assert!(request_text(&requests[1]).starts_with("GET /api/v1/tasks/77.json "));
    }

    #[tokio::test]
    async fn a_task_that_ends_otherwise_than_completed_says_why_at_once() {
        let (site, served) = serve(vec![
            (
                "202 Accepted",
                r#"{"task":{"id":77,"status":"pending","items":[],"errors":[]}}"#.to_owned(),
            ),
            (
                "200 OK",
                r#"{"task":{"id":77,"status":"failed","items":[],
                    "errors":[{"code":"parse_failed","message":"Unreadable file"}]}}"#
                    .to_owned(),
            ),
        ])
        .await;

        let error = RideWithGps::with_site(&site)
            .upload(&mut signed_in_as(), &activity())
            .await
            .unwrap_err();

        assert_eq!(
            error,
            UploadError::Rejected("Ride with GPS refused the ride: Unreadable file.".to_owned())
        );
        assert_eq!(served.await.unwrap().len(), 2, "no further polls");
    }

    #[tokio::test]
    async fn a_task_completed_at_the_last_poll_still_counts() {
        let pending = r#"{"task":{"id":77,"status":"pending","items":[],"errors":[]}}"#;
        let mut answers = vec![("202 Accepted", pending.to_owned())];
        answers.extend((1..POLLS).map(|_| ("200 OK", pending.to_owned())));
        answers.push((
            "200 OK",
            r#"{"task":{"id":77,"status":"completed",
                "items":[{"item_type":"trip","item_id":5}],"errors":[]}}"#
                .to_owned(),
        ));
        let (site, _served) = serve(answers).await;

        let uploaded = RideWithGps::with_site(&site)
            .upload(&mut signed_in_as(), &activity())
            .await
            .unwrap();

        assert_eq!(uploaded.id, "5");
    }

    #[tokio::test]
    async fn a_ride_already_there_counts_as_uploaded() {
        let (site, _served) = serve(vec![(
            "202 Accepted",
            r#"{"task":{"id":77,"status":"completed","items":[],
                "errors":[{"code":"duplicate","message":"This trip already exists",
                "item_type":"trip","item_id":4242}]}}"#
                .to_owned(),
        )])
        .await;

        let uploaded = RideWithGps::with_site(&site)
            .upload(&mut signed_in_as(), &activity())
            .await
            .unwrap();

        assert_eq!(uploaded.id, "4242");
    }

    #[tokio::test]
    async fn a_file_ride_with_gps_cannot_take_says_why() {
        let (site, _served) = serve(vec![(
            "202 Accepted",
            r#"{"task":{"id":77,"status":"completed","items":[],
                "errors":[{"code":"time_data_missing","message":"No timestamps"}]}}"#
                .to_owned(),
        )])
        .await;

        let error = RideWithGps::with_site(&site)
            .upload(&mut signed_in_as(), &activity())
            .await
            .unwrap_err();

        assert_eq!(
            error,
            UploadError::Rejected("Ride with GPS refused the ride: No timestamps.".to_owned())
        );
    }

    #[tokio::test]
    async fn an_account_not_signed_in_is_asked_to_connect() {
        let error = RideWithGps::new()
            .routes(&mut Credentials::new(), 1, "")
            .await
            .unwrap_err();

        assert!(matches!(error, UploadError::Unauthorized(_)));
    }
}
