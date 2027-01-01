# ADR 0013 — Activity uploads

- Status: accepted
- Date: 2026-10-12

## Context

R29 asks for uploads to Strava, intervals.icu, Garmin Connect, TrainingPeaks and Komoot behind
one interface (R4). ORQWA is open source and has no server of its own (R3). The platforms let
an app in differently. As of October 2026:

- **intervals.icu** takes a personal **API key**, sent with Basic auth, for a rider's own data.
  Its OAuth needs a client secret.
- **Strava** has OAuth only, and every token request needs the application's **client
  secret**: there is no public-client (PKCE) flow. A secret inside an open-source app is public,
  which breaks the Strava API Agreement. A new API application needs a Strava subscription and
  serves its owner alone (10 athletes after an upgrade, more only after Strava's review).
- **Garmin Connect** has paused new applications to its Connect Developer Program, and its
  Activity API reads activities rather than taking them.
- **TrainingPeaks** and **Komoot** give API access to approved commercial partners only.

## Decision

- **`ActivityUploader`** (`orqwa-domain::upload`) is object-safe, so all platforms sit in one
  list (`orqwa_upload::platforms()`). It has:
  - an id and a name;
  - the **fields** the rider types in to connect, with a help text and a link;
  - `connect`, which checks what was entered with the platform;
  - `upload`, which takes a FIT file, the ride's name (R50) and ORQWA's id for it.

  Its operations return boxed futures. It comes with its first platform, not its second as
  the other plugin traits do: the second (Strava) is decided and planned.
- **Credentials belong to the platform.** They are a string map it fills on `connect` and gets
  back for every upload, changed in place when, say, a token is renewed. ORQWA stores it per
  rider, as given, in `profiles/<id>/accounts.toml`. A new platform needs no change to storage,
  the app layer or the interface.
- **intervals.icu first**, with the rider's API key: no login, no approval, nothing to register.
  An activity intervals.icu already has (it compares files) counts as uploaded.
- **Where a ride went is kept with the ride**, in its JSON metadata (`uploads`: platform id →
  activity id and page), so it syncs with the ride (ADR 0002) and the history links to it.
- **Uploads only go out when the rider asks**, from the summary or the history (amended below:
  also automatically, per account).
- Garmin Connect, TrainingPeaks and Komoot are left out until they let open-source apps in.
  Until then rides reach them through the FIT export (R28) and the platform's own import.

## Consequences

- No secret of ORQWA's to keep and no server.
- The accounts file holds secrets as plain text. On macOS and Linux only its owner can read it;
  it syncs with the data directory. An OS keychain would keep it off the disk but needs a new
  dependency, and the key would no longer follow the rider to another computer. Left for later.
- A ORQWA from before uploads that renames an uploaded ride writes its JSON without `uploads`.
  The ride then shows as not uploaded; uploading it again links the activity the platform
  already has.
- Strava fits the same interface. Its OAuth login in the browser adds a parameter to
  `connect` when it comes (see the Strava amendment).

## Amendment — 2026-10-12: automatic uploads (R60)

- Each account can be set to **upload automatically**. A ride goes up when the rider keeps it
  with **Done** on its summary: the ride is saved before the summary, where it may still be
  renamed or discarded, so saving is too early.
- **Uploads take turns**, one at a time. Each reads the account's credentials when its turn
  comes and stores renewed ones before the next starts. Platforms that renew tokens with every
  use (Strava) accept only the newest one, so two uploads of one account must not renew
  side by side.
- A ride on its way to a platform is not sent there again, and a kept ride already there is
  skipped. A failed automatic upload leaves the ride to upload from the history; it does not
  open the connect dialog by itself.

## Amendment — 2026-10-12: Strava

Options for Strava, which needs the client secret for every token request:

- **ORQWA's own application, its secret built in**: against the API Agreement, and one
  athlete until Strava reviews it.
- **ORQWA's own application and a token service holding the secret**: a server to run for good,
  Strava's review past 10 athletes, and every rider's tokens passing through ORQWA's
  infrastructure.
- **Each rider's own Strava API application**: no secret to leak and no server, within the
  single-athlete capacity; the rider creates the application once.

Decision:

- **Strava connects through the rider's own API application**: its Client ID and Client
  Secret in the dialog, then the login in the browser, asking for `activity:write` only.
- **OAuth platforms share `orqwa_upload::oauth`**: the authorization code comes back over a
  loopback redirect (RFC 8252). For the login only, ORQWA listens on `127.0.0.1` at a free
  port and checks the `state`. While the browser waits, ORQWA trades the code for tokens, so
  the page it then shows says how it ended. Access tokens are renewed shortly before they
  expire, in the upload's turn (Strava's refresh tokens rotate). The rider can cancel a login.
- `ActivityUploader::connect` gets the rider's **browser** (a way to open the login and the
  pages to come back to, in the rider's language), and `disconnect` withdraws a platform's
  grant (RFC 7009) as the rider disconnects or is deleted; best effort.
- Rides go up as FIT files marked as on a trainer (amended below: only those without a
  route), named after the ride; Strava processes them for a few seconds, and ORQWA waits for
  the activity. One Strava already has counts as uploaded.
- The API stays at `www.strava.com/api/v3`; Strava's new host (`api-v3.strava.com`) only
  opens in 2027. Tokens already go in the `Authorization` header, and access is revoked with
  `/oauth/revoke`, as Strava requires from June 2027.

Consequences:

- Every rider uploading to Strava needs a Strava subscription and a few minutes to create the
  application, explained in the dialog and in [uploads.md](../uploads.md). Without one Strava
  switches the application off: logging in still works, uploads are refused with `403`
  (`Application` `Status` `Inactive`). ORQWA says the subscription is missing instead of
  asking to connect again; only a `401` means connecting again.
- Should Strava offer a public-client (PKCE) flow, Strava can move to an application of
  ORQWA's with an id only; accounts connected before keep working as they are.

## Amendment — 2026-10-16: the plan read through the same account (R81, #187)

intervals.icu holds many riders' training plans. `ActivityUploader` gains `holds_plan` and
`planned(credentials, day)`: a platform that keeps the plan answers with the day's calendar
entries, each as a ZWO file where it has steps, which `orqwa-workouts` parses like an imported
file. The app asks every such platform with an account when the Workouts tab opens, with the
computer's local date, and lists what came under ids `planned:<platform>:<entry>` ahead of the
library; the list lives in memory only, so ORQWA stores nothing of the plan and plans nothing
itself (R21). The credentials go the same way as for uploads, renewed if the platform renews
them. A planned ride without steps cannot be ridden as a workout and is left out.

## Amendment — 2026-10-24: rides along a route keep their map on Strava (#354)

Strava hides the map of every activity marked as on a trainer. A ride along a route, a
workout on a course included (R58), goes up without the mark: its FIT file carries the
positions and the virtual-activity sub sport, so Strava files it as a virtual ride with its
map. Only a ride without positions, a workout on its own (R56), is still marked as on a
trainer, which Strava would conclude by itself from the missing positions. `Activity` says
which with `along_route`, taken from the FIT file's positions as the app reads it for upload.
Rides Strava took before keep their mark; the rider can remove the Indoor tag on Strava.

## Amendment — 2026-12-06: Ride with GPS, and routes through the same account (R325, R335)

Ride with GPS serves no route, not even a public one, without a signed-in user. Its OAuth
needs a client secret like Strava's. Its API also documents Basic authentication for an
application of one user: an API key and an authentication token, which it gives for the
user's email and password. Anyone may create an API client, without review or a plan.

- **Ride with GPS connects with the rider's own API key** and their email and password, once.
  The password goes to Ride with GPS to get the token and is not kept; the key and the token
  are stored like other credentials. Tokens do not expire, so nothing is renewed.
- **Routes come through the same account.** `ActivityUploader::route_source` gives a
  platform's `RouteSource` (`orqwa-domain::route_source`), where it has one: the rider's routes
  a page at a time, their collections, a link's route, and a route as GPX for the import.
  Ride with GPS has one; intervals.icu and Strava do not. The Courses screen lists them
  (R335).
- Rides go up as trips from the FIT file. Ride with GPS processes it in the background;
  Velorbit polls the task, and a duplicate it reports names the trip it already has.
- **Automatic uploads by default, and kept until they go up (R336).**
  `ActivityUploader::uploads_by_default` says whether a newly connected account uploads by
  itself: yes for most platforms, no for Ride with GPS, which riders connect for routes. An
  automatic upload is written to the rider's `upload-queue.json` (`orqwa-storage::upload_queue`,
  rides named relative to the data folder so the queue syncs with it) before it starts, and
  leaves it once the ride is there or the platform refused it. What fails for a passing reason
  is tried again on the next kept ride, at start, on a rider switch and on reconnecting. A sign-in
  the platform turns down sets `needs_reconnect` on the stored account, shown as **Reconnect**.

## Amendment (2026-12-07): Strava without a subscription (R354)

Since June 2026 Strava requires a subscription of whoever owns an API application, so each
rider's own application (above) costs that rider a subscription. Velorbit does not ship an
application of its own: Strava has no flow without the client secret (no PKCE), a secret built
into an open-source download is extractable and against Strava's API Agreement, and a
token-exchange server would be Velorbit's first server. Instead, **Upload to Strava…** uses
Strava's own free upload page: Velorbit saves the ride's FIT file to the Downloads folder, puts
its full path on the clipboard, opens `https://www.strava.com/upload/select` and shows which
keys paste the path into the page's file picker on this system. Connecting the rider's own
application stays, labelled as needing a subscription, for automatic uploads.

## Amendment (2026-12-31): Strava after every ride (R427)

**Done** on a ride's summary opens Strava's upload page by itself for riders without a connected
account, and saves the ride's pictures, unless they untick it. Strava's API still takes no pictures
(R366), so adding those stays with the rider, connected or not. Once a connected account has the
ride, its edit page and the pictures' folder open beside each other (R432).
