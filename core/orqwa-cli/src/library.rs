//! Keeps the public route library's catalogue (R346, ADR 0102): adds the routes riders suggest,
//! takes in the rides of the collections whose owners share them, and checks every route
//! listed. Each route is prepared as Velorbit prepares a route to ride it, so its card tells
//! what the rider will ride. The repository's workflow runs this; it prints what changed, for
//! the pull request the maintainer reviews.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, bail};
use clap::{Args, Subcommand};
use orqwa_app::{paths, route_library};
use orqwa_domain::route_source::RouteLink;
use orqwa_domain::upload::UploadError;
use orqwa_storage::route_library::{self as stored, Catalogue, LibraryRoute, Source};
use orqwa_upload::rwgps::{self, PageFacts, RideWithGps};

/// The pause between requests to Ride with GPS, so that the library never burdens it.
const PAUSE: Duration = Duration::from_secs(2);

#[derive(Args)]
pub struct LibraryArgs {
    /// The catalogue to change.
    #[arg(long, default_value = "library/routes.json")]
    catalogue: PathBuf,
    /// Only use cached map and terrain data.
    #[arg(long)]
    offline: bool,
    #[command(subcommand)]
    command: LibraryCommand,
}

#[derive(Subcommand)]
enum LibraryCommand {
    /// Add routes or recorded rides on Ride with GPS by their links.
    Add {
        /// Links to routes (`ridewithgps.com/routes/…`) or rides (`…/trips/…`).
        links: Vec<String>,
        /// Who made them, as they show themselves there.
        #[arg(long, default_value = "")]
        creator: String,
    },
    /// Take in the rides new to the sources' collections, and check every route listed: one
    /// gone or made private leaves, one changed is prepared again.
    Sync {
        /// A collection on Ride with GPS to take in from now on, its link with its privacy code.
        #[arg(long)]
        add_source: Option<String>,
    },
    /// Remove routes by id, e.g. at their creator's request; they are not taken in again.
    Remove {
        /// Their ids, e.g. `rwgps:trip-336570585`.
        ids: Vec<String>,
    },
}

/// What a run changed, to tell.
#[derive(Default)]
struct Changes {
    added: Vec<String>,
    updated: Vec<String>,
    removed: Vec<String>,
    skipped: Vec<String>,
    short: Vec<String>,
    moved: Vec<String>,
    placed: Vec<String>,
    kept: Vec<String>,
}

impl Changes {
    fn print(&self) {
        for (title, names) in [
            ("Added", &self.added),
            (
                "Prepared again (changed on Ride with GPS, or prepared differently now)",
                &self.updated,
            ),
            ("Removed (gone or private)", &self.removed),
            ("Left out (no bike rides)", &self.skipped),
            ("Left out (shorter than 10 km)", &self.short),
            ("In these collections now", &self.moved),
            (
                "Placed on the map (their start was not listed)",
                &self.placed,
            ),
            (
                "Kept as they were (Ride with GPS could not be reached)",
                &self.kept,
            ),
        ] {
            if !names.is_empty() {
                println!("{title}:");
                for name in names {
                    println!("- {name}");
                }
            }
        }
        let changed = [
            &self.added,
            &self.updated,
            &self.removed,
            &self.skipped,
            &self.short,
            &self.moved,
            &self.placed,
        ];
        if changed.iter().all(|names| names.is_empty()) {
            println!("No change.");
        }
    }
}

pub async fn run(args: &LibraryArgs) -> Result<()> {
    let mut catalogue = read(&args.catalogue)?;
    let site = RideWithGps::new();
    let mut changes = Changes::default();
    match &args.command {
        LibraryCommand::Add { links, creator } => {
            for text in links {
                let link = site_link(text)?;
                let id = id_of(&link);
                if catalogue.routes.iter().any(|route| route.id == id) {
                    println!("{id} is listed already");
                    continue;
                }
                let page = site.public_page(&link).await?;
                if route_library::is_no_ride(&rwgps::page_facts(&page)) {
                    bail!("{id} is no bike ride: the library lists rides");
                }
                // Asked for again, after a removal: the maintainer sees it in review.
                catalogue.skipped.retain(|skipped| *skipped != id);
                let route = prepare(&link, &page, creator, None, args.offline).await?;
                changes.added.push(describe(&route));
                catalogue.routes.push(route);
                tokio::time::sleep(PAUSE).await;
            }
        }
        LibraryCommand::Sync { add_source } => {
            if let Some(text) = add_source {
                rwgps::parse_collection_link(text)
                    .with_context(|| format!("{text} is no link to a Ride with GPS collection"))?;
                if !catalogue.sources.iter().any(|source| source.link == *text) {
                    catalogue.sources.push(Source { link: text.clone() });
                }
            }
            take_in(&site, &mut catalogue, args.offline, &mut changes).await?;
            check(&site, &mut catalogue, args.offline, &mut changes).await;
        }
        LibraryCommand::Remove { ids } => {
            for id in ids {
                let before = catalogue.routes.len();
                catalogue.routes.retain(|route| route.id != *id);
                if catalogue.routes.len() == before {
                    bail!("the library lists no route {id}");
                }
                catalogue.skipped.push(id.clone());
                changes.removed.push(id.clone());
            }
        }
    }
    write(&args.catalogue, &catalogue)?;
    changes.print();
    Ok(())
}

/// The rides new to the sources' collections, prepared and listed; what is no bike ride or a very
/// short one is left out and remembered as such. Every route listed is told which of the collections it is in now,
/// so that one renamed or changed there is so in the library (R368).
async fn take_in(
    site: &RideWithGps,
    catalogue: &mut Catalogue,
    offline: bool,
    changes: &mut Changes,
) -> Result<()> {
    let mut within: HashMap<String, Vec<String>> = HashMap::new();
    let mut added = HashSet::new();
    for source in catalogue.sources.clone() {
        let link = rwgps::parse_collection_link(&source.link)
            .with_context(|| format!("{} is no link to a collection", source.link))?;
        let collection = site.public_collection(&link).await?;
        tokio::time::sleep(PAUSE).await;
        for link in collection.links {
            let id = id_of(&link);
            let names = within.entry(id.clone()).or_default();
            if !collection.name.is_empty() && !names.contains(&collection.name) {
                names.push(collection.name.clone());
            }
            let known = catalogue.routes.iter().any(|route| route.id == id)
                || catalogue.skipped.contains(&id);
            if known {
                continue;
            }
            let page = match site.public_page(&link).await {
                Ok(page) => page,
                Err(error) => {
                    eprintln!("{id}: {error}");
                    continue;
                }
            };
            tokio::time::sleep(PAUSE).await;
            let facts = rwgps::page_facts(&page);
            if route_library::is_no_ride(&facts) {
                changes.skipped.push(format!("{} ({id})", facts.name));
                catalogue.skipped.push(id);
                continue;
            }
            let route = match prepare(&link, &page, &collection.creator, None, offline).await {
                Ok(route) => route,
                // One ride without a usable track keeps none of the others out.
                Err(error) => {
                    eprintln!("{id}: {error:#}");
                    continue;
                }
            };
            if route_library::is_too_short(route.length_m) {
                changes.short.push(describe(&route));
                catalogue.skipped.push(id);
                continue;
            }
            changes.added.push(describe(&route));
            added.insert(route.id.clone());
            catalogue.routes.push(route);
        }
    }
    for route in &mut catalogue.routes {
        let collections = within.remove(&route.id).unwrap_or_default();
        if route.collections != collections && !added.contains(&route.id) {
            changes.moved.push(format!(
                "{} ({}): {}",
                route.name,
                route.id,
                if collections.is_empty() {
                    "in none".to_owned()
                } else {
                    collections.join(", ")
                }
            ));
        }
        route.collections = collections;
    }
    Ok(())
}

/// Every route listed, read again: one gone or made private leaves the library, one changed is
/// prepared again, keeping its name and when it joined.
async fn check(
    site: &RideWithGps,
    catalogue: &mut Catalogue,
    offline: bool,
    changes: &mut Changes,
) {
    let mut kept = Vec::new();
    for mut route in std::mem::take(&mut catalogue.routes) {
        let Some(link) = rwgps::parse_link(&route.link) else {
            changes
                .removed
                .push(format!("{} (not a Ride with GPS link)", route.name));
            continue;
        };
        let page = site.public_page(&link).await;
        tokio::time::sleep(PAUSE).await;
        match page {
            Err(UploadError::Rejected(why)) => {
                changes
                    .removed
                    .push(format!("{} ({}): {why}", route.name, route.id));
            }
            Err(error) => {
                changes.kept.push(format!("{}: {error}", route.name));
                kept.push(route);
            }
            Ok(page) => {
                let facts = rwgps::page_facts(&page);
                let current = route.prepared_with == stored::PREPARATION;
                if facts.revision == route.revision && current {
                    // Listed before starts were (R408): nothing else of it changed.
                    if route.start.is_none() {
                        route.start = start(&page);
                        if route.start.is_some() {
                            changes.placed.push(describe(&route));
                        }
                    }
                    kept.push(route);
                    continue;
                }
                match prepare(&link, &page, &route.creator, Some(&route), offline).await {
                    Ok(again) => {
                        changes.updated.push(describe(&again));
                        kept.push(again);
                    }
                    Err(error) => {
                        changes.kept.push(format!("{}: {error:#}", route.name));
                        kept.push(route);
                    }
                }
            }
        }
    }
    catalogue.routes = kept;
}

/// Where the route or ride `page` shows starts; `None` if its track cannot be read.
fn start(page: &serde_json::Value) -> Option<[f64; 2]> {
    let gpx = String::from_utf8(rwgps::page_gpx(page).ok()?).ok()?;
    let first = *orqwa_routes::track_points(&gpx).ok()?.first()?;
    Some(route_library::start_of(first))
}

/// The catalogue entry of the route or ride `page` shows, prepared as Velorbit prepares it to
/// ride, with the name and date of `listed` where it is listed already.
async fn prepare(
    link: &RouteLink,
    page: &serde_json::Value,
    creator: &str,
    listed: Option<&LibraryRoute>,
    offline: bool,
) -> Result<LibraryRoute> {
    let facts: PageFacts = rwgps::page_facts(page);
    let gpx = rwgps::page_gpx(page)?;
    let dir = std::env::temp_dir().join(format!("velorbit-library-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("{}.gpx", link.id));
    std::fs::write(&file, &gpx)?;
    let cache = paths::cache_dir();
    let imported = orqwa_app::import_route(
        &file,
        &cache,
        offline,
        &orqwa_domain::files::UsedFiles::default(),
        &mut |_, _, _| {},
    )
    .await
    .map_err(anyhow::Error::msg)?;
    let _ = std::fs::remove_dir_all(&dir);
    let points: Vec<(f64, f64)> = imported
        .route
        .points()
        .iter()
        .map(|p| (p.lat, p.lon))
        .collect();
    let countries = orqwa_app::countries(&points, &cache, offline, &mut |_, _, _| {})
        .await
        .unwrap_or_default();
    // Found none this time: a route does not leave its country.
    let countries = match listed {
        Some(route) if countries.is_empty() => route.countries.clone(),
        _ => countries,
    };
    let today = stored::date_of(SystemTime::now());
    let about = route_library::About {
        id: id_of(link),
        link: rwgps::page_url(link).context("a link to no route")?,
        name: listed.map_or(facts.name.clone(), |route| route.name.clone()),
        creator: creator.to_owned(),
        place: facts.place,
        region: facts.region,
        shape: facts.shape,
        revision: facts.revision,
        added: listed.map_or(today, |route| route.added.clone()),
        collections: listed.map_or_else(Vec::new, |route| route.collections.clone()),
    };
    Ok(route_library::catalogue_entry(
        &imported.route,
        countries,
        about,
    ))
}

/// The id a course prepared from `link` records as its source.
fn id_of(link: &RouteLink) -> String {
    format!("{}:{}", route_library::PLATFORM, link.id)
}

fn site_link(text: &str) -> Result<RouteLink> {
    rwgps::parse_link(text)
        .with_context(|| format!("{text} is no link to a route or ride on Ride with GPS"))
}

#[allow(clippy::cast_possible_truncation)] // a route's kilometres and metres, to tell
fn describe(route: &LibraryRoute) -> String {
    format!(
        "{} ({}): {:.1} km, {} m up, {}",
        route.name,
        route.id,
        route.length_m / 1000.0,
        route.elevation_gain_m.round() as i64,
        route.link
    )
}

fn read(path: &Path) -> Result<Catalogue> {
    if !path.exists() {
        return Ok(Catalogue {
            format: stored::FORMAT,
            ..Catalogue::default()
        });
    }
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    let catalogue =
        stored::parse(&bytes).with_context(|| format!("{} is no catalogue", path.display()))?;
    if catalogue.format > stored::FORMAT {
        bail!(
            "{} has format {}; this velo^orbit writes {}",
            path.display(),
            catalogue.format,
            stored::FORMAT
        );
    }
    Ok(catalogue)
}

fn write(path: &Path, catalogue: &Catalogue) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, stored::to_json(catalogue)?)
        .with_context(|| format!("cannot write {}", path.display()))
}
