# Roadmap

**Working title: Greenfield**, the planner's word for land nobody has built on. Save
storage and command logs keep the name `sim-game`, so nothing saved is lost.

**Core fantasy: grow a village into a city yourself.** You lay the roads and paint the zones,
and the player is always able to build the whole city by hand.

**Novel feature: growth areas.** Draw a boundary and say what kind of neighborhood you want. Developers
answer demand with proposals, a street or two at a time, and you approve them. You still decide where the
town goes, build its important roads and provide services, and you never have to use one.

**Arc: village to city, in eras.** Population unlocks each era. Old buildings stay until demand
redevelops them, so the old core and the new streets sit side by side. Version one has two eras,
village and town. More come once that transition works.

**Look: stylized low-poly.** Flat-shaded, procedurally generated meshes, cheap to draw at scale.

**Citizens you can meet.** Click any car or person to see who they are, where they live and work,
and where they're going, and have the camera follow them.

**Sessions:** quick to start for a 15-minute visit, deep enough for a long evening.

**Platform:** desktop only (mouse and keyboard), in the browser first, then Steam. Maps are
flat or have hills to build on (ADR 0100). **1.0 is the Steam release.**

**First share: a playable toy.** A link friends can open to draw roads and zones and watch a city
grow. It has no economy and no way to fail.

Milestones run in order. Each one ends with something you can see in the browser. "Done when"
lines are the acceptance checks. Items marked **ADR** lock in a contract and need an ADR before
code lands (see [adrs/AGENTS.md](adrs/AGENTS.md)).

## Done

- **M0 – Traffic sandbox.** Road graph, A* pathfinding, lane-queue traffic, 50k agents in the
  browser, road tool, camera, determinism hash, CI checks.

## M1 – Roads that work

A growing city makes traffic. The traffic model has to hold up before anything grows on it.

- Intersection rules so circular waits stop gridlocking the network. **ADR** (replaces the known
  gap in ADR 0006).
- Snapping: new roads join existing nodes and split segments they cross.
- Curved roads (Bézier), behind the existing `lane_point` / `lane_heading` queries.
- Road deletion (bulldoze): implemented with tombstones ([ADR 0013](adrs/0013-road-deletion-tombstones.md)).
- Road meshes in place of lines: asphalt ribbons with simple intersection pads.

Done when: 50k agents drive for a sim-hour on a hand-drawn network with near-zero gridlock
despawns, and the road tool feels good with snapping, curves and bulldozing.

## M2 – A city that grows (playable toy)

- Zoning controls are in: paint a block, one side of a road, a lot or an area
  ([ADR 0083](adrs/0083-zoning-follows-lots.md)).
- Zoning brush: residential, commercial and industrial, each with a low- and high-density
  brush (houses vs. apartments, corner shops vs. stores). You choose density; it doesn't creep
  up on its own (homes do since [ADR 0109](adrs/0109-homes-grow-denser-by-themselves.md)). Zones live on a fixed grid ([ADR 0014](adrs/0014-zone-grid.md)).
- Block-filling lots: zoning paints whole blocks, and the sim cuts lots to fill the space
  between roads, including odd shapes left by curves. Where a block is too deep to reach from
  its edges, the sim adds alleys and small connector streets to reach interior lots. These
  are ordinary roads in the road graph, so cars use them and the player can bulldoze them.
  ([ADR 0016](adrs/0016-blocks-lots-and-alleys.md)). Lots are shapes cut along the roads,
  wedges on curves ([ADR 0018](adrs/0018-lots-cut-along-roads.md)). Many blocks have lots facing their
  short ends too, and widths vary ([ADR 0090](adrs/0090-blocks-are-cut-in-many-ways.md)).
- Buildings appear on zoned lots over time, as procedural low-poly boxes by zone and density.
- Repainting or unzoning occupied land doesn't bulldoze it: the old buildings empty out over
  time and the new zone replaces them. Implemented ([ADR 0023](adrs/0023-gradual-closure-of-rezoned-buildings.md)).
- Citizens get a home and a workplace. Trips run home → work → shop → home on a daily
  schedule, replacing random node-to-node trips ([ADR 0021](adrs/0021-citizens-households-and-trips.md)).
  Households, homes, limited jobs, the resident population counter and unemployment
  statistics are implemented.
- Walking trips: most adults own a car, some don't. Short trips are walked, and adults
  without a car only take jobs and shops within walking reach. Walkers show as small figures
  on the sidewalks, wait at red lights and can be clicked in the citizen inspector. The HUD
  shows the share of trips made on foot
  ([ADR 0026](adrs/0026-walking-trips-and-household-cars.md)).
- Route choice that feels human:
  - Road classes: trips use local streets to reach a main road, ride it, then leave it near the
    destination. Routing searches the main-road layer for the middle of long trips, which is
    also faster.
  - Some randomness: each driver adds a small seeded random change to route costs, so cars
    don't all pick the same "best" route and traffic spreads out. Implemented; the
    per-queued-car delay stays as it was ([ADR 0024](adrs/0024-per-driver-route-noise.md)).
- Citizen inspector: click a car to see the citizen's name, home, job and destination; a follow
  camera rides along. Implemented as a read-only query for the selected citizen
  ([ADR 0022](adrs/0022-citizen-inspection-query.md)).
- Building inspector: click a building to see resident capacity and residents, or total,
  filled and unfilled jobs. Counts describe residency/employment, not physical attendance.
  Shares the citizen panel and refreshes only the selected building; implemented
  ([ADR 0029](adrs/0029-building-inspection-query.md)).
- Demand: a simple R/C/I balance decides what gets built next. Implemented: zoned lots build
  only while their use has demand, shown as R/C/I bars in the HUD
  ([ADR 0025](adrs/0025-rci-demand-gates-growth.md)).
- Day clock and an on-screen time and speed indicator.
- Minimal UI: tool bar (road, zone, bulldoze), population counter.
- Hosted build (e.g. GitHub Pages) so the city is a link.

Done when: someone who has never seen the game opens the link, builds a town of a few
thousand people without instructions, follows a citizen home, and wants to keep going.

## M3 – Looks and feel

The point where the toy starts to look like a place.

- Low-density houses now choose a seeded 8–14 m setback from the road centreline, even
  on roomy lots, so front yards vary. Existing buildings keep their footprints.
- Low-poly art pass: building variety by zone and density, trees, terrain color, water. Build
  the building kit so it can carry an era style (village cottages vs. town blocks) later.
  Low-density commerce now grows small, shallow shops, mostly one storey, with individual
  doors and awnings, varied roof forms, planted rear space and occasional attached pairs;
  high-density commerce keeps full-lot buildings ([ADR 0031](adrs/0031-small-low-density-shops.md)).
- Sky and horizon (implemented): a sky that follows the game clock, with sun, moon, stars and
  drifting clouds, over rolling hills that carry on past the map until they fade into haze.
  Display only: the hills cannot be built on. The camera tilts down to street level when
  zoomed in, so the sky shows.
- Lot scenery (implemented): hide zoning colors outside zoning
  mode. Developed lots get display-only outdoor details in the existing low-poly style:
  green, varied house gardens and paths, planted shop entrances and paved factory service
  yards, with modest parking. These details do not affect gameplay. Vacant zoned land shows
  natural ground rather than zoning colors or prepared plots outside zoning mode. Painting
  still clears wild trees and fields, leaving grass before development. Outdoor details
  follow the standing building's use during closure, not the newly painted zone, and go
  away when the building does. Drawn lot outlines appear only in zoning mode. Houses choose
  stable front gardens, lawns or street-connected parking where space allows, with narrow paths
  aligned to their doors. Backyards choose lawn, a furnished patio, vegetable beds or a tree,
  rather than repeating every prop. Homes, flats and small shops also grow a few trees where the
  lot has room, which stay in view zoomed out. Residential boundaries mix joined hedges, warm-white picket
  fences and open lots. Factory yards choose stable ground, a metal fence, block wall or no
  boundary, a truck court or single drive to a loading door, and one main use: pallets,
  containers, storage tanks or staff parking. Paths, driveways and aprons stay open,
  and boundaries stop at buildings and roads. Shops keep open frontages with varied paving and
  one kind of frontage prop, or front parking when set well back; small shops add one rear use,
  most often a storage yard with a shed and stock. Boundaries take priority
  over loose props so a tree or planter cannot remove a property side. These choices are visual
  only, not parking rules. Fit details to the available outdoor space rather than changing
  building footprints.
- Lighting and shadows, and a day/night cycle that follows the sim clock (lit windows, headlights).
- Varied vehicles (cars, vans, trucks), and detailed pedestrian figures in place of the M2
  placeholders.
- Sound (implemented): buttons tap, construction lands with a wooden knock, zoning brushes
  across paper and bulldozing crunches. The camera hears surf and gulls, running water, crickets at night,
  neighbourhoods by building use and parks with visitors. Nearby construction, moving fire trucks
  and bikes, buses stopping by a stop and clusters of slow cars get occasional sounds. Only moving
  vehicles produce engine passes. Zooming out reduces volume. Interactions, ambience and vehicles
  have separate levels under Volume. Four takes per cue were cut from OpenAI Sound recordings and mixed locally.
  Moving sounds track the agent in stereo. Street-level detail fades into the hum of moving
  traffic at altitude. Wind, showers and storms are the ones on screen, which follow the city clock or a preference,
  and have no simulation effects. Morning birds, afternoon mowing, dinner chatter, paving,
  electrical connections and the end of a building rise have their own cues.
- Seasons and weather (implemented, ADR 0115). Eight days make a year. Street and garden trees blossom in spring, leaves turn and
  fall, fields are sown, ripen, are baled and ploughed, and snow builds up on roofs, gardens and parked cars, then thaws.
  Beaches fill on warm days, most of all in summer. Rain wets the streets, which mirror the lamps at night; fog lies over rivers and
  valley floors on some mornings. Settings can hold a season or a kind of weather. All but the beach visits is display only.
- Instrumental music (implemented). Six pieces generated with OpenAI Sound, with a brief
  flourish when a village becomes a town. The sim clock, population, era and number of people
  travelling guide the choice. Music follows the real hour in town even with Always daytime on.
  There are quiet breaks between pieces and a separate volume slider.
- Juice (implemented): new buildings take 9.6 seconds to build: scaffolding (steel
  standards, timber decks, rails and a brace) goes up, the building climbs inside it in pale,
  unfinished materials with dark windows, then the scaffolding comes down; freshly painted zone cells flash a lighter shade and fade;
  road and bulldoze previews are translucent road-wide ribbons and snap markers glide between
  sim answers. All of it is display only, the sim's buildings are whole from the start, and
  a city's first snapshot after start or load appears at once. Reduced-motion settings skip it.

Done when: a screenshot or short clip is something you'd post.

## M4 – Save, load, share

**Status: complete.** All three items are implemented and the done-when checks pass in a
browser (see "Second slice" below).

- Save and load (implemented): one local full-state save with autosave and versioning
  ([ADR 0033](adrs/0033-single-city-state-saves.md)). Scenarios (M5) can later use the state
  payload as their start state, with goals kept separate.
- Share a city as a link or file (implemented). Opening one forks it: the friend keeps building
  their own copy from where you left off ([ADR 0035](adrs/0035-share-cities-as-forked-copies.md)).
- Replay-based regression tests built from saved command logs (implemented,
  [ADR 0034](adrs/0034-command-log-replay-tests.md)).

Done when: a city survives a reload, and a friend can open a city you sent them and keep
building it.

### Second slice: sharing and replay tests — implemented

- **Sharing.** Download writes the save bytes as a `.city` file; Open file reads one back.
  Copy link puts the compressed save in a `#city=` URL fragment, shown in a field as well as
  copied, and refuses links over 1,000,000 characters. Opening either replaces the local city
  with an independent copy, paused, and saves it at once. The game asks first whenever a city
  could be lost, and only skips the question for a link that starts the game in a browser
  with no saved city.
  Links pasted into a running game also open. Damaged links and files change nothing. The page
  drops the fragment after reading it, so a reload resumes the local copy.
- **Replay tests.** `sim::replay` reads and writes versioned text command logs; fresh cities
  record every command in the WASM wrapper, and development builds download them with the
  Command log button. `crates/sim/tests/replays/` holds a browser-recorded session and
  scripted ones; together they use every command kind and every plant, water piece, zone, road
  class and fires setting, which a test enforces. The test replays each, compares hash,
  population, buildings and trips with its `expect` line, and checks that a save and load
  halfway through ends the same. `BLESS_REPLAYS=1` refreshes expectations after an intended
  change.
- **Verification.** Rust, WASM-worker and frontend tests cover export, forked opening, refused
  files, opening over an unreadable save, link encoding, confirmation rules, clipboard refusal
  and command logs. `scripts/check.sh` and the production build pass. A scripted Chrome session
  (Playwright, against both the dev server and the production build) checked: a developed town
  survives a reload with the same population; a friend opens the link on a first visit without
  a question, gets the same city paused, keeps running and editing it, and keeps it after a
  reload while the sender's city is unchanged; opening a file over an existing city asks first
  and Cancel keeps it; a pasted link asks first; damaged files and links change nothing; New
  city asks, saves at once and survives a reload; the Command log button appears only in
  development. A real 60×60 town with about 140 residents is a 6.8 MB save and a 0.6-million-
  character link.

### First slice: one city with autosave — implemented and verified

Simulation, worker, storage and UI checks pass, including identical continued evolution after
restoring a developed town. `scripts/check.sh` and the production build pass. A scripted
browser smoke test (headless Chrome against `vite preview`) also passes: a zoned town of about
900 residents with moving cars saves, reloads paused with identical HUD statistics and
buildings, survives a cancelled New city unchanged, is replaced by a confirmed New city that
saves at once, and a damaged slot shows an error, stays unoverwritten and recovers only through
confirmed New city.

**Player flow**

- Opening the game reads the local slot before creating a fresh city. A saved city resumes
  paused at its saved tick. A missing save starts a normal fresh city. A failed read or
  invalid save shows an error without silently clearing or overwriting the slot.
- Save city saves immediately. Autosave requests a save every 60 real seconds when the
  simulation has changed, including paused edits; it does not depend on simulation speed.
  Ordinary ticks and successful gameplay edits make the city unsaved; previews, inspection,
  camera motion and speed controls do not. Do not rely on asynchronous work at tab close.
- Show saving progress, the last successfully saved time, unsaved changes and clear errors.
  A commit acknowledges only the state it captured: changes made while saving remain unsaved.
  Failed saves retain the prior committed city and can be retried.
- New city asks before discarding progress and replacing the saved city. Cancel changes
  nothing. Confirm creates the normal fresh city and immediately attempts to save it, with
  errors reported honestly and no late save from the previous city able to overwrite it.
- Explain that storage belongs to this browser and site, and clearing browser data can lose
  the city. No save history, file backups, sharing, accounts, camera persistence or conversion
  of incompatible older saves is included.

**Delivery record**

1. **Sim persistence and tests — complete.** Add a persistence module under `crates/sim/src/world/` with
   byte-oriented save/load methods. Inventory every authoritative field and distinguish it
   from reconstructible scratch state. Write failing round-trip and continued-evolution tests
   before adding the codec. Keep IDs, event ordering and RNG streams intact; reject malformed
   or incompatible data before replacing a world. Follow the existing module structure and
   500-line limit rather than concentrating serialization in `world/mod.rs`.
2. **WASM and worker lifecycle — complete.** Expose thin byte conversions in `crates/sim-wasm`; extend
   `web/src/protocol.ts` for persistence requests and status. In the worker, serialize saves
   between complete ticks and coordinate startup, manual saves, autosaves and confirmed city
   replacement. Reset version caches, selections and clock backlog on replacement; publish
   all geometry even if the new world's version numbers equal the old world's. Keep one tick
   loop, release replaced WASM worlds and prevent stale requests from changing the new city.
3. **Browser storage and controls — complete.** Add a small persistence module beside `sim.worker.ts`
   using IndexedDB, not a new service or backend. Store payload and timestamp atomically in
   one slot. Add Save city, New city, confirmation and accessible status/error text in
   `web/index.html`; put UI coordination in a focused module rather than growing `main.ts`
   past the line limit. Clear interpolation, previews and inspector state on replacement.
4. **Integration checks and documentation — complete.** Extend the existing Rust, WASM-worker and frontend
   test harnesses. Update the root README only once saving is implemented; mark this plan's
   completed steps and ADR 0033's implementation status accurately. Run `scripts/check.sh`,
   the production build and a browser save/reload/new-city smoke test (passed).

**Acceptance checks**

- A developed town with moving cars and walkers, pending growth, edited roads and occupied
  buildings closing after rezoning survives save/load. Compare state hashes, statistics,
  snapshots and inspection counts immediately, then compare subsequent ticks and gameplay
  commands on the same build and target. Exercise cached indexes both before and after load.
- Empty and paused worlds round-trip. Encoding a save changes neither the live world nor
  its future evolution. Truncated, corrupt and unsupported saves fail safely.
- Reload restores the stored city paused; a missing slot starts fresh. Read failures and
  invalid saves cannot be overwritten by autosave. Failed and aborted writes preserve the
  previous committed payload and timestamp, and the UI does not report success prematurely.
  Writes from an outdated tab are rejected atomically; confirmed New city can replace the
  slot. Save retries reopen unexpectedly closed database connections.
- The autosave timer skips unchanged worlds, includes paused edits, and does not mark later
  edits saved when an earlier snapshot commits. Manual saving works without waiting for it.
- Canceling New city retains the current city and save. Confirming cannot be undone by an
  in-flight old save; the new city saves immediately, or clearly reports a storage failure.
  Repeated replacement leaves one clock loop and no stale geometry or inspector selection.

## M4.5 – A great road tool

Building is the core fantasy, and M5's build costs will reward precise tools, so the road tool
gets a Cities: Skylines 2–level pass first. The sim plans every snap, grid and undo, as it
already plans roads: answers stay deterministic and testable, and M6 growth areas can reuse the
same builders through ordinary commands. Slices ship in this order; each is judged in the
browser before the next starts. Slices 3–5 wait for [M4.6](#m46--a-proper-interface), so the
grid tool, upgrade and undo land in the new interface.

1. **Angle snapping and guide lines** ([ADR 0038](adrs/0038-sim-owned-drawing-guides.md)).
   New roads snap to 15° steps (90° and 45° pull hardest) measured from the road they start
   on, or the map axes on empty land. Dashed guide lines line new ends up with nearby road
   ends, along their extensions and perpendiculars. Lengths snap to whole 8 m zone cells.
   Length and angle show beside the cursor while drawing. Where the road joins a road, the
   map shows the angle as an arc, or a square at 90°. Angle, guide and length snapping
   toggle separately; holding Shift turns all three off. Joining existing junctions and roads
   always stays on.
   Straight roads that meet end to end in a line become one road, so no hidden junction pulls
   new roads off their angle ([ADR 0040](adrs/0040-straight-joins.md)).
   Done when: a player can draw a square block and a T-junction exactly at 90° without
   zooming in, and can draw a free-angle road by holding Shift.
   Snapping reach grows with zoom (about ten screen pixels), so this holds at the default
   zoom; approved in the browser after the acceptance audit.
2. **Continuous curves — implemented and approved in the browser** ([ADR 0046](adrs/0046-continuous-curves.md)).
   A separate mode starts with start, bend and end clicks; each later click adds a piece that
   leaves the previous one tangentially. The sim derives the bend for preview and build, and
   refuses an end behind the previous piece's outgoing direction. Existing build commands and
   the save format stay unchanged; freehand drag is not planned. Automated tests cover smooth
   joins, refused pieces, preview/build agreement and cancellation. The browser check passed.
   Done when: a winding road of five pieces has no visible kinks.
3. **Grid tool — implemented and approved in the browser.** Pick a cell size (48, 64, 80, 96 or
   112 m), set the angle with the first edge, then stretch the area in whole blocks. Each grid
   line is planned like a hand-drawn road:
   it joins and splits existing roads, and lines that would overlap are left out. The preview
   shows exactly what will be built ([ADR 0049](adrs/0049-grid-tool.md)). The Grid option of
   the road items takes three clicks (start, end of the first edge, area); Block size picks
   the cell. Automated tests cover a grid over a town's edge with no slivers, the preview
   matching the build, all-or-nothing money and the command log. Approved in the browser.
   Done when: a grid dragged across the edge of a town connects into it with no slivers.
4. **Upgrade.** Click a road or drag along connected roads to switch between street and main
   road; alleys can become streets. Cars keep driving, except on two roads that a change
   joins into one (ADR 0040), whose cars are removed; accepted for now. Dragging is
   implemented: drawing a road over whole roads gives them its class, in place, for the
   difference in build cost ([ADR 0048](adrs/0048-drawing-over-roads-changes-their-class.md)).
   Clicking is implemented and approved in the browser: the Upgrade option of the road items gives
   the clicked road the selected class, on the same terms
   ([ADR 0050](adrs/0050-click-to-change-road-class.md)).
5. **Undo and redo — implemented; awaiting the browser check.** For every placeable built with a build tool: roads (including grids and
   class changes), power plants and lines, pumps, towers and fire stations, and their
   bulldozing, and zoning; not demolished buildings or cleared ruins. Many steps, Ctrl+Z and
   Ctrl+Shift+Z. A whole continuous curve chain is one step. Undo refunds what the edit
   charged; redo charges it again and is refused if the city cannot pay. Undo removes what an
   edit added and restores what it removed, as a new edit with new IDs; buildings it cleared
   stay gone. History lives in the sim and is saved and shared with the city
   ([ADR 0051](adrs/0051-road-edit-history-revised.md), amended for water and fire).
   Done when: building, upgrading, a curve chain, plants, lines, pumps, towers, stations and
   bulldozing can each be undone and redone, also after a reload, and replay tests stay exact.
   Undo and redo sit at the end of the build bar. Each names its step and money, and hovering
   one draws what it would take away and put back.

Done when: someone used to Cities: Skylines lays out a town's roads without fighting the tool.

## M4.6 – A proper interface

**Status: implemented.** All four slices are in place and the done-when checks pass, including
a small town built in the browser with only the new interface. The item pictures add about
60–280 ms at startup (shown in the debug panel).

The interface was still a developer's: one row of about 25 text buttons, a block of monospace
text that mixes player figures with frame timings and key help, and a save panel that never
goes away. The roadmap adds roughly three times as many tools (grid, upgrade, undo, services,
overlays, transit), so the screen needs a shape that holds them, and it should look
like a game. It runs before M4.5's slices 3–5. Layout and style need no ADR
([adrs/AGENTS.md](adrs/AGENTS.md)); the sim, protocol, saves and replays do not change.

- **Layout.** A slim top bar shows the clock and speed, population, money, power and R/C/I
  demand. Clicking a figure opens its details, and a figure turns red when something is wrong:
  power short, the city in debt, a failed save. The bottom build menu has three levels:
  categories in build order (Roads, Zones, Power; later Services, Transit), picture
  items (street and main road; six zone brushes and unzone; coal, solar, wind and power line)
  and options (straight, curve, continuous, snaps, a one-line hint). Bulldoze and Views sit
  apart on the right. Save, share, sound and the development command log move into a ☰ menu;
  frame and tick timings, stuck cars and failed routes move into a debug panel opened with the
  backtick key. With no tool selected, only the top bar and the category bar show.
- **One list.** Categories, items, options, labels, keys, tooltips and picture models come from
  a single list in the code, and the menu is built from it, so a new tool is one entry and one
  model. The road, zone and power tools keep their canvas handling and sim commands; the menu
  owns which button is selected.
- **Look.** Dark frosted glass panels, a crisp sans-serif, blue for the selection and red only
  for problems. Item pictures are drawn in the browser from the game's own models; category
  icons come from small low-poly models in the same style (road piece, zone slabs, lightning
  bolt, bulldozer, binoculars).
- **Behaviour.** Every current key keeps its meaning. Views combine as today: one ground overlay
  at a time (air, ground, noise, land value), with traffic colours and power markers separate.
  Picking a power tool shows the power view until the tool is put away.
- **Out of scope:** title screen, settings, notifications, statistics graphs, keybinding
  editor, first-run hints, locked era items and citizen portraits.

Slices, each checked in the browser against the approved look before the next starts:

1. **Frame and look.** The style, the top bar with detail panels and warnings, the ☰ menu and
   the debug panel. The old HUD text and city panel go; the old toolbar stays, restyled.
2. **Build menu.** Categories, items with text labels, the options row and hint, Bulldoze,
   Views, and the power view with power tools. The old toolbar goes.
3. **Pictures.** Item pictures and category icons drawn from models.
4. **Inspector card.** The citizen and building inspector as a card in the same style.

Done when: every action in today's interface is reachable and every key works as before; with
no tool selected only the top bar and category bar show, and developer numbers appear only in
the debug panel; a test shows that one list entry adds a working item; power turns red when
the town needs more than it has and its panel explains why, and money turns red in debt; item
pictures come from the game's models; every control works from the keyboard and has an
accessible name; `scripts/check.sh` passes; and a small town can be built in the browser using
only the new interface.

## M4.7 – Road signs

**Status: implemented; awaiting the browser playtest.** The interface is redrawn as road signs,
and says what to do next. Rules are in [DESIGN.md](DESIGN.md); names and problem signs are in
[ADR 0061](adrs/0061-town-names-and-problem-signs.md). It replaces M4.6's glass look and its top
bar figures, whose details now sit on their boards.

- **Boards** hold items in groups and fold to a strip while building, with Upgrade beside Build
  new, roads drawn as lanes, and / to find anything. They are built to hold fifteen road types
  and twenty services; those and transit lines come with the features themselves.
- **First day:** the town's welcome sign ticks off a first street, houses, work and power.
- **Problem signs** point the way to what the town lacks, and mark what answers it on the boards.
- **Cards** name the family in a house, lead to each person, and show a trip as it goes.
- **Views** are twelve tiles, one at a time, each with a key in words.

Done when: a new player builds a street, homes, work and power without help, and someone looking
at a grown town can say what it needs next and where.

## M4.8 – Road types

More kinds of road, so the player can fix traffic and shape neighbourhoods. Multi-lane main
roads move here from M7; highways and interchanges stay there.

1. **Tree-lined street: implemented; awaiting the browser playtest.** Half the traffic noise and
   dearer land for the lots on it, for a higher price, from the village era
   ([ADR 0062](adrs/0062-tree-lined-streets.md)).
2. **Four-lane main roads.** Main roads get the two lanes each way they are drawn with in the
   road board. Cars pick a lane as they enter, by their next turn and the shorter queue. No lane
   changes mid-road at first. Built ([ADR 0064](adrs/0064-four-lane-main-roads.md)),
   awaiting the browser playtest.
3. **One-way streets**, from the town era. Cars follow the direction drawn, walkers go both ways.
   A street that leaves buildings no way in or out by car can be built, with a warning. ADR 0066.
   Built; awaiting the browser playtest.
4. **Pedestrian streets**, from the town era. No cars; people walk farther to reach them and
   land there is worth more. Built ([ADR 0068](adrs/0068-pedestrian-streets.md)), awaiting the
   browser playtest.
5. **Bike lanes**, from the town era, for people who ride where it is too far to walk. Built
   ([ADR 0070](adrs/0070-bikes-and-bike-lanes.md)), awaiting the browser playtest.

Done when: a jammed main road clears after an upgrade, and a player picks a street type for
what will stand beside it.

### Road builder – first version done

Design roads in the town era. Every road has pavements on both sides. Turn lanes are
assigned automatically. Designs are saved with the city.

1. **Builder screen** ([ADR 0084](adrs/0084-roads-of-your-own-design.md)). “Design a road” on the road
   board arranges lanes within today's widths, at most two each way. Barriers and medians are
   for looks only. Built.
2. **Fuller roads**, in the milestones below ([ADR 0089](adrs/0089-a-road-is-a-cross-section.md)). Each merges alone.
3. **Updating built roads.** Editing a design makes a new one and leaves built roads alone. “Change the roads”
   gives every road of the old one the new design, for a price ([ADR 0096](adrs/0096-crowds-slow-people-and-every-road-of-a-design-changes-at-once.md)). Built.

The [road builder spec](ROAD-SPEC.md) says what each part does and when it is done.

| Milestone | The player gets |
|---|---|
| 0. Built | Bike lanes anywhere, sidewalks from 2 to 6 m; awaiting the browser playtest |
| 1. Built | Avenues of up to four lanes each way and 30 m, with junctions that fit |
| 2. Built | Dividers no vehicle crosses |
| 3. Built | Local lanes where cars stop at the door |
| 4. Built | Crossing in stages, bus stops inside the road |
| 5. Built | Turn lanes: automatic, then chosen |
| 6. Built | Crowds slow people, wide sidewalks help; change every road of a design |
| **7. Freeways** | Own ADR and spec |

Milestones 1 to 6 are built (ADRs 0091 to 0096) and wait for the owner's playtest. Freeways wait for the owner's word.

## M5 – A game loop

Goals and consequences, kept light so they don't crowd out building.

- Money: build costs, taxes, upkeep (implemented, [ADR 0036](adrs/0036-money-build-costs-taxes-upkeep.md)).
  A fresh city starts on an empty map with $150,000. Roads cost money to build by length and
  class and refuse to build when the city cannot pay; the road tool quotes the cost. Every road
  costs upkeep, and residents and filled jobs pay taxes, per clock hour. A flat $2,000 grant per
  clock hour pays for early roads before taxes can. Upkeep beyond income can push the
  balance into debt, which only stops new roads. The top bar shows the balance and net income;
  its money panel shows taxes, grant and upkeep.
  Bulldozing, zoning and sim-built alleys are free. Tax rates are fixed for now.
- **First slice: pollution and land value — implemented** ([ADR 0037](adrs/0037-pollution-and-land-value-steer-growth.md)).
  Industry, traffic and (since ADR 0044) coal plants make air pollution, ground pollution and
  noise, which lower land value.
  Homes, and shops a little, grow first on high land value; industry ignores it. Nothing
  standing is closed or emptied. It needs only buildings and traffic, so it comes before
  services.
  - Sim: a pollution grid aligned to the zone grid (4×4 zone cells per cell). Smoothed
    traffic flow per road and ground pollution per cell build up over time. Air, noise and
    land value are rebuilt on a fixed sim-time cadence, not every tick. All are saved. The
    ADR 0025 growth check gains a land value threshold for residential (strong) and commercial (mild).
  - Saves: version 3 holds money and pollution. Older saves and links are refused, like other
    version changes (ADR 0033). Bless replay `expect` lines once.
  - Display: overlays for air, ground, noise and land value; display-only haze and stained
    ground. Add the snapshot format to CLAUDE.md with the Rust writer and renderer reader.
  - Perf: compare `traffic_bench` ms/tick at the default size and `--scale la`.
  - Built: the P button cycles air, ground, noise and land value; the plain view keeps a faint
    haze and stain, and factory chimneys puff display-only smoke. At `--scale la` (about
    600,000 cells) an update costs about 10 ms once every 100 ticks, about 0.1 ms a tick on
    average; the default bench is unchanged. In a test town, the strip beside a factory
    district (and a main road) grew 5 homes against 11 to 19 in strips farther away.
    Not yet checked by hand: the full browser save and reload flow.

  Done when: in a town with a factory district and a busy main road, new homes visibly fill
  the quiet, clean blocks first and the dirty ones only when housing demand is high; an
  old factory site stays tainted for a few sim days after rezoning; the overlays explain
  why.

- **Power — implemented** ([ADR 0041](adrs/0041-power-grids-follow-roads.md),
  [ADR 0042](adrs/0042-roadside-pieces-snap-to-roads.md)). Roads carry power. Coal snaps beside
  roads and offers industrial jobs; off-road solar and wind connect through transmission lines.
  Plants and lines remain free, alongside the road economy. Solar follows daylight, wind
  varies from the seed, and coal output is constant regardless of staffing.
  - Lots need both sufficient R/C/I demand for their land value and available power.
    Unpowered buildings keep their residents and workers but fill no vacancies. Starter
    power supports a hamlet before the first plant; shortages leave newer buildings dark.
  - Plants clear their land; line corridors remove buildings and block growth until removed.
    Lines snap to plant terminals, roadside poles and other line ends.
  - The HUD reports supply, use and waiting lots. Unpowered buildings have markers; the power
    view colours grids. Detailed low-poly models show each plant type without changing state.
  - Save version 4 combines money, pollution and power. Older saves and links are refused.
    Coal plants puff display-only smoke from their chimney; plants do not yet add costs.
  - Coal plants pollute like a large factory: air, noise and ground pollution lower land
    value around them; solar and wind stay clean
    ([ADR 0044](adrs/0044-coal-plants-pollute.md)).

  Done when: a player grows a village on starter power, sees why growth stops, adds a plant,
  and connects an off-road wind farm with a line.

- **Water — implemented and approved in the browser** ([ADR 0052](adrs/0052-water-follows-roads-and-supplies-dense-buildings.md)).
  Pipes follow roads. Roadside pumps give less water on polluted ground; water towers store
  spare water for shortfalls. Only dense buildings need water: low density is on wells. Dry
  dense lots don't build, and dry dense buildings slowly empty after a day's grace, then
  refill when water returns. Pumps, towers and power plants get build costs and upkeep.
  Later slice: sewage outlets that add ground pollution.

  Done when: a village grows with no pumps, dense zones wait for water with a clear reason, a
  pump beside a factory district visibly gives less, a tower carries a network through a
  dip, and a cut-off dense block empties slowly and refills once reconnected.

- **Fire — implemented and approved in the browser**
  ([ADR 0053](adrs/0053-fire-stations-send-trucks-through-traffic.md)). Roadside fire
  stations cover buildings within a driving distance along roads and raise their land value.
  Above about 1,000 residents, grown buildings occasionally catch fire (industry and dense
  more often). A station sends a real truck through traffic; one that arrives in time saves
  the building, otherwise it burns down, its people rehome or leave, and ruins stand for a
  day before the lot regrows. A city setting turns fires off. Police, health and schools
  later reuse the same shape.

  Done when: a town nearing 1,000 people sees the warning, builds a station, watches a truck
  cross town and save a house, loses a building in an uncovered or jammed area, and can turn
  fires off.

  Built: the fire station under Services (key H), the fire view under Views, red trucks, flames
  and ruins, and a fire figure in the top bar whose panel shows a fire and turns fires off.

- Remaining services with coverage areas: roads maintenance, then police, health and schools.
- **Children** ([ADR 0054](adrs/0054-children-births-and-growing-up.md)): implemented and
  approved in the browser. Families arrive with children and have babies when their home has
  room.
  Children grow up in about 10 clock days, look for work, then move into a vacant home or
  leave the city. No old age yet.
  Done when: a town with spare housing grows without arrivals, and a grown child is seen
  taking a job and moving into their own home. The citizen card marks adults who grew up in
  town and whether they have found a home of their own yet.
- **Schools and education** ([ADR 0055](adrs/0055-schools-and-education-levels.md)), after
  children. Primary and high schools beside roads, with seats and an area along roads.
  Children walk or are driven to school; schooled children grow up more educated. Dense
  industry prefers primary-educated workers and offices high school (stores did until
  [ADR 0075](adrs/0075-offices-and-stores.md)); less-educated
  workers fill those jobs more slowly. Arrivals bring a mix. University is still to come.
  Done when: school runs fill the sidewalks at 8am, and a town that built schools early sees
  its dense shops fill faster a childhood later.
  - Slice 1, education levels — implemented. Arriving adults bring 60% primary, 30% high
    school and 10% university; children and grown children have none until schools exist.
    Dense industry prefers primary and dense commerce high school; a less-educated seeker
    takes such a job only after waiting a quarter to half a clock day. Save version 10.
  - Slice 2, school buildings — implemented. Primary schools ($4,000, now 510 seats, 12 teachers)
    and high schools ($7,000, now 1,020 seats, 24 teachers) are placed beside a road from the
    Services menu, bulldozed and undone like fire stations. A child takes a seat at the
    nearest school of their stage that covers their home, is within walking reach and has
    room; a child seated for at least half a stage when it ends gains that level. Teacher
    jobs prefer high school education. Homes in a school's area gain land value. Nothing
    shows seats or pupils until slice 4.
  - Slice 3, school runs — implemented. An enrolled child walks to school between 7:30 and
    8:00, stays until about 14:30 (ADR 0081) and walks home, drawn as a smaller walker. A child
    without a seat stays home.
  - Slice 4, seeing schools — implemented. The Schools view tints homes by the school areas
    that reach them, roads inside an area and each school by how full it is. Clicking a
    school shows its seats, pupils and teacher jobs; a citizen's card shows their education
    and school; the population panel shows adults' schooling and children without a school.
  - Slice 5, lifts — implemented. A child whose school is too far to walk is driven by a
    household adult with a car, who drops them on the way to work and fetches them after
    school; such children can enrol at any school whose area covers their home.
    Save version 12.
- **Money follows city quality** ([ADR 0056](adrs/0056-taxes-follow-city-quality-and-services-have-budgets.md)),
  after schools. Three slices:
  1. Taxes: each resident's tax scales with their home's land value and each filled job's with
     its worker's education. Implemented, with land value reworked so shops, fire cover and
     schools raise it ([ADR 0060](adrs/0060-land-value-starts-halfway-and-sets-taxes.md));
     awaiting the browser check.
  2. Service budgets: each fire station and school sets its trucks or seat blocks; upkeep and
     staff follow. Cuts take effect gradually.
     Implemented: 1 to 6 units, set on the building's card.
  3. Tax rates for homes, shops and offices, and industry, set by the council, and running costs that grow with the
     town ([ADR 0122](adrs/0122-the-council-sets-taxes-and-a-town-costs-money-to-run.md)). Implemented; next: the owner plays it.

  Done when: two otherwise equal towns, one clean and schooled, one polluted and unschooled,
  show a clear gap in taxes; a player trims an idle station to save money and adds a truck
  to a busy one.
- **Citizen happiness** ([ADR 0058](adrs/0058-citizen-happiness-steers-demand-and-move-outs.md)):
  implemented. Mood comes from power, water, fire cover, air, noise, a job and the commute.
  A happy city draws people in; a household that stays miserable for a clock day may leave.
  The citizen card shows mood, complaints and commute minutes; the population panel shows the
  city's mood and top complaints; Views has a happiness overlay. Tax rates that cost
  happiness come later (ADR 0056, slice 3).
  Done when: cutting power to a district turns its homes red in the happiness view, residential
  demand falls, and some of those households move out until power returns.
- **Parks and daily life** are in ([ADR 0082](adrs/0082-public-spaces.md),
  [ADR 0081](adrs/0081-shifts-and-outings.md)). Still to draw: visitors inside parks.
- **Homes show how their area is doing**, in progress. Two steps:
  1. Looks only ([ADR 0087](adrs/0087-homes-show-their-condition.md)), implemented. Homes slowly
     shift between run-down, ordinary and well kept, neighbours at different times. It takes
     dirty air, noise, unhappy residents or a power or water cut to run a home down, not cheap
     land alone. Homes can always recover; no abandonment. Shops and offices later.
  2. Real upgrades, such as an extra floor, with a balance pass.
- **Data overlays** ([ADR 0057](adrs/0057-data-overlays-for-traffic-and-services.md)):
  implemented. Views gains Traffic (roads with cars, green flowing to red jammed, eased over
  readings) and Services (lots green with power, water and fire cover, amber missing one, red
  missing more) beside land value.
  Happiness has its own view (ADR 0058).
- Two modes:
  - **Sandbox:** never fails. Problems slow growth or make people move away, but there is no game
    over.
  - **Scenarios:** a set start and goal ("reach 5,000 with no gridlock", "rescue a bankrupt
    town") that you can fail. Built on M4 save files: a scenario file pairs an unchanged
    ADR 0033 save payload (the start state) with a separate goals section, so goals never
    enter the sim's save schema. The scenario file format needs its own ADR. The first is to rescue a bankrupt town: pay its
    way by a deadline.

Done when: there is a reason to plan and a way to struggle in scenarios, and sandbox still feels
relaxed.

## M6 – Eras and growth areas

The village becomes a town, and the town learns to grow where the player lets it.

- **Eras — implemented** ([ADR 0059](adrs/0059-eras-village-and-town.md)). Village (dirt
  roads, cottages, small shops) and town (paved streets, shopfronts, apartments). A new city is
  a village; 1,500 residents unlock the town era, which brings main roads and dense zones.
  Roads follow the city's era; each building keeps the era it was built in.
- **Era zones.** Agriculture is in ([ADR 0114](adrs/0114-agriculture.md)). The Agriculture slider sets how much prepared land a new map tries to place. Where there is a way in, a family already works fields near the first street. The Farmland view shows what can be worked. A player can work, prepare, protect or retire fields. Farm jobs count towards industry and their goods supply shops or go for export. Offices (clean jobs, no shops) are in
  ([ADR 0075](adrs/0075-offices-and-stores.md)), from the town era.
  Townhouses, between houses and apartments, are in ([ADR 0076](adrs/0076-townhouses.md)), from the town era.
  Flats over shops are in ([ADR 0067](adrs/0067-flats-over-shops.md)), from the town era.
- **Gradual redevelopment.** Village buildings stay until demand replaces them with town-era
  ones. Mark buildings or areas as heritage to protect them.
- **Larger services.** Proposed to the owner; details open.
  The town era unlocks a large pump, a pumping station that must stand on the riverbank and
  gives the most water, and a large fire station that starts with 6 engines and can go beyond
  today's limit of 6. Large schools follow.
- **Era-tied transit.** The town era brings buses, with simple stops and lines.
  Buses are in ([ADR 0069](adrs/0069-bus-lines-of-roadside-stops.md)): lines of roadside stops,
  1 to 6 buses each, driving in ordinary traffic. People take one when it is the quickest way
  ([ADR 0072](adrs/0072-people-go-the-quickest-way.md)). Main
  roads can have bus lanes ([ADR 0077](adrs/0077-bus-lanes-are-a-main-road.md)). Transfers are not in.
- **Land that shapes the town.** A river to build beside, dear bridges and a riverside worth
  having ([ADR 0074](adrs/0074-the-land-is-a-height-field-with-a-river.md), from the
  [exploration](explorations/terrain.md)). Eleven map types are in, from a wide river to a peninsula
  ([ADR 0080](adrs/0080-kinds-of-map.md)). Hills are in, with slopes that
  cost money and speed and views worth paying for ([ADR 0100](adrs/0100-hills-are-the-same-land-raised.md)), rivers in valleys,
  streams and standout tops ([ADR 0105](adrs/0105-rivers-keep-to-valleys-tops-stand-out-and-streams-are-for-looks.md)). So are four coasts,
  with beaches people visit on warm days ([ADR 0101](adrs/0101-the-sea-is-deep-water-and-beaches-lie-on-it.md)). Next is a river
  that carries dirt downstream, followed by lakes. A harbour could follow the coasts. Editing the land stays out until those are in.
Done when: a player can take a village to a town entirely by hand. Councilors, once planned here, gave way to
[growth areas](#quarters-and-growth-areas).

### Quarters and growth areas

The player should not have to draw every back street, but the owner does not want to take their hands too far off
the game, nor to end up with a traffic simulator. So the player decides where the town goes, what shape and what kind of
place, and the town does the local streets. Main roads, bridges, services and transit stay the player's. What already
stands is kept, so you can draw the main street or square and let the rest fill in around it. Building everything by
hand stays possible.

- **Quarters – built, all fifteen kinds** ([ADR 0108](adrs/0108-a-quarter-is-laid-out-by-one-seeded-command.md)). Outline
  land, pick a kind, and get streets and zoning. What is still rough is under [Known bugs](#known-bugs).
  - Mostly one use: cottage lanes, winding suburb, straight rows, deep blocks, shopping center, strip mall,
    office park, industrial park.
  - Mixed use: old town, main street, planned neighborhood ("Neighborhood" in the game), downtown, waterfront
    quarter (on a river or the sea only), transit village (densest at a bus stop), workshop quarter (small industry,
    shops and homes).

  Next: the owner tries them. Done when (proposed): a player outlines open land at the edge of a town, picks any of the
  fifteen kinds, and gets a filled-in place they can tell from the others and want to keep.
- **A town that grows denser by itself – built** ([ADR 0109](adrs/0109-homes-grow-denser-by-themselves.md),
  [0110](adrs/0110-work-grows-with-the-town-and-builders-take-time.md)). Zone homes, shops or industry for any size or kept small; the town
  decides the rest. Shops gather on the corners and streets most people pass, among homes too
  ([0112](adrs/0112-shops-gather-where-people-pass.md)). Mixed use is allowed on that land rather than painted
  ([0111](adrs/0111-mixed-use-is-something-land-allows.md)). Next: the owner plays it. Then merging lots.
- **Land with a past – built** ([ADR 0113](adrs/0113-a-map-has-a-past.md)). New maps start with farm lanes, fields and an old river
  crossing. Roads along them cost less, growth starts there and grids bend to them. Next: the owner plays it.
  Then quarters that bend too.
- **Visible construction – built** ([ADR 0117](adrs/0117-buildings-take-time-to-build.md)). Buildings take hours to a day to build and open
  when done, from a dug-out lot through frame and scaffolding, with cranes over tall ones. Next: the owner plays it.
- **Growth areas – first version built** ([ADR 0119](adrs/0119-developers-build-a-quarter-a-block-at-a-time.md)): the faint plan, planning again
  around roads, and proposals with a reason and the services they strain. A *Steady* area builds without asking while services
  and a reserve of money allow ([ADR 0121](adrs/0121-a-steady-area-builds-without-asking.md)). Next: the owner plays it. Then *Boom*, if Steady
  feels slow and shortages turn out to hurt: several blocks at once, ahead of demand. And neighbors. Decided by the owner on 2027-01-01:
  - The town pays for the streets of an area, in every mode.
  - A faint plan shows when the area is drawn. Streets not yet built are planned again around what the player adds.
  - Developers propose each phase, a street or two, and the player approves it. Each area has a switch to trust them without asking.
  - What makes a proposal a real choice: how it strains services, and how neighbors take it.
  - They replace the councilors: one idea, not two.

  Proposed, not decided:
  - The player marks several areas and gives each a kind. Demand decides which one grows and, in a mixed one, which part
    comes next: a shortage of homes extends the neighborhood, a shortage of jobs the industrial park. They grow a street
    and a few lots at a time from existing roads, using the quarters' planner.
  - They never spread past the line the player drew, and the town says when one is full. Homes in them grow denser as
    anywhere else (ADR 0109).
  - The player can build inside one, bulldoze parts of it or stop it at any time.
  - When demand has nowhere to go, the town proposes a place and a kind, such as an office park by the highway. The
    player accepts, moves it, picks another kind or refuses.

  Done when (proposed): a player marks a neighborhood and an industrial park, works elsewhere, and sees each grow when
  the town is short of homes or jobs, without crossing its line.
- **Residents' requests** ([spec](REQUESTS-SPEC.md)). They come from how people live. Parks and schools, at a spot the
  player can drag, are in (ADR 0116). Later footpaths, where people have worn a track across open ground.

### Railways

Regional trains come before a metro. A station pulls the town towards it while the track divides it. Each step is playable
by itself; steps 3 to 5 need an **ADR** before code where they change [0118](adrs/0118-trains-cross-the-map.md).

1. **The state's line – built** ([ADR 0118](adrs/0118-trains-cross-the-map.md)). Trains cross the map, a country station
   brings people on foot, and streets cross the track at barriers.
2. **The town's first service – built** ([ADR 0120](adrs/0120-the-town-runs-trains-on-the-states-line.md)). From the town
   era the town adds stations to the state's line and pays for up to three trains of its own for each of the state's.
   Residents ride them. Next: the owner plays it.
3. **Own track**: branches off the state's line, and lines that stand alone.
4. **Heights**: embankments and bridges over and under the track. Needs roads with heights of their own, which ADR 0100
   rules out today.
5. **Freight**: sidings and yards that serve industry.

## M7 – Scale and Steam (1.0)

- Reach the scale target in ADR 0012: a Los Angeles-sized city at rush hour (about 250k cars
  driving) at 10x speed, measured with `traffic_bench --scale la`. Culled or delta snapshots,
  shader-side vehicle interpolation, wasm threads if a profile calls for them (ADR 0002).
- Lane changes, highways and interchanges.
- Electron or Tauri wrapper, settings menu, keybinding options.
- Steam page, achievements, workshop (only if mods are in scope). **ADR** for mod support.

Done when: the game is on Steam.

## Known bugs

Only ones the owner has agreed to leave, or that are waiting their turn. Others are fixed before the next feature starts.

- On a low window the last lines of “Design a road” are cut off until you scroll (ADR 0084).
- Riders set out and arrive in the middle of a block straight in their lane. Where a bike lane has a car lane outside it,
  they hop across that lane without looking (ADR 0089). It needs a way over from the kerb that waits for a gap.
- Now and then a car's side brushes a rider going the same way. Riders without a bike lane keep 0.9 m from the middle of the
  car lane, so on a bend, or where cars and riders close up from a road with a bike lane onto a side without one, the two
  touch. With a bike lane one way only, towns have about as many overlaps as with one at the kerb, and a road of
  right-angled bends has more (ADR 0089). Buses, being wider, do it far more: 1,300 to 1,600 overlaps in 40,000 ticks where
  such designs alternate with streets, and 662 to 815 on ordinary main roads.
- Riders can pass through a car that has stopped across the bike lane where two roads meet, when the road ahead is full.
  Worst under heavy traffic on right-angled bends where a design with its bike lanes in the middle alternates with a main
  road: 77 times in 40,000 ticks (ADR 0089).
- Where a street meets a road with a bike lane by the median, a rider crossing to that lane and a car leaving beside them
  can both go: 9 overlaps over eight towns (ADR 0089). Counting such paths as crossing fixes it but leaves a few cars stuck.
- Riders going against a one-way design ride at the edge of the lane for cars, facing them, as on a one-way street.
- A piece can be placed on up to 2 m of the sidewalk of a main road it does not face (ADR 0085).
- Redo sometimes brings a road back as two pieces in the same place, or a bus line without one of its stops (ADR 0051).
- In a badly jammed town, people who take the bus around 7:00 can arrive later than on foot (ADR 0072).
- Quarters (ADR 0108, `crates/sim/src/quarter/`). `examples/quarter_survey.rs` draws random outlines round grown towns and measures these:
  - About one outline in 350 stays more than a third empty, where a road or stream leaves odd pieces of land.
  - Beside a town whose edge street it cannot share, a quarter stands about 50 m off (`STAND_OFF`), with an empty strip between and
    sometimes a kink or sharp corner in its edge.
  - About one lot in five is a sharp wedge in neighborhoods, cottage lanes and winding suburbs, round cul-de-sacs and where
    curved streets meet at a slant. Other kinds have few.
  - Beside existing roads, up to a quarter of what is zoned can lie outside a small outline, as whole blocks are zoned.
  - Ground on the far bank of a river is laid out too, without a bridge: nobody moves in there until the player builds one.
  - An old town's square is bare grass until the player puts a plaza or park there.
  - Previews of very large old towns and neighborhoods take about a fifth of a second.

## Parking lot

Ideas worth keeping that aren't scheduled:

- Outside connections beyond the road people move in by (ADR 0104) and its commuters and freight (ADR 0106): more than one road.
- Trams, then metro, both after the railways above.
- A third era (city: towers, highways), once village → town works.
- City policies: [spec](POLICY-SPEC.md). Council sessions decide bus fares and parking, and calm streets for a drawn district (ADR 0098, 0099); petitions are next.
- Shared-seed scenarios with scores to compare with friends.
- Parks that fill irregular gaps or whole empty blocks rather than fixed square sites (ADR 0082).
- A feed of citizen life events (moving in, changing jobs, complaints).
- Districts, disasters, multiplayer (determinism keeps lockstep open), a photo mode.

Out of scope for now: touch, tablet and phone controls.
