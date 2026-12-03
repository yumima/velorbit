# Rouvy baseline (state as of 2026-12-03)

Note on sourcing: support.rouvy.com returned HTTP 403 to direct fetches. Facts attributed to Rouvy support articles below were read only through search-result extracts of those pages, not the full article text. They are marked "(search extract)". rouvy.com marketing pages, DC Rainmaker, BikeRadar, the5krunner and grimpa.cc were fetched and read directly.

## 1. Subscription prices, tiers, free trial, supported platforms (Linux?)

### Takeaway
Rouvy is a paid subscription at USD 19.99/month or 179.99/year for one rider (Duo and Group tiers above that), with a 7-day trial and a permanent free allowance of about 20 km/month. It has no Linux client: official platforms are Windows, macOS, iOS/iPadOS, Android and Apple TV only. Since 29 April 2026 Rouvy is owned by Zwift but operates and is priced separately.

### Cited Findings
- Current list prices (USD, fetched 2026-12-03): Single 19.99/month or 179.99/year (1 rider); Duo 29.99/month or 249.99/year (2 riders); Group 59.99/month or 499.99/year (up to 5 riders) — [rouvy.com/en/pricing](https://rouvy.com/en/pricing)
- All plans start with a 7-day free trial, then bill at full monthly or yearly price; cancel anytime — [rouvy.com/en/pricing](https://rouvy.com/en/pricing)
- Free version: about 20 km of riding per month plus workouts, training plans and challenges; no events, pausing or loyalty discounts — [rouvy.com/en/pricing](https://rouvy.com/en/pricing)
- Subscription can be paused up to 180 days; while paused the 20 km/month free allowance applies, or a Daily Pass can be bought — [rouvy.com/en/pricing](https://rouvy.com/en/pricing)
- Rouvy support pricing article states prices effective from 15 July 2025, plans sold only on rouvy.com, currency fixed by location, pause allowed once per calendar year (search extract) — [Rouvy support: ROUVY Pricing](https://support.rouvy.com/hc/en-us/articles/35894370548369)
- EUR prices mirror USD numerically: EUR 19.99/month or 179.99/year single — [grimpa.cc comparison page (competitor marketing)](https://www.grimpa.cc/vs/rouvy)
- GBP prices: Single 17.99/month or 159.99/year; Duo 26.99 / 229.99; Group 53.99 / 449.99 (article dated 17 Oct 2025) — [BikeRadar Rouvy guide](https://www.bikeradar.com/advice/buyers-guides/rouvy-everything-you-need-to-know)
- An independent price check on 9 Nov 2026 confirms Rouvy Single at USD 19.99/month, 179.99/year, 7-day trial then 20 km a month — [the5krunner app comparison](https://the5krunner.com/2026/11/09/indoor-cycling-apps-compared/)
- Trial length conflict: BikeRadar (Oct 2025) says 14-day trial — [BikeRadar](https://www.bikeradar.com/advice/buyers-guides/rouvy-everything-you-need-to-know); contradicted by Rouvy's own pricing page (7 days) — [rouvy.com/en/pricing](https://rouvy.com/en/pricing)
- Platforms: app available for Windows, Mac, iOS, Android and Apple TV (release pages for 4.4 Dec 2025 and 4.7 Sept 2026) — [Rouvy What's New Sept 2026](https://rouvy.com/whats-new/september-26); [Rouvy What's New Dec 2025](https://rouvy.com/whats-new/december-25)
- Minimum OS versions: Windows 10 build 19043, macOS 12.0 Monterey, tvOS 17, Android 11, iOS 16; Chromebook and Android TV are explicitly not supported (search extract) — [Rouvy support: System Requirements](https://support.rouvy.com/hc/en-us/articles/360018756118-ROUVY-System-Requirements)
- Zwift acquired Rouvy (including FulGaz), announced 29 April 2026; terms undisclosed; Rouvy CEO Petr Samek stays; "Both Zwift and ROUVY will continue to operate independently, with differentiated roadmaps and subscription packages"; no cross-access, no bundle "at this point"; Zwift says it is not raising prices on either — [DC Rainmaker](https://www.dcrainmaker.com/2026/04/zwift-acquires-rouvy-including-fulgaz.html); [Bicycle Retailer](https://www.bicycleretailer.com/industry-news/2026/04/29/zwift-acquires-fellow-indoor-platform-rouvy); [Zwift FAQ](https://support.zwift.com/en_us/zwift-and-rouvy-faq-ByG7Av0be)
- Rouvy 4.7 (Sept 2026) added account linking with Zwift and TrainerRoad workout import — [Rouvy What's New Sept 2026](https://rouvy.com/whats-new/september-26)
- Rouvy bought FulGaz in January 2025 and BKOOL in July 2025; the BKOOL app was wound down on 30 Nov 2025 and users migrated to Rouvy — [Rouvy press release](https://rouvy.com/press/ROUVY-announces-merging-of-BKOOL-into-ROUVY-platform); [BikeRadar](https://www.bikeradar.com/news/rouvy-buys-bkool-2025)

### Inferences
- Linux is absent from every official platform list and from the system-requirements extract, and Chromebook/Android TV are explicitly excluded; treat Rouvy as having no Linux support. No source states "Linux unsupported" in those words.
- For a user who wants free and no subscription, Rouvy's only free path is the 20 km/month allowance, which is roughly one short ride per month, and GPX import is subscriber-only (see section 4).

### Gaps
- No evidence found either way on running the Windows client under Wine/Proton; a targeted search returned nothing Rouvy-specific. ProtonDB is not applicable (Rouvy is not on Steam, unverified).
- Daily Pass price not found.
- Could not read the full support pricing article directly (403), so regional price variations are unconfirmed.

## 2. How Rouvy renders routes; what the user sees

### Takeaway
Rouvy is video-first: the rider sees pre-recorded point-of-view footage of a real road whose playback speed follows the rider's virtual speed, with (on "AR" routes) 3D avatars composited onto the road. It is not a generated 3D world. Routes without video ("map routes") show only a map view and stats.

### Cited Findings
- Rouvy "places an augmented reality avatar of yourself and other riders in videos of real-life roads"; video is combined with elevation data; avatars can be other users, ghosts or virtual partners (own past records) and can be turned off — [BikeRadar, 17 Oct 2025](https://www.bikeradar.com/advice/buyers-guides/rouvy-everything-you-need-to-know)
- More than 1,300 routes support AR; about 245,697 km of video routes cited, plus thousands of plain POV routes (Oct 2025 figure) — [BikeRadar](https://www.bikeradar.com/advice/buyers-guides/rouvy-everything-you-need-to-know)
- "Omnimode" routes are video only with no avatars; playback speed follows pedalling, trainer resistance follows gradient, and the view can be turned to look behind — [BikeRadar](https://www.bikeradar.com/advice/buyers-guides/rouvy-everything-you-need-to-know)
- "Corner braking" adjusts speed entering and exiting corners — [BikeRadar](https://www.bikeradar.com/advice/buyers-guides/rouvy-everything-you-need-to-know)
- Rouvy 4.7 (Sept 2026) "Enhanced videos": improved clarity and playback consistency at different speeds and frame rates with fewer distortions; Teleport now previews video at the target location — [Rouvy What's New Sept 2026](https://rouvy.com/whats-new/september-26)
- Rouvy 4.4 (Dec 2025): climbs categorised to a global standard, a real-time climb widget, one climb segment per route — [Rouvy What's New Dec 2025](https://rouvy.com/whats-new/december-25)
- Route types include "map routes" (also called GPX routes) that have no video: the rider follows a course on a map view with stats on screen (search extract) — [Rouvy support: Route types and labels](https://support.rouvy.com/hc/en-us/articles/4405543616529-Route-types-and-labels-on-ROUVY)
- Competitor Zwift is 3D virtual worlds; a "Zwift Plus" tier at USD 299.99/yr is reported to add filmed video routes (single source, Nov 2026) — [the5krunner](https://the5krunner.com/2026/11/09/indoor-cycling-apps-compared/)

### Inferences
- An open-source replacement matching Rouvy's core experience needs (a) geo-synced video with frame position mapped to distance along a GPS track and variable-rate playback, and (b) optionally avatar compositing. Matching only the GPX-import experience needs just a map view plus gradient control, which is a much lower bar.

### Gaps
- No technical source found on how video frames are synced to GPS (per-frame timestamps vs distance index) or how AR road geometry is built. Unknown.
- Video resolution/bitrate and whether video streams or downloads were not confirmed.

## 3. Gradient simulation: protocols, reality level, smoothing, physics, downhill

### Takeaway
Rouvy controls trainers over Bluetooth (FTMS), ANT+ (FE-C) and, on newer trainers, Wi-Fi, sending route gradient in simulation mode; a "reality level" setting scales the gradient (100% = true slope) and anything under 100% disqualifies the ride from leaderboards. Rouvy does not publish its physics constants; only weight, height, bike weight and drafting are confirmed as inputs.

### Cited Findings
- Rouvy supports built-in Bluetooth 4.0+ and ANT+ via USB 2.0 dongle; USB Bluetooth dongles on Windows are not supported; many newer trainers can also connect by Wi-Fi (search extract) — [Rouvy support: Connecting smart trainers](https://support.rouvy.com/hc/en-us/articles/360018673938-Connecting-smart-trainers-and-smart-bikes); [Rouvy support: ANT+ and Bluetooth troubleshooting](https://support.rouvy.com/hc/en-us/articles/12089630403345-ANT-and-Bluetooth-Connection-Troubleshooting)
- Bluetooth control is via FTMS; older Tacx Neo V1/V2 with their own Bluetooth protocol are not compatible over Bluetooth (forum report, search extract) — [Bike Forums thread](https://m.bikeforums.net/showthread.php?styleid=9&t=1300014)
- Trainer must be paired as "Controllable", not only as a power source, and no other app or head unit may be connected and overriding resistance (search extract) — [Bike Forums thread](https://m.bikeforums.net/showthread.php?styleid=9&t=1300014)
- Reality level: at 100% resistance matches the route's actual gradients; lower makes climbs easier, higher makes them harder; rides below 100% do not count for leaderboards, challenges or segment trophies; teleporting also disqualifies (search extract) — [Rouvy support: Unified Riding Mode](https://support.rouvy.com/hc/en-us/articles/40097785585425-Unified-Riding-Mode-One-Way-to-Ride)
- User report: at 50% reality level a 10% slope becomes 5%, equivalent to Zwift trainer difficulty (search extract) — [Wahoo forum thread](https://wahoox.forum.wahoofitness.com/t/need-help-from-former-or-current-rouvy-users/20952?page=2)
- Conflicting user report: in Rouvy the setting is "a W scaling factor", meaning fewer watts are needed for the same speed (anecdotal, search extract) — [Bike Forums](https://www.bikeforums.net/indoor-stationary-cycling-forum/1300014-rouvy-resistance-settings-2.html)
- A separate "Slope Control" workout mode exists (title only seen) — [Rouvy support](https://support.rouvy.com/hc/en-us/articles/37560539321489)
- Physics inputs: rider weight and height are simulated (heavier riders need more power on flats and climbs); drafting reduces effort except in time-trial mode — [BikeRadar, Oct 2025](https://www.bikeradar.com/advice/buyers-guides/rouvy-everything-you-need-to-know)
- Bike weight is a user parameter that affects resistance/speed; Rouvy support told a user to check it (forum, search extract, older thread) — [Bike Forums](https://www.bikeforums.net/training-nutrition/1161087-problems-resistance-using-rouvy-2.html)
- Gradient smoothing: Rouvy staff stated the software holds one gradient value through a whole segment and that AR routes were updated with "much better gradient smoothing"; users reported resistance changes arriving early or late relative to the video (forum, search extract, undated/older) — [Bike Forums](https://m.bikeforums.net/showthread.php?t=1161087)
- Virtual shifting: 24 virtual gears evenly spaced over an adjustable range; trainer response "felt identical to Zwift" (Feb 2025) — [DC Rainmaker](https://dcrainmaker.com/2025/02/rouvy-adds-zwift-cog-click-ride-virtual-shifting-battle-royale-begins.html)
- Steering and braking inputs are not supported because Rouvy has no concept of them (April 2026) — [DC Rainmaker](https://www.dcrainmaker.com/2026/04/zwift-acquires-rouvy-including-fulgaz.html)

### Inferences
- The two user descriptions of reality level (gradient scaling vs watt scaling) conflict. Rouvy's own wording ("resistance matches the actual gradients") and the leaderboard exclusion below 100% fit either reading; which is implemented is unresolved.
- Leaderboard exclusion below 100% suggests virtual speed may change with reality level in Rouvy (unlike Zwift, where trainer difficulty does not change virtual speed). This is inference only.
- Per-segment constant gradient (staff statement) implies route elevation is pre-processed into segments rather than sampled continuously; segment length is unknown.

### Gaps
- No official or measured values for CdA, Crr, drivetrain loss, air density, or the speed equation. Not published as far as found.
- Downhill handling (whether negative gradients are sent to the trainer, any clamp or scaling of descents, coasting speed model) not documented in any source found.
- Reality level range and step size not confirmed; a forum claim of up to 150% is unverified.
- Whether Rouvy uses FTMS "Set Indoor Bike Simulation Parameters" (grade, Crr, Cw, wind) vs plain target resistance is not documented.
- Which trainers the Wi-Fi connection covers (Wahoo Direct Connect etc.) not confirmed.

## 4. Importing own routes (GPX import, Route Creator, FulGaz)

### Takeaway
Since Rouvy 4.4 (Dec 2025) subscribers can upload a GPX or FIT file with no video and ride it with gradient simulation, but what they see is only an auto-generated 2D map view with stats, not video and not a 3D world. Turning own footage into a video/AR route needs the separate Route Creator (GoPro GPS video required), whose current availability is disputed.

### Cited Findings
- GPX/FIT import launched with Rouvy 4.4 (Dec 2025); upload is done in the Riders Portal Routes page (riders.rouvy.com/routes), then ridden in the app — [Rouvy What's New Dec 2025](https://rouvy.com/whats-new/december-25)
- Limits: .gpx and .fit accepted; max 10 MB or 200 km per route; route name and country required; routes go to a private "Imported routes" collection; subscribers only; not supported on tvOS (search extract) — [Rouvy support: GPX route import](https://support.rouvy.com/hc/en-us/articles/41824516431377-GPX-route-import-Train-on-your-exact-course)
- In-app view: an auto-generated map view; if a map cannot be generated a fallback riding screen with key stats is shown; leaderboards and route passes are included, Rouvy Segments are not (search extract) — [Rouvy support: GPX route import](https://support.rouvy.com/hc/en-us/articles/41824516431377-GPX-route-import-Train-on-your-exact-course)
- Competitor description: Rouvy subscribers "can import a GPX and ride it on a map rather than on video" — [grimpa.cc (competitor marketing)](https://www.grimpa.cc/vs/rouvy)
- Third-party blog describes imported routes as no video, with the rider's icon moving on the map view (search extract) — [bycycling blog](https://bycycling.vercel.app/blog/ride-a-strava-route-in-rouvy)
- User on trial: it "seems to move a marker around a 2D map", had hoped for a 3D world (search extract, date unknown) — [TriTalk forum](https://forum.tritalk.co.uk/t/rouvy/1892)
- Route Creator: desktop tool (Windows/Mac, launched 2024) that builds a rideable route from own footage; needs a GPS-enabled GoPro mounted on bike, e-bike, scooter, motorcycle or car; projects are tens of GB — [rouvy.com/route-creator](https://rouvy.com/route-creator); [Wikipedia: Rouvy](https://en.wikipedia.org/wiki/Rouvy)
- Route Creator needs "a suitable point-of-view recording and a GPX trace" to build an AR version of local roads — [BikeRadar, Oct 2025](https://www.bikeradar.com/advice/buyers-guides/rouvy-everything-you-need-to-know)
- Status conflict: the same BikeRadar article later says Rouvy "has closed the option for users to upload their own ride videos and create custom routes" — [BikeRadar, Oct 2025](https://www.bikeradar.com/advice/buyers-guides/rouvy-everything-you-need-to-know); contradicted by Rouvy's page describing Route Creator as in private beta — [rouvy.com/route-creator](https://rouvy.com/route-creator) and by live support articles on the Route Creator submit screen — [Rouvy support](https://support.rouvy.com/hc/en-us/articles/45997028089873-Submit-screen-in-ROUVY-Route-Creator)
- FulGaz: users cannot upload their own videos or create rides from FIT/GPX; rides can only be submitted to the FulGaz team (article dated March 2025, search extract) — [FulGaz support](https://support.fulgaz.com/hc/en-us/articles/360004669952-Can-I-upload-my-own-video-or-create-rides-from-a-FIT-or-GPX-file)
- BKOOL, which generated a 3D world from a GPX, was shut down by Rouvy on 30 Nov 2025 — [Rouvy press release](https://rouvy.com/press/ROUVY-announces-merging-of-BKOOL-into-ROUVY-platform); BKOOL GPX-to-world behaviour per forum user (search extract) — [TriTalk forum](https://forum.tritalk.co.uk/t/rouvy/1892)

### Inferences
- Rouvy's own GPX-only experience is a low bar: any open-source app showing a map (or better, a 3D/street-level view) with FTMS gradient control already matches or exceeds it. Rouvy's real differentiator is the curated video library, not GPX import.
- The BKOOL shutdown removed the one mainstream commercial app that auto-built a 3D world from GPX under Rouvy's ownership; that capability was not carried into Rouvy as far as sources show.

### Gaps
- Whether elevation from an imported GPX is smoothed or re-sampled against a DEM is not documented.
- Current (late 2026) public availability of Route Creator is unresolved; sources conflict and none is dated after Oct 2025.
- Whether imported routes can be shared with other users is unknown ("private by default" implies an option but not confirmed).

## 5. Trainer support: Zwift Hub / Cog / Ride + Kickr Core, Wahoo Kickr Core, Elite Suito / Suito-T

### Takeaway
All of these trainers are standard Bluetooth FTMS / ANT+ FE-C devices that Rouvy can control for gradient simulation; the Zwift-specific part is virtual shifting, which uses the proprietary Zwift Protocol over Bluetooth LE only. Rouvy first reverse-engineered that protocol (Feb 2025) and, since the April 2026 acquisition, supports Zwift Click/Cog and Zwift Ride officially. Zwift Play remains unsupported.

### Cited Findings
- Feb 2025: Rouvy added virtual shifting with Zwift Click or Zwift Ride by "reverse engineering the communications of the Zwift Protocol"; works only over Bluetooth LE, not ANT+; Zwift Cog is not required (a normal cassette works) — [DC Rainmaker, Feb 2025](https://dcrainmaker.com/2025/02/rouvy-adds-zwift-cog-click-ride-virtual-shifting-battle-royale-begins.html)
- Supported trainers follow Zwift's virtual-shifting compatibility list; Rouvy said all Wahoo trainers on it were tested and work; Rouvy support lists Kickr Core and Kickr v6/Move; Elite Direto XR with Cog did not work in DCR's test; Decathlon D100 did; Saris H3 and all Tacx trainers cannot do Zwift virtual shifting — [DC Rainmaker, Feb 2025](https://dcrainmaker.com/2025/02/rouvy-adds-zwift-cog-click-ride-virtual-shifting-battle-royale-begins.html)
- Reader reports of Zwift Hub One problems with Rouvy virtual shifting; one said Rouvy 3.10.3 broke it and 3.10.2 worked (comments, early 2025) — [DC Rainmaker, Feb 2025](https://dcrainmaker.com/2025/02/rouvy-adds-zwift-cog-click-ride-virtual-shifting-battle-royale-begins.html)
- April 2026: Rouvy officially supports Zwift Click/Cog and Zwift Ride including virtual shifting and in-game navigation; Zwift Play excluded because it does not use the Zwift Protocol; steering/braking unsupported — [DC Rainmaker, Apr 2026](https://www.dcrainmaker.com/2026/04/zwift-acquires-rouvy-including-fulgaz.html)
- Rouvy sells a "Zwift Ride with KICKR CORE 2: ROUVY Edition" bundle (resistance, power, virtual shifting) and the Zwift Cog & Click Upgrade Kit at USD 49.99; Zwift Ride gives virtual shifting only if the trainer is Zwift Cog-compatible — [rouvy.com Zwift compatibility](https://rouvy.com/en/zwift-rouvy-compatibility)
- Setup: Cycling Devices, select trainer under Controllable, toggle Virtual shifting; Wahoo requires Rouvy v4.3.5 or later (search extract) — [Wahoo support](https://support.wahoofitness.com/hc/en-us/articles/16865097915666); [Rouvy support: Virtual Shifting](https://support.rouvy.com/hc/en-us/articles/32452137189393)
- Zwift Hub: reported to be a rebadged JetBlack unit implementing standard FTMS, so ERG, resistance, power and cadence work in non-Zwift apps; the Zwift Ride buttons and virtual shifting are Zwift-specific (third-party app blog, search extract) — [moveee.app blog](https://moveee.app/blog/zwift-hub-ride-without-zwift)
- Zwift Hub One (firmware 5.2.2) reportedly accepts only one BLE connection at a time, so a second FTMS controller cannot connect; the Hub auto-detects real gear from cadence and flywheel speed (unverified GitHub issue, search extract) — [GitHub issue](https://github.com/Alexey-Stp/my_ride_control/issues/7)
- Elite Suito: Bluetooth FTMS and ANT+ FE-C; Elite claims +/-2.5% accuracy; simulates up to 15% incline; only one concurrent Bluetooth connection; a 2019 test saw no resistance over BLE FTMS on iPad with Zwift (dated, firmware-era issue) — [triathlonloop 2026 review](https://triathlonloop.com/blogs/product-reviews/elite-suito-smart-trainer-review); [DC Rainmaker, Dec 2019](https://www.dcrainmaker.com/2019/12/elite-suito-trainer-review.html)
- Elite Suito-T: on current firmware it shifts in Zwift with a Zwift Cog and Click without a bridge app (vendor claim, unverified, search extract) — [bikecontrol.app](https://bikecontrol.app/trainer-elite-suito-t-with-zwift/)
- Open-source projects targeting this hardware exist, e.g. Freehub ("a free alternative to Zwift") and Flux — [GitHub: Freehub](https://github.com/graemedoherty/Freehub); [GitHub: Flux](https://github.com/dvmarinoff/Flux)

### Inferences
- For an open-source Linux app, plain gradient simulation on Zwift Hub, Kickr Core and Suito needs only FTMS over BLE (BlueZ) or FE-C over an ANT+ stick. Virtual shifting with a Zwift Cog (single sprocket) is the hard part: without the Zwift Protocol, a Cog-equipped bike has one fixed physical gear, so the app must either implement the Zwift Protocol or emulate gears by scaling the simulated grade/resistance itself.
- Single-BLE-connection limits on Zwift Hub and Suito mean the app must be the only Bluetooth client; ANT+ can be used in parallel for other consumers.
- "Zwift Ride with Kickr Core" is effectively a Kickr Core (or Core 2) plus a controller frame; the frame's shifters only work through the Zwift Protocol.

### Gaps
- No primary Wahoo/Zwift/Elite documentation was retrieved confirming FTMS behaviour on Kickr Core (original), Zwift Hub or Suito-T; Kickr Core FTMS support is widely assumed but unsourced here.
- No specific report found of Elite Suito problems with Rouvy.
- Whether the original Kickr Core (pre "Zwift One"/Core 2) and Suito-T are on Rouvy's current virtual-shifting list could not be confirmed (support pages blocked).
- Public documentation of the Zwift Protocol itself (licence, spec) not found; Zwift said FulGaz "can use the Zwift hardware API", which suggests it is not open.

## 6. Comparable commercial apps with GPX import + gradient simulation; which are free

### Takeaway
No mainstream commercial app found offers unlimited GPX import with a 3D view completely free and none lists Linux, except browser-based ones (Grimpa, Biketerra) that run in Chrome/Edge. MyWhoosh is free but GPX-to-route was limited to event organisers as of 2025; TrainingPeaks Virtual's GPXplore is the closest paid GPX-to-3D feature.

### Cited Findings
Prices from the5krunner are stated as checked 9 Nov 2026 unless noted — [the5krunner](https://the5krunner.com/2026/11/09/indoor-cycling-apps-compared/)

- Rouvy: USD 19.99/month, 179.99/year; GPX/FIT import for subscribers; map view only, no 3D — [rouvy.com/en/pricing](https://rouvy.com/en/pricing); [Rouvy support](https://support.rouvy.com/hc/en-us/articles/41824516431377-GPX-route-import-Train-on-your-exact-course)
- BKOOL: discontinued 30 Nov 2025 (was GPX to 3D world) — [Rouvy press release](https://rouvy.com/press/ROUVY-announces-merging-of-BKOOL-into-ROUVY-platform)
- Zwift: USD 19.99/month, 199.99/year, 14-day trial; 3D worlds; no GPX import found in any source — [the5krunner](https://the5krunner.com/2026/11/09/indoor-cycling-apps-compared/)
- MyWhoosh: free; 3D (Unreal Engine 5) — [the5krunner](https://the5krunner.com/2026/11/09/indoor-cycling-apps-compared/). MyWhoosh 4.0 "Dynamic Road Creation" builds routes from GPX but was initially limited to event creation for race replicas (2025 articles) — [cyclistshub](https://www.cyclistshub.com/mywhoosh-now-supports-virtual-shifting/); [endurance.biz](https://endurance.biz/2025/new-product-development/range-of-new-features-in-mywhoosh-4-0-including-myshift-virtual-gear-shifting/)
- TrainingPeaks Virtual (ex indieVelo): USD 19.95/month, 134.99/year, 14-day trial then one free day a month — [the5krunner](https://the5krunner.com/2026/11/09/indoor-cycling-apps-compared/). GPXplore (Feb 2026): upload GPX on the TrainingPeaks website, pick a "biome", create a scheduled event (minimum 5 minutes ahead, 29 bots by default); 3D world blending satellite imagery with generic terrain; gradient and turns track the file closely; surrounding terrain "mostly incorrect"; likened to RGT Magic Roads — [DC Rainmaker, Feb 2026](https://www.dcrainmaker.com/2026/02/trainingpeaks-virtual-massively-gpxplore.html)
- Kinomap: USD 11.99/month, 89.99/year, 14-day trial then free map mode; over 70,000 user videos, no avatars — [the5krunner](https://the5krunner.com/2026/11/09/indoor-cycling-apps-compared/). Subscribers can upload own GPX via the website (GPX only, no FIT/TCX) and ride it in Map mode (search extract) — [Kinomap support](https://support.kinomap.com/hc/en-us/articles/36744104367636-How-do-I-upload-my-own-GPX-track-to-Kinomap)
- FulGaz: USD 14.99/month, 125.99/year, 14-day trial; video up to 4K — [the5krunner](https://the5krunner.com/2026/11/09/indoor-cycling-apps-compared/). No user video or GPX upload (March 2025) — [FulGaz support](https://support.fulgaz.com/hc/en-us/articles/360004669952-Can-I-upload-my-own-video-or-create-rides-from-a-FIT-or-GPX-file)
- BigRingVR: USD 10/month, 100/year; 4K filmed climbs — [the5krunner](https://the5krunner.com/2026/11/09/indoor-cycling-apps-compared/)
- icTrainer (iOS): USD 29.99/year; GPX rides and route video — [the5krunner](https://the5krunner.com/2026/11/09/indoor-cycling-apps-compared/)
- Biketerra: USD 7.99/month, 79.99/year, free account with six featured routes; runs in Chrome or Edge or as a native app — [the5krunner](https://the5krunner.com/2026/11/09/indoor-cycling-apps-compared/). DCR commenters say it handles GPX routes with more realistic terrain than TPV — [DC Rainmaker, Feb 2026](https://www.dcrainmaker.com/2026/02/trainingpeaks-virtual-massively-gpxplore.html)
- Grimpa: riding free; first GPX-built route free, unlimited with Plus at EUR 5.99/month or 49.99/year; map packs EUR 4.99; builds a pixel-art world from a GPX (up to 150 km) using elevation data, aerial photos and open map data; runs in Chrome/Edge on Windows, Mac, Linux, Chromebook, Android; Bluetooth FTMS only, no ANT+ (vendor's own page) — [grimpa.cc](https://www.grimpa.cc/vs/rouvy)
- Incyclist mentioned by a DCR commenter as offering GPX riding with Google imagery; RealVelo mentioned for map integration — [DC Rainmaker, Feb 2026](https://www.dcrainmaker.com/2026/02/trainingpeaks-virtual-massively-gpxplore.html)
- Tacx has offered route-from-GPX for about 15 years; Wahoo RGT Magic Roads (defunct) was the reference GPX-to-3D feature — [DC Rainmaker, Feb 2026](https://www.dcrainmaker.com/2026/02/trainingpeaks-virtual-massively-gpxplore.html)

### Inferences
- Among paid apps, GPX import splits into three presentation tiers: map only (Rouvy, Kinomap), generated 3D (TPV GPXplore, Biketerra, Grimpa, formerly BKOOL/RGT), and video which always requires footage (Rouvy Route Creator, Kinomap user video).
- For a free Linux user, browser-based apps using Web Bluetooth (Grimpa, Biketerra free tier) are the only commercial options that plausibly run without Wine; both gate unlimited custom routes behind payment.
- Web Bluetooth on Linux Chrome may need a flag enabled; this is general knowledge, not from a fetched source.

### Gaps
- Zwift GPX import: no source found confirming or denying; believed unsupported, unverified here.
- MyWhoosh: whether GPX route creation has opened to ordinary users by late 2026 not confirmed; sources are from 2025.
- BigRingVR GPX/own-video support not found.
- TPV's free-tier claim ("one free day a month") rests on one secondary source; whether GPXplore works on the free day is unknown.
- Linux support was not stated for any native commercial app in the sources read.
- Incyclist (free, reportedly open-source and Linux-capable) appeared only in a reader comment; not researched here as it falls under the open-source scope of other researchers.
