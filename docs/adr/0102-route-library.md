# ADR 0102: The public route library

- Status: accepted (2026-12-07)
- Date: 2026-12-07
- Requirement: R346

## Context

Riders want a good route to ride indoors without hunting for one, chosen by distance, by how
much it climbs, or by where it is. The maintainer asked for a library of routes in Velorbit. It
starts from their Ride with GPS collection "Girona-Mallorca 2025", updates itself and takes
routes from riders. It sits beside the rider's own courses as a second collection.

Requirements (2026-12-07), from a survey of existing route-library implementations:

- **Search.** Filters on distance and climbing; country, gradient and duration; a ridden
  marker; persistent sort order; uncapped, counted results.
- **Path to riding.** One action from a library entry to a prepared course; no ride starting
  on an incomplete download.
- **Contributions.** Review before listing. Entries disappear when the source route becomes
  private, so listed routes must be re-checked. Typical defects: elevation spikes, tracks
  doubling back, starts at a home address.
- **Ride with GPS.** Its documented API needs an API key and a signed-in user. The website
  shows public routes, recorded rides (trips) and collections shared by link to anyone, and
  serves the same pages as JSON. Velorbit's account-free download (R341) already reads that
  JSON. The maintainer decided (2026-12-07) that the library uses the public links only: no API
  key and no account.

## Decision

1. **A catalogue, not a copy.** The library is one JSON file, `library/routes.json` in the
   repository, served from `raw.githubusercontent.com`. Each entry holds only what a rider
   needs to choose a route:
   - its id and link;
   - name and creator;
   - length, climbing and steepest grade;
   - countries, region and the town it starts in;
   - shape (loop, out and back, point to point);
   - a line and an elevation profile of about 200 points each, thinned to whole metres;
   - the date it was added, and the revision Ride with GPS gives it.

   The track itself is downloaded from Ride with GPS only when a rider adds the route, as a
   pasted link is (R341). From then on it is their course. The file has a format number.
2. **Routes and recorded rides.** A collection holds both, and the seed collection holds
   recorded rides. A recorded ride's id is `trip-<n>` (`rwgps:trip-<n>` as a course's source),
   downloaded from `/trips/<n>.json`. Ride with GPS gives no activity type for a trip, so
   walks and hikes are recognised by speed: moving slower than 8 km/h, they are left out and
   listed as skipped, so later syncs do not take them in again. Measured on the seed, hikes
   averaged 3.8 to 4.7 km/h moving and the slowest ride 13 km/h.
3. **Prepared as Velorbit prepares a course.** `orqwa-cli library add|sync|remove` runs the
   same online import as the app: the terrain model, map data and smoothing. The library's
   figures are therefore the ones the rider gets after adding a route. A route the import
   cannot read is not listed.
4. **Two collections in Courses.** A switch at the top of Courses picks **My routes** (the
   rider's own courses, private and offline as before) or **Public library**, and is
   remembered. Both share one search, the filters (terrain, length, country, **Not ridden
   yet**), the sort orders and the groups, and every match is counted. A library card shows
   its line, figures, start town and the rider's estimated time. It is marked **Ridden** or
   **In My routes** by the course made from it: a course made from a library route keeps the
   route's link as its source. A card opens a dialog with the profile, the creator, the start
   and the shape. **Add to My routes** downloads, prepares and opens the course; for a route
   already added, the same button opens that course.
5. **Updates.** The app asks for the catalogue only after the rider has opened the Public
   library. It then asks at most once a day, never during a ride, with `If-None-Match`, and
   keeps the last copy for browsing offline. A changed catalogue replaces it whole, and the app
   says how many routes are new. One that does not parse is ignored.
6. **Contributions through GitHub.** **Suggest a route** in the library, and **Share to the
   public library** on the page of a course from Ride with GPS, open a GitHub issue form with
   the link filled in. A box to tick says the rider made the route or has its creator's
   permission. Nothing leaves the rider's computer until they submit the form. The
   `Route library` workflow reads the issue (passing its text to the shell only through the
   environment, and only a Ride with GPS link to the tool), runs `library add` and opens a pull
   request for the maintainer to review. Without the ticked box, or for any other link, it
   answers on the issue instead.
7. **Keeping it healthy.** Every week the workflow runs `library sync`. It takes in rides new
   to the source collections and re-reads every route. Ride with GPS refusing a route (gone or
   made private) removes it, a changed revision prepares it again, and a network error keeps
   it. The changes come as a pull request. Each route has **Report a problem**, a second issue
   form; a creator who asks for removal gets it.
8. **Credit.** The dialog names the creator and links to the route on Ride with GPS. Ride with
   GPS's logo is not used, so as not to suggest it endorses Velorbit.

## Consequences

- No new dependency: the catalogue is JSON read with serde and drawn with what Courses already
  uses, and the conditional download uses the update checker's HTTP client.
- One more server, `raw.githubusercontent.com`, at most daily and only for riders who opened
  the library, listed in the README's network table.
- The workflow reads Ride with GPS's undocumented public JSON, as R341 does. If that changes,
  the weekly sync fails visibly and the catalogue already published keeps working.
- Seeding showed one-sided terrain spikes at a route's first and last samples. Smoothing kept
  them, so a ride in Girona claimed a 224 % steepest grade. Route import now levels the ends,
  raising `orqwa_world::GENERATOR` to 54. Every course starting beside a river bank or a cliff
  benefits, not only the library's. Four recorded rides still show 45 % to 58 % in one step
  where the track doubles back on a hairpin and the terrain model differs between the two
  passes. This is an open problem of route import, not of the library.
- One file holds thousands of routes at about 25 KB each before compression (the seed: 10
  routes, 251 KB). Past a few hundred routes, the line and profile move to a file per route.

## Amendment 2026-12-10: collections and other sports

Each route names the source collections it is in (`collections`, R368). The sync rebuilds this from
the sources every time, so a renamed or changed collection needs no care. The names are in the
route rather than in a list of collections because a reader needs nothing else, and older
Velorbits ignore the field: the format stays 1.

Speed alone no longer tells the rides. A collection of planned routes has no speeds, but Ride with
GPS gives those `activity_types`; a run can be faster than 8 km/h, but its device names it. The
speed limit stays at 8 km/h: the climbs to Alpe d'Huez and Mont Ventoux in "France 2024" and
"France 2023" were ridden at 8.6 and 8.7 km/h.

## Amendment 2026-12-09: adding a route does not build its world

Adding a route built its 3D world, only because the terrain the course file carries was
downloaded along the way. `App::add_route` now visits the corridor's terrain instead
(`orqwa_world::visit_terrain`) and leaves the world to Ride (R370). On the Oberalp fixture, adding
took 17 s instead of about 45 s, 4 s with its data cached; the file still builds the whole world
offline.

## Amendment 2026-12-09: no videos in the library

A video course's video stays on the rider's computer, as before (R17, R35): the course file
refers to it and riders share both files themselves. The library lists no videos and gains no
field for them: hosting them would cost storage and bandwidth Velorbit has no server for, and
each video carries its own licence. A later library could link to videos their creators host,
under a licence that allows it; that would need a decision of its own.


## Amendment 2026-12-15: maps on the cards (R408)

A library card drew its line on a plain grid: the catalogue's track is in metres from the start,
and the start was not listed, so nothing could place it on a map. Each route now has `start`, its
latitude and longitude to five decimals (about a metre). Older Velorbits ignore the field, so the
format stays 1. The sync fills in a missing start from the route's page without preparing the
route again. Where a route starts is nothing new to tell: its page shows the whole track.

The app draws the map itself instead of downloading a picture. Pictures in the repository would
need a GPU in the workflow and grow it by about 300 KB a route. The tiles come from OpenFreeMap at
the zoom of a course's own map picture, six to eight for each route, when its card first comes
into view. The picture is kept in the cache under `library-maps/`, named after the route's start,
track and profile, so a changed route gets a new one.
