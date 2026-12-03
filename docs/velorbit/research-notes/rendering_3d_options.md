# Free / open-source options for rendering a 3D ride along an arbitrary GPX route (state as of 2026-12-03)

Reading notes for the report writer:

- "Cited Findings" are things I read in a source during this session (30 tool calls: searches plus page fetches). Several come from search-result summaries rather than a full read of the page; those are marked "(search summary)".
- "Inferences" are my own reasoning from those findings.
- "Gaps" include two kinds of item: things I could not find, and things I believe from background knowledge (cutoff mid-2026) but did not verify in this session. The latter are labelled "UNVERIFIED BACKGROUND". Treat them as leads, not facts.
- I did not run or view any of the engines or demos. All statements about visual quality at street level are inference, not observation.

## Approach A: globe / terrain engines (CesiumJS, Google Photorealistic 3D Tiles, MapLibre, Mapbox, three.js 3D Tiles)

### Takeaway
CesiumJS plus a free Cesium ion Community account is the shortest path to a working "ride a GPX on real terrain with aerial imagery" app, and an MIT-licensed project (GlobeRide) already does exactly this with trainer control. It is a free tier of a commercial service, not open data: quotas are small for the photorealistic content (1,000 Google 3D Tiles root requests per month, 1,000 Bing/Google imagery sessions per month, 15 GB streaming) and Google's terms forbid caching or offline use. A fully open, self-hostable variant exists by swapping the data for MapLibre or three.js with open terrain tiles (Mapterhorn) and open imagery.

### Cited Findings

Cesium ion free tier
- The Community (free) plan lists: 10 GB storage, 15 GB streaming per month, 1,000 Global Imagery sessions per month (Bing Maps and Google Maps usage combined into one count), Google Photorealistic 3D Tiles limited to 1,000 root tiles per month, 50,000 geocodes per month, individual account only — [Cesium ion pricing](https://cesium.com/platform/cesium-ion/pricing/)
- Permitted use of the free plan: personal non-commercial projects, exploratory commercial or government evaluation, unfunded educational activity. A paid plan is required above USD 50K annual revenue or funding, for government or funded research work, or if the free usage limits are exceeded — [Cesium ion pricing](https://cesium.com/platform/cesium-ion/pricing/)
- Conflict: a search summary of Cesium's pricing pages gave Community storage as 5 GB, whereas the page fetched directly showed 10 GB. I trust the direct fetch, but the figure should be rechecked — [Cesium pricing](https://cesium.com/pricing/); contradicted by [Cesium ion pricing](https://cesium.com/platform/cesium-ion/pricing/)
- The first paid tier is listed at USD 149/month for an individual, with 250 GB storage and 500 GB/month streaming (search summary) — [Cesium pricing](https://cesium.com/pricing/)
- The pricing page does not say what happens technically when a quota is exceeded, and does not address caching or offline use of ion assets — [Cesium ion pricing](https://cesium.com/platform/cesium-ion/pricing/)

Google Photorealistic 3D Tiles (Map Tiles API), direct from Google
- Pricing table: Photorealistic 3D Tiles is an Enterprise SKU with a free cap of 1,000 billable events per month, then USD 6.00 per 1,000 up to 100K, 5.10 to 500K, 4.20 to 1M, 3.30 to 5M, 2.40 above — [Google Maps Platform pricing](https://developers.google.com/maps/billing-and-pricing/pricing)
- Same table: 2D Map Tiles free cap 100,000/month then USD 0.60 per 1,000; Street View Tiles free cap 100,000/month then USD 2.00 per 1,000 — [Google Maps Platform pricing](https://developers.google.com/maps/billing-and-pricing/pricing)
- The pricing page does not define the billable event for 3D Tiles. The billing documentation caps root tileset queries at 10,000 per day and says renderer-originated tile requests are unlimited per day (search summary), which implies the root tileset request is the counted unit — [Map Tiles API usage and billing](https://developers.google.com/maps/documentation/tile/usage_limits?hl=en)
- The Map Tiles API requires billing to be enabled on the Google Cloud project. The older USD 200 monthly credit was listed as available only until 28 February 2025 (search summary) — [Map Tiles API usage and billing](https://developers.google.com/maps/documentation/tile/usage_limits?hl=en)
- A 2023 Google blog post advertised a different, older free allowance for the preview period; it is superseded by the current table — [Google blog, 2023](https://mapsplatform.google.com/resources/blog/photorealistic-3d-tiles-now-preview-updated-daily-quotas)
- Policy: "you must not pre-fetch, index, store, or cache any Content except under the limited conditions stated in the terms"; clients must respect the `max-age` header — [Map Tiles API policies](https://developers.google.com/maps/documentation/tile/policies)
- Policy: offline use is listed among prohibited non-visualisation uses, alongside object detection and geodata extraction; users must not "trace or digitize features from satellite imagery, build 3D or terrain models" — [Map Tiles API policies](https://developers.google.com/maps/documentation/tile/policies)
- Policy: third-party 3D objects may be shown with the tiles as long as they "aren't extracted, traced, or otherwise derived by hand or machine from Photorealistic 3D Tiles"; attributions for displayed tiles must be aggregated and shown in a line and must not be obscured by third-party attribution — [Map Tiles API policies](https://developers.google.com/maps/documentation/tile/policies)

MapLibre GL JS (open source) with open terrain
- MapLibre GL JS drapes the map over a `raster-dem` source via the style's terrain setting; the official docs include examples for 3D terrain, hybrid satellite with terrain, and terrain from quantized-mesh tiles — [MapLibre 3D terrain example](https://maplibre.org/maplibre-gl-js/docs/examples/3d-terrain/); [quantized mesh example](https://maplibre.org/maplibre-gl-js/docs/examples/add-3d-terrain-from-quantized-mesh-tiles/)
- An official MapLibre example points a raster-dem source at Mapterhorn's public tilejson endpoint `https://tiles.mapterhorn.com/tilejson.json` (search summary) — [MapLibre hybrid satellite + terrain example](https://maplibre.org/maplibre-gl-js/docs/examples/display-a-hybrid-satellite-map-with-terrain-elevation/)
- Mapterhorn (announced 2 September 2025) is an open terrain tileset from the Protomaps project: static PMTiles archives, 512x512 tiles in terrarium encoding, open-source pipeline, initial focus on European DEMs. A region can be cut from the planet archive with `pmtiles extract` and a bounding box, which gives a clean offline path — [Protomaps blog](https://protomaps.com/blog/mapterhorn-terrain/)
- A published sample combines MapLibre GL JS 5.21.1, OpenFreeMap vector tiles and Mapterhorn terrain with 3D buildings (search summary) — [bertt MapLibre 3D Tiles sample](https://bertt.github.io/maplibre_3dtiles_samples/sibbe/report.html)

Mapbox GL JS (proprietary licence, commercial API)
- Free tier for web: up to 50,000 map loads per month. A map load is counted each time Mapbox GL JS initialises and includes unlimited vector and raster tile requests for that session (search summary) — [Mapbox pricing](https://www.mapbox.com/pricing/); [Mapbox pricing guide](https://docs.mapbox.com/accounts/guides/pricing/)
- Offline tile requests are billed separately from map loads (search summary) — [Mapbox pricing guide](https://docs.mapbox.com/accounts/guides/pricing/)

three.js / Babylon.js with 3D Tiles
- NASA-AMMOS 3DTilesRendererJS is Apache-2.0, about 2.6k stars and 3,060 commits, with a three.js implementation plus `3d-tiles-renderer/r3f` (React Three Fiber) and `3d-tiles-renderer/babylonjs` packages. Listed plugins and examples include fade transitions, TMS/XYZ, WMTS, WMS, quantized-mesh terrain with image overlays, GeoJSON and vector tiles; Cesium ion and Google Photorealistic Tiles are supported as external providers needing the user's own key — [3DTilesRendererJS](https://github.com/NASA-AMMOS/3DTilesRendererJS)
- The repo page did not show a last-commit date or a release; one index snapshot dated its last push to May 2024, which is probably stale given the Babylon.js package — [3DTilesRendererJS](https://github.com/NASA-AMMOS/3DTilesRendererJS)

Existing apps on this approach
- GlobeRide: MIT, browser-based, React 19 + TypeScript + Vite 6 + CesiumJS 1.131. Renders GPX routes on a Cesium globe using a Cesium ion token (Bing aerial imagery, Cesium World Terrain, Google 3D Tiles, OSM buildings), with a procedurally animated cyclist and glTF bike models, FTMS trainer control over Web Bluetooth (SIM and ERG modes), GPX upload, and 4-peer multiplayer. 254 commits, 4 stars. Trainer pairing is Chromium-only. No performance figures are published — [GlobeRide](https://github.com/masonwyatt23/globeride)
- trainerjs: MIT, TypeScript, rides GPX tracks on a trainer over WebUSB and shows the rider position in a CesiumJS 3D environment; about 6 stars (search summary) — [trainerjs](https://www.github.com/floschnell/trainerjs)
- RikiTraki: open-source CesiumJS app for uploading and animating GPX tracks over 3D terrain, featured by Cesium in July 2026 (search summary; first-person mode not confirmed) — [Cesium blog](https://cesium.com/blog/2026/07/22/rikitrakis-hiking-tracks-on-the-web-with-cesiumjs/)
- CesiumJS has built-in GPX data-source support with terrain clamping (search summary) — [Cesium forum](https://community.cesium.com/t/gpx-support-in-cesiumjs/17217)

### Inferences
- Quota arithmetic for a hobby rider on the ion free tier: 1,000 root requests or imagery sessions per month is ample if one ride equals one or a few sessions. The binding limit is more likely the 15 GB/month streaming cap, since a long ride through photogrammetry at ground level pulls many high-detail tiles. I found no measurement of GB per ride-hour.
- Two separate routes to Google's 3D tiles exist with the same headline number (1,000/month): via Cesium ion (no Google billing account needed) or directly from Google (billing account required, overage is charged at USD 6 per 1,000). For a no-subscription hobby user the ion route carries less financial risk.
- Google's no-cache, no-offline and no-derivation rules mean an app cannot pre-download a route, cannot extract road geometry from the tiles, and must stay online for the whole ride. Any rider avatar and road overlay must come from the app's own data (the GPX), which is allowed.
- Street-level appearance (inference, not observed): aerial-photogrammetry meshes and draped orthophotos are captured from above, so from a 1.5 m eye height they tend to look smeared and "melted", with flattened trees and cars baked into the road. Terrain engines without photogrammetry (MapLibre, plain Cesium World Terrain) show a textured hillside with no vertical objects unless buildings and trees are added. This is the main quality weakness of approach A for a cyclist's viewpoint, and it favours a chase camera a few metres up and back rather than a true first-person view.
- MapLibre's terrain is a draped 2.5D surface designed for map viewing; it is the cheapest fully open option but the least game-like. three.js with 3DTilesRendererJS gives the same data access as Cesium with full control of the scene graph, lighting and avatar, at the cost of more code.

### Gaps
- deck.gl, iTowns, three-geo, geo-three and Threebox were named in the brief but I found no usable sources in this session; a search for three-geo/geo-three returned nothing. Their maintenance status in 2026 is unknown to me.
- Whether Cesium World Terrain, Cesium OSM Buildings and Sentinel-2 imagery are included in the free plan is not stated on the pricing page. UNVERIFIED BACKGROUND: these have long been default ion assets available to Community accounts.
- UNVERIFIED BACKGROUND: CesiumJS is Apache-2.0; MapLibre GL JS is BSD-3-Clause; Mapbox GL JS v2 and later is under a proprietary licence requiring a Mapbox token. Not checked this session.
- UNVERIFIED BACKGROUND: one Google root tileset request opens a session lasting roughly three hours, so a ride normally costs one billable event. The session length was not confirmed.
- Mapterhorn's data licence, resolution, source list and hosted-endpoint usage terms are not stated in the announcement post.
- Mapbox's first paid rate and its terms on caching were not confirmed from a primary page.
- Geographic coverage of Google Photorealistic 3D Tiles (largely cities; rural cycling roads often have only coarse terrain) was not checked.

## Approach B: procedural 3D world from open data (DEM + OpenStreetMap + free imagery)

### Takeaway
This is the only approach that is fully open-data, self-hostable and usable offline, and the raw ingredients are all available free; the gap is that no off-the-shelf tool turns "GPX in" into "rideable 3D world out", so the road mesh, terrain conforming and scenery placement must be built. Existing OSM-to-3D renderers (Streets GL, OSM2World) prove the look is achievable but are respectively unmaintained and a batch converter.

### Cited Findings

Elevation data
- Copernicus DEM GLO-30 Public and GLO-90 are available free to the general public under the Copernicus licence, hosted on the AWS Open Data Registry in an S3 bucket (`copernicus-dem-30m`, eu-central-1) that can be listed without an AWS account. Tiles for some countries are not publicly released (search summary) — [AWS Open Data Registry](https://registry.opendata.aws/copernicus-dem/)
- The Copernicus DEM licence is a specific ESA licence document, not a standard CC licence — [COP-DEM 30 licence](https://documentation.dataspace.copernicus.eu/APIs/SentinelHub/Data/DEM/resources/license/License-COPDEM-30.pdf)
- OpenTopography's free API key is limited to 50 calls per 24 hours for non-academic users; the page gives both 200 and 250 per 24 hours for academics in different entries. Higher limits need a paid Plus subscription, and integration into commercial software needs an Enterprise key (search summary) — [OpenTopography for Developers](https://opentopography.org/node/3158); [OpenTopography terms](https://opentopography.org/usageterms)
- Mapterhorn publishes open terrain as terrarium-encoded PMTiles with per-region extraction (see approach A) — [Protomaps blog](https://protomaps.com/blog/mapterhorn-terrain/)
- vcyclist is an open-source tool that converts GPX traces into virtual rides and uses a Terrarium DEM to correct GPX elevation (search summary) — [vcyclist](https://klibs.io/project/glandais/vcyclist)

OSM-based 3D renderers
- Streets GL: MIT, a WebGL2 renderer written from scratch that draws OSM buildings with complex shapes, roads, paths and trees, and uses Esri's Terrain 3D tileset for elevation. The OSM wiki lists it as unmaintained: code last updated September 2024, and its vector tiles used OSM data from 24 September 2023 as of April 2025. The README warns of early-stage bugs — [OSM wiki: Streets GL](https://wiki.openstreetmap.org/wiki/Streets_GL); [streets-gl repo](https://github.com/strandedkitty/streets-gl)
- OSM2World: LGPL-3.0, converts OSM data to 3D models of buildings, roads, railways and many other features, and exports glTF, OBJ and 3D Tiles — [OSM wiki: OSM2World](https://wiki.openstreetmap.org/wiki/OSM2World); [OSM wiki: 3D](https://wiki.openstreetmap.org/wiki/3D)

Imagery
- Esri World Imagery is licensed under the Esri Master License Agreement; the standard layer is not intended for exporting tiles for offline use, and Esri reserves the right to decide whether a given use counts as no-charge non-commercial use. The OSM-specific grant covers tracing and validation only (search summary) — [Esri World Imagery](https://goto.arcgis.com/maps/World_Imagery); [OSM wiki: Esri](https://wiki.openstreetmap.org/wiki/Esri)

### Inferences
- How a rideable road is normally built (my reasoning; I found no project write-up to cite): (1) resample and smooth the GPX into a spline, optionally map-matching it to the OSM way to get road width, surface and lane tags; (2) take elevation from a smoothed blend of GPX and DEM rather than the raw DEM, because a 30 m DEM cannot resolve a road cut into a hillside, and bridges and tunnels need OSM tags to override the terrain; (3) extrude a ribbon mesh along the spline with a banked cross-section; (4) flatten or "carve" the terrain heightmap within a corridor around the road and blend outwards so the road neither floats nor is buried; (5) scatter buildings from OSM footprints and trees from OSM landuse/natural polygons and tree nodes. Step 4 is the part that most determines whether the result looks right.
- Because the camera stays on one known line, only a corridor of a few kilometres either side of the track needs detail. That makes a one-off preprocessing job per route practical: fetch DEM tiles and an OSM extract for the corridor, bake to a local cache, then ride offline. This also keeps API usage tiny (one Overpass query and a handful of DEM tiles per route).
- OpenTopography's 50 calls/day is enough for per-route DEM fetches but pointless when Copernicus GLO-30 on AWS and Mapterhorn extracts have no such limit.
- Visual result: with draped imagery at 10 m (Sentinel-2) the ground is a blur at eye level; procedural ground textures chosen by OSM landuse plus instanced trees and extruded buildings will look more convincing from the saddle than low-resolution imagery, though less "real". Where a country publishes 20-50 cm orthophotos under an open licence, draping those is a large upgrade.
- OSM2World's 3D Tiles/glTF export means it could serve as the preprocessing stage, with a game engine or three.js as the viewer.

### Gaps
- No sources found this session for: SRTM, USGS 3DEP, national lidar programmes, AWS Terrain Tiles (Mapzen terrarium), Overpass API usage policy, OSMBuildings, Blosm for Blender, osm2city for FlightGear, Sentinel-2 cloudless (EOX) licence, NAIP, or national orthophoto licences. The Sentinel-2 cloudless search returned nothing.
- UNVERIFIED BACKGROUND: AWS Terrain Tiles are a free public terrarium tileset on S3; SRTM and NAIP are US-government public domain; USGS 3DEP offers 1 m lidar DEMs for much of the US; many European countries publish 0.5-1 m lidar DEMs and orthophotos under open licences; EOX Sentinel-2 cloudless is 10 m with older vintages under CC BY 4.0 and recent ones under a non-commercial licence; the public Overpass API asks for modest use (on the order of 10,000 queries per day); OSM data is ODbL, requiring attribution and share-alike for derived databases.
- I found no open-source project that documents the full GPX-to-carved-terrain road pipeline, and no confirmation of what data Rouvy or others use for it.
- Whether the Copernicus licence allows redistributing baked route packs was not read in full.

## Approach C: game engines (Godot, Bevy, Unreal, Unity, three.js / Babylon.js in a browser shell)

### Takeaway
A browser stack (three.js or Babylon.js, optionally in a Tauri/Electron shell) has the best geo ecosystem and a clear Linux story today; Godot 4 is the best fully open native engine but its geo plugins are young and the main 3D Tiles plugin documents Windows only. I found no existing open-source GPX-driven cycling simulator built on a native game engine; the open ones found are all CesiumJS web apps.

### Cited Findings
- "3D Tiles for Godot" is a community plugin by Battle Road Labs, funded by a Cesium Ecosystem Grant and announced 1 May 2025. It is Apache-2.0, provides a WGS84 globe, 3D Tiles streaming, Cesium ion integration, and Godot physics/collision support, and requires Godot 4.1 or newer. It is not an official "Cesium for Godot" product — [Cesium blog](https://cesium.com/blog/2025/05/01/introducing-3d-tiles-for-godot-by-battle-road/); [Godot Asset Library](https://godotengine.org/asset-library/asset/3976)
- Its install notes list Windows 10/11 64-bit as the prerequisite platform, and forum users report it working better on Godot 4.4.1 than 4.5, plus issues such as slanted terrain and missing textures (search summary) — [Cesium forum: 3D Tiles for Godot](https://community.cesium.com/c/3d-tiles-godot/51); [forum issue thread](https://community.cesium.com/t/issue-with-out-of-the-box-cesium-ion-assets-slanted-terrain-missing-textures-and-more/42234)
- Godotiles is a geospatial engine for Godot 4 that streams real-world imagery and terrain, works with Mapzen Terrarium elevation data and caches downloads on disk. Its listing does not mention OSM roads or GPX (search summary) — [Godot store: Godotiles](https://store.godotengine.org/asset/ziv/godotiles/)
- Terrain3D is a C++ GDExtension terrain system for Godot 4 that works with official engine builds. It is a sculpting and rendering system that imports heightmaps, not a geodata importer (search summary) — [Terrain3D](https://www.github.com/TokisanGames/Terrain3D)
- 3DTilesRendererJS provides three.js, React Three Fiber and Babylon.js integrations for 3D Tiles and quantized-mesh terrain — [3DTilesRendererJS](https://github.com/NASA-AMMOS/3DTilesRendererJS)
- Rouvy itself is built on Unity, shipping one codebase to five platforms — [Unity case study](https://unity.com/resources/rouvy-indoor-cycling-XR)
- Research-grade open cycling simulators exist on Unreal Engine with CARLA (CyCARLA/metacycle, OpenBikeSim at the University of Wuppertal), but they use authored CARLA maps rather than GPX or OSM import (search summary) — [OpenBikeSim](https://openbikesim.uni-wuppertal.de/tiptop-simulator/); [CyCARLA index entry](https://awesome.ecosyste.ms/projects/github.com%2Ftensorturtle%2Fcycarla)
- A search for a Godot plugin combining OSM roads, GPX import and real-world elevation found none (search summary; absence of evidence from one search) — [Godot Asset Library search result: Terrain3D](https://www.godotengine.org/asset-library/asset/3892)

### Inferences
- For Linux and a hobby developer, the practical ranking is: (1) three.js or Babylon.js in Chromium, because trainer connectivity (Web Bluetooth) and geo libraries are already there and GlobeRide demonstrates the whole chain; (2) Godot 4 with a custom importer feeding Terrain3D, for a native, offline, fully open build with better rendering control; (3) Unity/Unreal with Cesium plugins, which are technically strongest for streamed globes but are not open-source engines.
- In Godot the realistic plan is to bypass the 3D Tiles plugin and bake per-route heightmaps and meshes (approach B) into Terrain3D, since the plugin's Linux support is unconfirmed.
- The absence of any open native-engine GPX cycling simulator suggests the terrain-conforming road pipeline, not the engine, is the hard part.

### Gaps
- Bevy: no sources found on geo/terrain crates or 3D Tiles support in 2026.
- Unity and Unreal licence terms were not checked this session. UNVERIFIED BACKGROUND: Unity Personal is free below a revenue threshold (USD 200K as of 2024-2025); Unreal is free with a 5 percent royalty above USD 1M product revenue; Cesium for Unreal and Cesium for Unity are Apache-2.0 plugins; both editors run on Linux with varying polish; Godot is MIT.
- Whether "3D Tiles for Godot" has shipped Linux binaries since v1.0.1 was not checked on its GitHub releases page.
- Ayvri/Relive open-source clones and GPX Animator were named in the brief; I found no sources on them this session. UNVERIFIED BACKGROUND: GPX Animator is an open-source Java tool that renders 2D map videos, not 3D.
- Last-commit dates for GlobeRide, trainerjs and RikiTraki were not visible in the pages fetched.

## Approach D: street-level imagery or user video instead of 3D

### Takeaway
Street-level photos give the most realistic single frames but not smooth motion, and Google's version is neither free at ride scale nor cacheable; open imagery (Mapillary, Panoramax) is free but patchy and inconsistent. Geo-synced user video is what Rouvy actually uses and is already supported in open-source GoldenCheetah, but it only works for routes someone has filmed, so it does not solve "arbitrary GPX".

### Cited Findings
- Google pricing: Street View Tiles free cap 100,000/month then USD 2.00 per 1,000; Static Street View free cap 10,000/month then USD 7.00 per 1,000; Dynamic Street View free cap 5,000/month then USD 14.00 per 1,000 — [Google Maps Platform pricing](https://developers.google.com/maps/billing-and-pricing/pricing)
- Google policy for Street View: "don't pre-fetch, index, store, or redistribute Google Maps Content outside the Services"; panorama IDs may be stored indefinitely; a report-problem link must be shown on the image — [Map Tiles API policies](https://developers.google.com/maps/documentation/tile/policies)
- Mapillary's terms place user-contributed content under CC BY-SA by default, with some datasets under other terms such as CC BY-NC-SA. Its API offers vector tiles and entity endpoints and is rate-limited (search summary; specific limits not retrieved) — [Mapillary terms](https://mapillary.com/legal); [Mapillary API docs](https://www.mapillary.com/developer/api-documentation)
- Conflict on Mapillary cost: a Bellingcat toolkit page says API access and commercial rights require paid subscriptions, while Mapillary forum posts describe the data as free. Unresolved — [Bellingcat toolkit](https://bellingcat.gitbook.io/toolkit/more/all-tools/mapillary); contradicted by [Mapillary forum](https://forum.mapillary.com/t/map-data-license/6126)
- Panoramax is a fully open-source, federated street-level imagery platform originating in France; instances are discoverable through a federation API and STAC API. The OSM wiki lists its licences as CC-BY-SA-4.0 and etalab-2.0 — [OSM wiki: Panoramax](https://wiki.openstreetmap.org/wiki/Panoramax); [OSM wiki: street-level imagery services](https://wiki.openstreetmap.org/wiki/Street-level_imagery_services)
- Panoramax scale: 17.7 million photos from 284 contributors by April 2024; an undated EU case study gives more than 85 million photos covering over 494,000 miles from more than 1,800 contributors — [Wikipedia: Panoramax](https://en.wikipedia.org/wiki/Panoramax); [EU Interoperable Europe case study](https://interoperable-europe.ec.europa.eu/collection/open-source-observatory-osor/document/frances-open-source-lab-panoramax-utopia-public-infrastructure)
- GoldenCheetah (open source) supports simulated rides from GPX and JSON files with or without video sync as of version 3.6, plays RLV-format synced video in train mode, and moved to VLC 3 with video sync working on Windows and Linux. Users describe the setup as clunky (search summary of mailing-list threads) — [GoldenCheetah users: video sync json/gpx](https://groups.google.com/g/golden-cheetah-users/c/9brcQHYUzbc); [GoldenCheetah users: VLC 3](https://groups.google.com/g/golden-cheetah-users/c/OS961jkMO6Y)

### Inferences
- Cost arithmetic for Google Street View as a ride backdrop: one panorama every 10 m over a 40 km ride is 4,000 panoramas, and each panorama is many tiles at useful resolution, so a single ride could consume a large share of the 100,000 free tile requests, and nothing may be cached for a repeat ride. It is not viable as a free solution.
- Panorama spacing (typically several metres or more) means the view jumps or cross-fades rather than flows; at cycling speed this reads as a slideshow, unlike video. Mapillary and Panoramax add variable cameras, seasons, directions and gaps, and coverage of rural climbs is uncertain.
- A reasonable use of open street-level imagery is as an optional picture-in-picture "what it really looks like here" panel beside a 3D view, not as the primary renderer.
- Video sync is a good optional mode for routes the user has filmed (reusing the RLV/GPX-timestamp idea), and is cheap to implement: map distance along the GPX to video time and vary playback rate with rider speed.

### Gaps
- KartaView: no sources found this session.
- Mapillary's numeric rate limits, whether an API token is still free for individuals in 2026, and coverage statistics were not retrieved.
- Panoramax coverage outside France was not quantified, and the 85 million figure is undated.
- FulGaz's method was not researched. UNVERIFIED BACKGROUND: it uses filmed video with playback speed tied to rider speed, similar to Rouvy without the AR layer.

## How Rouvy builds its visuals, and the closest open-source equivalent for a GPX with no video

### Takeaway
Rouvy is filmed video with a hidden 3D model of the road used to anchor avatars and overlays; it is not a rendered 3D world, so it cannot show a route nobody has filmed. For arbitrary GPX, Rouvy itself falls back to a map mode, which means a 3D terrain or procedural render is already an equal or better answer than Rouvy's for unfilmed routes.

### Cited Findings
- Rouvy routes "combine real GoPro footage with hidden 3D 'digital twins' of each road" so that riders, bikes, UI and shadows sit correctly in the scene — [Unity case study](https://unity.com/resources/rouvy-indoor-cycling-XR)
- Rouvy built a custom video player with C# and native plugins to "tightly sync rider speed, trainer resistance, and video playback" at low frame rates and variable speeds — [Unity case study](https://unity.com/resources/rouvy-indoor-cycling-XR)
- Routes are captured with GoPro cameras while a GPS device logs the track; Rouvy's Route Creator lets any user upload action-camera footage plus GPS data, and its servers produce the 3D-overlaid video and gradient track. Rouvy's system reconstructs 3D spatial information from the 2D video (search summary) — [Cyclingnews](https://www.cyclingnews.com/features/riding-along-with-rouvys-route-creation-team-at-the-vuelta-a-espana); [BikeRadar](https://www.bikeradar.com/news/rouvy-route-creator); [Cycling Weekly](https://www.cyclingweekly.com/products/rouvys-augmented-reality-route-creator-platform-is-now-available-to-everyone)
- The Route Creator adds about 20 TB of rideable content per week — [Unity case study](https://unity.com/resources/rouvy-indoor-cycling-XR)
- Rouvy is "exploring Gaussian splatting and AI-driven 3D generation" to move from video-backed AR toward dynamic 3D worlds built from real-world data; this is exploratory, not shipped — [Unity case study](https://unity.com/resources/rouvy-indoor-cycling-XR)
- Rouvy offers GPX route import that is ridden in a map mode rather than with video (search summary) — [Rouvy support](https://support.rouvy.com/hc/en-us/articles/41824516431377-GPX-route-import-Train-on-your-exact-course)

### Inferences
- The closest open equivalent to the Rouvy experience on a filmed route is user video synced to GPX with a simple overlay (GoldenCheetah-style); matching Rouvy's AR avatars would require camera-pose reconstruction from video, which is a research-level task for a hobby project.
- For unfilmed routes the open-source options (A or B) deliver more than Rouvy's own map-mode fallback, so the bar for "good enough" is lower than the brief's "Rouvy-like" framing suggests.

### Gaps
- No primary Rouvy engineering source describes how the road digital twin is computed (structure-from-motion, GPS plus DEM, or manual). The "AI tools" description comes from press coverage.
- I did not confirm what Rouvy's GPX map mode looks like in late 2026.

## Performance for a smooth cyclist-level camera on Linux

### Takeaway
WebGL2 remains the safe target on Linux in late 2026. WebGPU in Chromium on Linux is on by default only for recent Intel GPUs and for NVIDIA on Wayland with a recent driver, and Firefox on Linux still has it in Nightly only. I found no published frame-rate figures for any of the candidate stacks.

### Cited Findings
- Chromium on Linux: WebGPU is enabled by default on Intel Gen12 and newer from Chrome 144, and on NVIDIA under Wayland from Chrome 147 with driver 535.183.01 or newer. Other Linux GPUs still require launching with `--enable-unsafe-webgpu --ozone-platform=x11 --use-angle=vulkan --enable-features=Vulkan,VulkanFromANGLE` (page last edited 2 October 2026) — [gpuweb implementation status](https://github.com/gpuweb/gpuweb/wiki/Implementation-Status)
- Firefox on Linux: WebGPU is enabled by default in Nightly only, not Stable or Beta; Mozilla "expects to ship on Linux in 2026" (same page, edited 2 October 2026) — [gpuweb implementation status](https://github.com/gpuweb/gpuweb/wiki/Implementation-Status)
- Web Bluetooth trainer pairing is Chromium-only; Firefox has no trainer support in GlobeRide — [GlobeRide](https://github.com/masonwyatt23/globeride)
- 3DTilesRendererJS exposes LRU cache limits (`maxSize`, `maxBytesSize`) to bound tile memory; its page does not mention WebGPU — [3DTilesRendererJS](https://github.com/NASA-AMMOS/3DTilesRendererJS)
- Google requires clients to respect tile `max-age` and prohibits pre-fetching, so persistent offline caches are not permitted for that source — [Map Tiles API policies](https://developers.google.com/maps/documentation/tile/policies)
- Mapterhorn PMTiles extracts and Godotiles' on-disk cache are examples of permitted local caching of open terrain — [Protomaps blog](https://protomaps.com/blog/mapterhorn-terrain/); [Godot store: Godotiles](https://store.godotengine.org/asset/ziv/godotiles/)

### Inferences
- AMD GPUs on Linux are not covered by the default-on list, so a web app must not depend on WebGPU; build on WebGL2 and treat WebGPU as optional.
- A ground-level, forward-looking camera is the worst case for streamed tile engines: the view reaches the horizon, so many levels of detail load at once, and moving forward continually invalidates them. Expect tile pop-in and network-bound stutter on streamed sources regardless of GPU. Mitigations: chase camera pitched slightly down, distance fog, a capped screen-space-error setting, and pre-warming tiles along the known route ahead of the rider (allowed in-session; not allowed as an offline store for Google).
- A pre-baked corridor (approach B) removes network dependence and has a fixed, small draw budget, so it is the most likely to hold 60 fps on integrated graphics. This is an expectation, not a measurement.

### Gaps
- No benchmarks found for CesiumJS, MapLibre terrain, three.js 3D Tiles or Godot at street level on Linux hardware. GPU requirements are therefore unquantified.
- Whether Firefox shipped WebGPU on Linux stable between October and December 2026 was not checked.
- Data volume per ride-hour for Google 3D Tiles or Bing imagery was not found.

## Rider avatar and bike models with permissive licences

### Takeaway
I did not find a ready CC0 rigged cyclist model; searches returned only commercial marketplace listings. The practical route is a separate permissively licensed bike mesh and humanoid, with pedalling driven procedurally from cadence, as GlobeRide does.

### Cited Findings
- GlobeRide ships a procedurally animated cyclist plus glTF road, gravel and TT bike models inside an MIT-licensed repository — [GlobeRide](https://github.com/masonwyatt23/globeride)
- Marketplace results were paid or "royalty free" rather than CC0: for example a rigged cyclist at USD 159 and an animated female cyclist at USD 3.50 on CGTrader, and a free low-poly bicycle under CGTrader's Royalty Free licence (search summary) — [CGTrader: Cyclist Rigged](https://www.cgtrader.com/3d-models/character/man/cyclist-rigged); [CGTrader: Female Cyclist Animated](https://www.cgtrader.com/3d-models/character/woman/female-cyclist-animated); [CGTrader: bicycle lowpoly free](https://www.cgtrader.com/3d-models/sports/equipment/bicycle-lowpoly-free)
- A rigged and animated "Jo on bike" model exists on Sketchfab; its licence was not checked — [Sketchfab](https://sketchfab.com/3d-models/jo-on-bike-rigged-animated-36ee5344e81149858a664cde9f98e835)

### Inferences
- Simple cadence-driven animation: rotate the crank node by `cadence_rpm / 60 * 2π * dt` each frame; position each pedal on the crank circle with its own counter-rotation so it stays level; solve each leg with two-bone inverse kinematics from hip to pedal (knee angle follows from fixed thigh and shin lengths); spin wheels by `speed / wheel_radius`; add a small upper-body sway proportional to power. This needs no authored animation clips and works with any rigged humanoid.
- Reusing GlobeRide's assets is possible under MIT if the models were authored by that project; third-party models inside the repo may carry their own licences and need checking individually.

### Gaps
- Searches for Quaternius, Kenney, Poly Haven and Mixamo returned nothing relevant. UNVERIFIED BACKGROUND: Quaternius and Kenney publish CC0 low-poly characters and vehicles; Sketchfab can be filtered by CC0 or CC BY; Mixamo characters and animations are free to use in projects with an Adobe account but cannot be redistributed as raw assets, which is awkward for an open-source repository; MakeHuman exports are CC0.
- No confirmed CC0 or CC BY cyclist-on-bike model was identified.

## Comparison and recommendation

### Takeaway
Start from a Chromium web app on WebGL2 using CesiumJS or three.js, with a data layer that can switch between a free commercial tier (Cesium ion, optionally Google 3D Tiles) for instant results and open self-hosted data (Mapterhorn or Copernicus terrain, OSM, open imagery) for offline and subscription-proof use; invest the custom effort in a per-route baked corridor with a proper road mesh, trees and buildings, because that is what fixes the street-level look.

### Cited Findings
- A complete MIT-licensed reference implementation of the web/Cesium path, including GPX upload, avatar and FTMS trainer control, already exists — [GlobeRide](https://github.com/masonwyatt23/globeride)
- Free-tier ceilings on the commercial path: 15 GB/month streaming, 1,000 imagery sessions, 1,000 Google 3D Tiles root requests, non-commercial personal use — [Cesium ion pricing](https://cesium.com/platform/cesium-ion/pricing/)
- Google content cannot be cached, used offline, or used to derive geometry — [Map Tiles API policies](https://developers.google.com/maps/documentation/tile/policies)
- Open terrain can be extracted per region for self-hosting — [Protomaps blog](https://protomaps.com/blog/mapterhorn-terrain/)
- Open OSM-to-3D tooling exists but is unmaintained (Streets GL) or batch-oriented (OSM2World, LGPL-3.0) — [OSM wiki: Streets GL](https://wiki.openstreetmap.org/wiki/Streets_GL); [OSM wiki: OSM2World](https://wiki.openstreetmap.org/wiki/OSM2World)
- WebGPU is not uniformly available on Linux — [gpuweb implementation status](https://github.com/gpuweb/gpuweb/wiki/Implementation-Status)

### Inferences

Comparison (visual quality, effort and performance columns are my judgement, not measurements):

| Approach | Money cost for a hobby user | Data status | Street-level look | Build effort | Offline | 60 fps risk |
|---|---|---|---|---|---|---|
| A1. CesiumJS + ion (terrain, Bing imagery, OSM buildings) | Free within ion quotas | Free tier of commercial API | Real colours, flat ground texture, box buildings, no trees | Low (GlobeRide exists) | No | Medium (streaming) |
| A2. Same plus Google Photorealistic 3D Tiles | Free to 1,000 root requests/month; overage billed if direct from Google | Free tier, strict ToS | Best in covered cities, melted close up; rural coverage uncertain | Low | Prohibited | Medium to high |
| A3. MapLibre or three.js + Mapterhorn + open imagery | Free | Open, self-hostable | Draped map or imagery, no vertical objects unless added | Low to medium | Yes | Low to medium |
| B. Baked corridor: DEM + OSM roads/buildings/trees + GPX road mesh | Free | Fully open | Game-like but coherent at eye level; quality scales with effort | High | Yes | Low |
| C. Native engine (Godot 4 + Terrain3D) rendering B's output | Free | Fully open | Best lighting and vegetation potential | High to very high | Yes | Low |
| D1. Google Street View | Not free at ride scale | Commercial, no caching | Photo-real stills, slideshow motion | Medium | Prohibited | n/a |
| D2. Mapillary / Panoramax | Free | Open licences (CC BY-SA and similar) | Real but patchy and inconsistent | Medium | Possibly | n/a |
| D3. User video synced to GPX | Free | User's own footage | Rouvy-grade, only for filmed routes | Low to medium | Yes | Low |

Recommended sequence:
1. Prototype on the web stack with WebGL2, reusing ideas or code from GlobeRide (MIT): GPX in, chase camera, procedural rider, trainer over Web Bluetooth. Use Cesium ion for the first version so there is something rideable quickly.
2. Put terrain and imagery behind a provider interface from the start, and add an open provider (Mapterhorn or Copernicus terrain, OSM vector data, open orthophotos where available) so the app does not depend on any account and can cache routes locally.
3. Add the corridor bake: GPX-conforming road ribbon, terrain flattening under the road, instanced trees from OSM landuse, extruded OSM buildings, fog and sky. This is the step that moves the result from "map flyover" to something that feels like riding.
4. Offer Google 3D Tiles only as an optional, user-keyed, online-only layer, and video sync as an optional mode for self-filmed routes.
5. Consider a Godot port only if the browser version hits a rendering ceiling; the baked route format from step 3 would carry over.

Why not start native: the open cycling apps that exist are all web/Cesium, Linux support for the Godot 3D Tiles plugin is unconfirmed, and Chromium already provides the Bluetooth path to trainers.

### Gaps
- The table's quality, effort and performance ratings are not backed by measurements or side-by-side screenshots; a short hands-on trial of GlobeRide and a MapLibre + Mapterhorn demo on the target Linux machine would validate them cheaply.
- Whether Cesium ion's terms treat an open-source app distributed to other hobbyists (each using their own free token) as acceptable use was not checked.
- Items the brief asked about that remain unresearched in this session: deck.gl, iTowns, three-geo, Threebox, Bevy, KartaView, Blosm, osm2city, OSMBuildings, NAIP, national lidar and orthophotos, Unity/Unreal licence details.
