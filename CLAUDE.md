# Project rules for agents

Architecture decisions and their reasons live in `docs/adrs/`. Read the index before changing
architecture. If a change contradicts an ADR, say so and write a superseding ADR.
What to build next and why lives in `docs/ROADMAP.md`. How the interface looks and why lives in
`docs/DESIGN.md`; follow it for any interface change. Work on the current milestone unless told otherwise.

## How much process
Match the effort to what could go wrong. The owner would rather play a rough version today and
report a small bug than wait for a polished one.
- **Small or visual** (layout, wording, icons, tips, prices, a single number): change it, look at it in
  the game, run `scripts/check.sh` once, push. No brief or helper session.
- **Normal features**: the same, plus tests for the new rules and an ADR if the decision is hard to
  reverse. The author reads the full diff once before merging.
- **Show it early.** Get a playable version to the owner within about an hour, and say what is rough. Their
  reaction decides what gets polished.
- **Measure to decide.** Name the question first, run one town with two or three seeds, and stop once
  the answer is clear. More than 15 minutes of measuring needs a reason the owner has heard.
- **Bugs found while working** are fixed before the next feature starts. "Known bugs" in `docs/ROADMAP.md` is only
  for ones the owner has agreed to leave, or that are waiting their turn.
- Helpers are for work that can run side by side. Do not start one for something quicker to do than to brief.

## Architecture
- The sim (`crates/sim`) is the source of truth. The frontend never computes game state; it sends
  commands (`web/src/protocol.ts` → worker → `World::apply`) and draws snapshots.
- The sim must stay deterministic: fixed `dt`, seeded `Rng`, no `HashMap` iteration order in logic
  that affects state, no wall clock, no floats from JS feeding state except through `Command`.
  `World::state_hash` exists to check this.
- Storage is struct-of-arrays (`Vec` per field). Keep it that way for anything with 10k+ entries.
- Ids (`NodeId`, `LaneId`, `AgentId`) are indices and append-only.
- A `LaneId` is one direction of a road: road `k` owns lanes `2k` and `2k + 1`. A
  lane has up to four queues side by side, its numbered `Track`s, 0 at the kerb (ADR 0064, 0089, 0091); go through
  them with `Track::of`, and reach a lane's cars through `Traffic::queue(track)` or `Traffic::cars(lane)`, never
  `queues` alone.
- `crates/sim-wasm` only converts types. Logic goes in `sim`.
- Hand-written code files, tests and scripts included, stay at or under 500 physical lines.
  Split a growing file by responsibility into a module folder (`foo/mod.rs` plus private child
  modules; integration tests as `tests/foo/main.rs`), not into numbered chunks.
  `scripts/line-limit.mjs` enforces it and skips generated WASM bindings, dependencies and docs.

## Snapshot formats
- Road designs (ADR 0084): a player's road is class 16 + 2 × its design's number, + 1 if it runs against
  the way it was designed (only the sim picks that one), in every message that carries a class. Look one up with
  `lookOf` (`web/src/road-designs.ts`); never compare a class to a preset to learn its width or lanes.
  `designs` carries `layouts`, `[main, hidden, n, then kind, packed, width per strip]` per design from left to
  right along the road (width in decimetres), and `names`; sent after `cityReset`, before `roads`, and on change.
  `sections` is how each lies on the ground, `[half, left, right, n, then left per strip]` in centimetres: from the
  middle to the edge of the asphalt and to the outer edges of both pavements, and each strip's left edge right of the
  middle. Sidewalk strips, one at each end or none, give the pavements widths of their own.
  The sim's `Section` (ADR 0089) is the one place that works widths and offsets out; never add them up on the page.
  `presetDesigns` carries the presets' lanes, `sections` (without strips), the strip widths and `ready`, more designs to start from by name. `quoteDesign` answers `designQuote`
  (`fault`, `strip`, price, `Note` bits, `pavement`, `reach` and `beyond`: how far a road may go from its middle and by how much a sidewalk passes that, and `turns`, `TurnBit`s per strip where dividers part lanes going one way, ADR 0092), `saveDesign` answers `designSaved` with the class to draw with,
  `hideDesign` takes one off the board. Command logs write `design street|main <strips>` with
  `car30>`, `<bus30`, `bike14>`, `trees14`, `median10`, `barrier4`, `platform30`, `sidewalk30`, then `design0` as a road's class;
  `car30>:ls` draws arrows (`l`, `s`, `r`) and `median30:<>` gives turn lanes to those ways.
  `packed` is 1 for back plus twice `Strip::turns`: `TURN_*` bits of a lane's arrows, `BAY_*` bits of a strip that makes room
  for turn lanes (ADR 0095). `turns` in `designQuote` answers both, for the lanes as they are and the strips as they could be.
- Agents: `[x, y, heading, speed_ratio, kind]` per agent (`SNAPSHOT_STRIDE`, `AGENT_STRIDE`),
  speed_ratio < 0 = hidden, kind 0 = car, 1 = walker on the sidewalk (ADR 0026), 2 = fire
  truck (ADR 0053; not a citizen, so inspecting one answers null), 3 = child walker, drawn
  smaller (ADR 0055), 4 = bus (ADR 0069; inspecting one answers `line`),
  5 = someone on a bike (ADR 0070), 6 = a goods truck, driving or standing at a kerb (ADR 0106). Frames go out at most
  ~60 a real second; the page returns drawn agent buffers with `spareAgents` for the worker
  to refill, so a frame's agents may view a larger buffer (ADR 0003, amended).
- Roads: `[ax, ay, bx, by, class]` per active rendered segment, class 0 = street, 1 = main road,
  2 = alley, 3 = tree-lined street (ADR 0062), 4 = one-way street from a
  to b, 5 = one-way from b to a (only the sim picks 5; ADR 0066), 6 = pedestrian street, no cars (ADR 0068),
  7 = street with bike lanes (ADR 0070), 8 = main road with bus lanes (ADR 0077); curves emit multiple segments. Packed in road ID order, not indexed by road ID
  (ADR 0015, 0017). `roads` carries `mouths` too, `[at a, at b]` per segment: metres from that end's junction to where
  people cross, 0 unless a road wider than a main road meets there (ADR 0091). Use `RoadNetwork::mouth` in the sim,
  never a fixed junction radius. And `bays`, `[until, from, hands]` per segment: metres along it to where the turn lanes of its
  first end begin and those of its last (outside it if on another), `hands` bits 1 = left and 2 = right for cars coming to the last
  end, 4 and 8 for the first; 0 = none (ADR 0095).
- The river (ADR 0074): `land` carries `river`, `[n, x0, y0, …]` per ring of its edge with the river
  on the left (islands are rings of their own), and `edges`, the map's `[x0, y0, x1, y1]`, once after every `cityReset` and before `roads`; empty on a flat map. `roads` carries
  `bridges`, `[ax, ay, bx, by, class]` per bridge, bank to bank (`BRIDGE_STRIDE`). `roadPreview`
  carries `land`: `refusal` (0 none, 1 ends, 2 bends, 3 meets a road over the river, 4 off the map, 6 the railway),
  `cost` (the bridges' part of the price) and `bridges`. `newCity` takes `map` and `seed`, map
  0 = flat, 1 = river, 2 = wide river, 3 = delta, 4 = confluence, 5 = river bend, 6 = hills, 7 = coast,
  8 = bay, 9 = hilly coast, 10 = peninsula (`MapKind`, ADR 0080, 0100, 0101);
  `previewMap` answers `mapPreview` with the river they make; `rough` asks for a coarse picture in about half the time, while sliders move. It goes to a worker of its own
  (`web/src/map-preview.worker.ts`), open only with the New town page, so the town in play does not wait. In code, "water" is the supply of ADR 0052; say river, shore, land.
- The road from outside (ADR 0104): class 9 (`RoadClass::Outside`), which only the map lays; nobody removes, changes or pays for it
  and no lot faces it. Only `World::with_outside_road` adds it (the game, and command logs whose map line ends in `outside`); without it
  people appear in their homes, as in most tests. `roads` ends with what is seen of it past where its cars come and go, as more class 9
  segments that are no road of the sim. `land` carries `firstStreet`, `[ax, ay, bx, by]` from it towards the middle, empty without it, and `tails`,
  `[n, x0, y0, …]` per end that is only seen, round which the page plants woods; `mapPreview` carries `road`, `[x, y]` along it, empty if `rough`.
  An edit keeps its cars where they are (`world/outside/edits.rs`), so none vanish in the open.
  `inspect` of a car on it whose people do not live in town answers `outsider`: `errand` 1 = moving in, to `home`, 2 = leaving,
  3 = passing through, 4 = come to look at a town the road ends in, 5 = driving to a job in town, at `home`, 6 = home from it (ADR 0106; `commuters` in stats and on a building's card),
  7 = a truck with goods: `load` has its `leg`, 0 to 4, `maker` and `shop`, null = out of town. A shop's or industry's card carries `goods`.
  `Need` 15 = homes no road joins to it, 16 = shops and industry no truck has got to for long, which pay no job tax. What `outside/` generates is saved with the town, so changing it refuses none.
- The land's past (ADR 0113): `land` carries `old`: `lines`, `[kind, n, x0, y0, …]` per farm lane (0), field edge (1) and river crossing (2), and `fields`,
  `[x, y]` per corner, four to a field; `mapPreview` carries the lines as `old`, empty if `rough`. Only maps with the outside road have one; it is laid
  once from the seed and saved, so changing `past/` refuses no town but changes hashes of command logs with `outside`. `roadPreview` and `gridPreview` carry
  `saved`, the dollars it takes off `cost`. `BuildGrid` has `bend` (`bend` at the end of a `roadgrid` line), set with the guide-line snap. Crops and ruts give way to roads and zones on the page only.
- Railway (ADR 0118): `land` carries `rail`: `line`, `[x, y]` along the middle of both tracks from past one edge to past the other, and `bridges`,
  `[ax, ay, bx, by]` each; `mapPreview` carries the line as `rail`, empty if `rough`. `roads` carries `stations`, `[x, y, half, front_x, front_y, line_x, line_y, joined, town]` per station (`RAIL_STATION_STRIDE`),
  joined = 1 once a street leads to its door, town = 1 if the town built it. Frames carry `rail`: `trains`, `[train, carriage, x, y, heading, last, town]` per carriage
  (`TRAIN_STRIDE`), and `barriers`, `[x, y, heading, line, half_width, closed]` per level crossing (`LEVEL_CROSSING_STRIDE`). Road refusal 6 = the railway.
  Only maps with the outside road have one. The line is saved as it lies; trains, crossings and the station's door are derived, never saved, but for the tick from which trains come less often. Walkers
  from the station have no citizen, so a walking agent may have none.
- Ways in (ADR 0123): `newCity` and `previewMap` take `connections`, 0 = highway and railway, 1 = highway, 2 = railway (`outside highway` or `outside railway`
  in command logs, before `farms`). Land without room for a railway gets the highway. In the sim ask `has_way_in` whether people come from outside, `has_outside_road` only
  for the road itself: a railway-only town has no gates, class 9 roads or trucks, and `land.firstStreet` starts at its station.
- The town's trains (ADR 0120): `placeRailStation`/`previewRailStation` take a point near the line (`railstation x y` in command logs; town era); `railStationPreview` answers
  with the closed `outline` and `reason` (0 fits, 1 no railway near, 2 too near another or the map's edge, 3 a road, 4 the land, 5 another piece, 6 money). Clearance code -8 = a railway station.
  `inspectRailway` answers `railway`; `setUnits` at any station sets the town's trains, 0 to 3 for each of the state's. `citizen.busLine` is `BY_TRAIN` for a trip by train.
  Stations are numbered for good, 0 the state's. Trains follow from the clock and from the ticks in the saved `Service`: never move one by an edit.
- Agriculture (ADR 0114): new maps use `agriculture` (0–100, ninth custom setting), `outside farms N` in command logs. `fields` has `[state, fertility, protected, barn, home, crop, stage, seconds left, x0, y0, …, x3, y3]` per field. State 0 developed, 1 preparing, 2 ready, 3 working; `stage` follows the calendar (0 ploughed to 4 harvested, ADR 0115); building ids −1 if none. Roof 4 of a workshop is a barn. Zone tool 20 is agriculture (never painted); picks 0 work, 1 prepare, 2 protect, 3 retire (`farm <pick> x y …` in logs). Save 44 appends agriculture. Version 43 opens with its old fields but no working farms.
- Hills (ADR 0100): `land` and `mapPreview` carry `heights`, an `Int16Array` of centimetres per grid point, row by row over
  `edges`; empty without hills. `land` also carries `beyond`, the land past the map, which the sim makes in the same run (ADR 0103): `frames`,
  `[x0, y0, cell, cols, rows]` per grid (`BEYOND_STRIDE`), the widest first; `heights`, theirs one after the other in decimetres;
  and `water`, `[half, n, x0, y0, …]` per river that leaves the map (its middle, outwards), then per sea `[-1, n, …]` round it and `[-2, n, …]`
  for each of its two shores. A flat map has it too. In the sim ask `Land::height_anywhere`.
  `land` and `mapPreview` carry `streams`, `[n, x0, y0, half0, …]` per stream from its source down (ADR 0105): for looks only, no rule minds them.
  `land` carries `rocky`, a byte per point of `river` in its order, 0 = sand to 255 = rock (ADR 0107): not saved, and beaches lie on sand only.
  A save holds what the land is made from (`Source`: kind or settings, and seed) and a checksum, never heights, and makes it again. Any change to
  what `land/` generates therefore refuses every hilly town saved before it: re-bless `tests/land/pinned.txt` (`BLESS_LAND=1`) only on purpose, and say so. Everything is still sent and built flat: `web/src/drape.ts` lifts what is drawn, `liftAt` and `meetLand`
  (`web/src/relief.ts`) are for screen points and rays, and `userData = LEVEL` leaves an object alone. `Site` bit 2048 = a view.
- Bulldoze preview: `[x, y]` per centreline sample of the selected road, or a closed outline
  for a fire station, school, public space, plant, pump, tower, building or ruins (ADR 0045, 0052, 0053,
  0055, 0082); empty = no target. Stations, schools, public spaces, plants, lines, pumps and towers, buildings,
  then ruins win over roads.
  Bus stops, then crosswalks, win over all of these (ADRs 0069, 0088).
  Read-only. Road/lane IDs are never reused after deletion (ADR 0013). Lane counts include
  tombstone slots.
- Road class clicks (ADR 0050): `setRoadClass` gives the road nearest `[x, y]` in bulldoze
  reach a class in place, as drawing over it would (ADR 0048); command logs write it as
  `class x y main` (words `street`, `main`, `alley`, `treelined`, `oneway`, `pedestrian`, `bikelanes`, `buslanes`). `previewRoadClass` answers `roadClassPreview`: `segment` is `[x, y]` per
  centreline sample of the road that would change, empty = nothing would change (no road, or
  already that class), plus `from` (its class now), `cost` (null when empty), `affordable` and the echoed revision.
- Changing all roads of a class (ADR 0096): `previewRefit` takes the class they have and a layout, saved or not, and answers
  `refitPreview`: `roads`, `cost`, `affordable`, `reclass` (`[n, x0, y0, …]` per road that changes), `kept` (`[code, x, y]`
  per road that stays, codes as `clearance` below), `lost`, `cutOff` and `undoable`
  (false = more roads than the history holds). `refitRoads` adds the design's `name`, `replace` (the old
  one leaves the board) and what was seen, `cost` and `shown`; it answers `refitDone` with the class, or a fresh preview when either no
  longer holds. Command logs write `refit <from> <to>`; it is a step of the kind `class` makes. `designQuote.roads` counts them.
- Widening (ADR 0079): `roadClassPreview` and `roadPreview` may carry `clearance`: demolition
  count then `[n, x0, y0, …]` per building footprint, or the refusal code of a placed piece in the
  way (-1 power, -2 water, -3 fire station, -4 school, -5 public space, -6 a block too short for its junctions,
  ADR 0091, -7 a parking lot or garage) then the same per piece. `bulldozePreview` carries it for a road whose removal takes buildings (ADR 0086). New roads are
  refused the same way, and `World::sites` is the one list of pieces (ADR 0085). Lots exclude sidewalks; zone snapshots mask cells under roads
  and refresh on road edits too. Narrowing reveals the paint, not demolished buildings.
  `buildRoad`, `buildGrid`, `setRoadClass` and `deleteRoad` send an `id` and `shown`, the positive
  `clearance` (`lost` for grids) on screen. For a loss outside it, the worker makes no edit and sends
  `buildResult` with `retry: true`, followed by the fresh preview with revision `id`.
- One-way streets (ADR 0066): asking for the class a one-way road already has turns it round.
  `roadPreview` and `roadClassPreview` carry `cutOff` when a one-way or pedestrian draft would leave buildings
  without a way in or out by car: how many, then `[n, x0, y0, …]` per road they stand on. The
  upgrade preview's `segment` runs the way cars will go.
- Signals: `[x, y, heading, state]` per signalised approach (`SIGNAL_STRIDE`), state 0 = red,
  1 = green, 2 = protected-left green.
- Crosswalks (ADR 0088): `placeCrosswalk` and `previewCrosswalk` take a point (`crosswalk x y`
  in command logs). `crosswalkPreview` answers with a closed `[x, y]` outline, revision and reason
  (0 fits, 1 off road, 2 pedestrian street, 3 near junction/end, 4 bridge, 5 near crossing,
  6 near stop, 7 money, 8 past the map's edge). Frames carry `crosswalks`, `[x, y, heading, half_width, car_green, walk]`
  per stage of each crossing, in the middle of its stage (ADR 0094). Both lights can be red while vehicles or walkers clear. Road, grid, class, bulldoze and
  history previews include each lost crosswalk as a one-point footprint (`1, x, y`) in the
  `clearance` list (`lost` for grids). Count it in the total and `shown` guard like a building.
- Road drafts: `previewRoad` and `buildRoad` send raw `[x, y, snap]` points (start, a curve's
  control, end); snap bits 1 = angle, 2 = guide lines, 4 = length. For a continuous curve,
  bit 8 on the start means the remaining records are end and the previous sim-guided control;
  the sim derives the new control, or returns no points if refused (ADR 0046). The sim guides
  them (ADR 0038) and builds with the guided coordinates, so command logs record final positions.
  `previewRoad`, `buildRoad`, `previewGrid` and `buildGrid` carry an optional `reach`: ten
  screen pixels in ground metres at the cursor; guide lines, junctions and angle steps capture
  within it, never less than the sim's 6 m / 15 m / angle tolerance (absent = those). The worker
  appends it to the raw points as one trailing float for WASM (ADR 0038, amended).
  The preview answer has `points` (`[x, y]` per guided point), `guides` (`[x0, y0, x1, y1]` per
  guide line), `length`, `angle` (NaN = none), `angles` (`[x, y, rx, ry, dx, dy]` per junction
  the road joins: the point, then unit directions along the road measured from and the new
  road; the end's only when planned) and `stops`: `[x, y, join]` per sample of the road
  it would build, join -1 = interior curve sample (no marker), 0 = new end, 1 = existing node,
  2 = splits a road; empty = refused or not planned. One point previews where a road would
  start. Echoes the request revision so outdated previews can be discarded. Also carries `cost`
  (dollars the guided road would charge, null when nothing is planned) and `affordable`
  (false = the build would be refused for money; ADR 0036). Changes nothing. The request's
  `class` matters: roads the draft follows take that class when built, so a draft over roads
  of the same class plans nothing (ADR 0048). `reclass` lists those roads, `[n, x0, y0, …]`
  per road whose class would change (its centreline samples, as the Upgrade click preview);
  empty = none. The road tool names them in its hint and highlights them at the new width.
  `buildResult` carries the guided `end`, null if refused, and the guided `control` for a
  successful curve when the request sets `chain`.
- Grid drafts (ADR 0049): `previewGrid`/`buildGrid` send the first edge's two raw
  `[x, y, snap]` records, `cell` metres and an optional area `cursor` `[x, y]`; the sim guides
  the edge and rounds the area to whole blocks. `gridPreview` carries the road draft's
  `points`, `guides`, `length`, `angle`, `angles`, plus signed `cols`/`rows`, `roads`
  (`[ax, ay, a_join, bx, by, b_join]` per new leg, joins as `stops`), `dropped`
  (`[ax, ay, bx, by]` per left-out lattice edge), `clearance` (absent, or the placed pieces some
  were left out for, coded as a road's; ADR 0085), `lost` (absent, or the buildings it would demolish, as `clearance`), `cost` and `affordable`. One `buildGrid` is
  one all-or-nothing `BuildGrid` command (`roadgrid` in command logs); it answers `buildResult`
  with `end` null.
- Quarters (ADR 0108): `previewQuarter` and `layOut` take a `kind` (`QuarterKind`, 0 old town to 14 workshop quarter), an `outline`
  `[x0, y0, …]` per corner and a `seed`, another of which is another version. `quarterPreview` answers with `refusal` (0 none, 1 no outline,
  2 too small, 3 too large, 4 a later era, 5 no room, 6 not on a shore), `cost`, `affordable`, `length`, `roads` `[class, n, x0, y0, …]` per new road and
  `zones` `[x0, y0, x1, y1, zone]` per run of cells. `layOut` carries the `cost` on screen: it answers `quarterBuilt`, or, if the plan
  now costs something else, builds nothing and answers with a fresh preview, `retry` true. One `LayOut` command
  (`quarter <kind> <seed> x y …`, kinds as `QUARTERS` in `replay/mod.rs` in command logs) and one undo step for roads and zoning. Changing what
  `crates/sim/src/quarter/` plans changes what recorded commands build. A new kind is an entry in its `kinds/`, one in `web/src/ui/quarter-items.ts` and a sketch in `quarter-plans.ts`; its era goes in `unlocks.ts` too.
- Growth areas (ADR 0119): `growArea` takes what `previewQuarter` takes and marks the land for developers; `quarterPreview` carries `growth`, why it
  could not be one (refusal codes, 7 = no street leads there, 8 = meets another or too many), and it is answered as `layOut`. `growth` carries whole `areas` when one
  changes: `outline`, `roads` still to come, `done` of `blocks`, `wait` (0 none, 1 no demand, 2 empty lots, 3 pause) and `proposal`, null or what developers ask for
  (`reason` 0 homes, 1 shops, 2 industry, 3 offices, 4 streets; `strain` bits 1 power, 2 water, 4 school seats, 8 fire cover). `answerArea` sends `area`,
  `phase` (from the message; refused if it has changed) and `answer` 0 yes, 1 not now, 2 stop. Command logs write `grow <kind> <seed> x y …` and
  `answer <area> <phase> yes|later|drop`. A yes is one undo step. `letGrow` makes an area steady (ADR 0121): it builds what it would ask for while `strain` is 0 and `leavesReserve`
  holds, as no undo step; `steady` carries `today` and `yesterday`, blocks and cost, null for one that asks. `keepReserve` sets the dollars all steady areas leave the town, `reserve` in
  the message. Logs write `let-grow <area> steady|ask` and `reserve <dollars>`.
- Zones: one byte per zone cell, row-major, plus layout `[origin_x, origin_y, cell_size, cols,
  rows]`; byte 0 = none, 1/2 = residential low/high, 3/4 commercial, 5/6 industrial (ADR 0014),
  10 = offices (ADR 0075), 13 = homes, 16 = shops and 17 = industry of any size (ADR 0109, 0110), 18 and 19 = those homes and shops with
  mixed use allowed (ADR 0111; the brush sends 18, which turns 13 into 18, 16 into 19 and leaves the rest); 9 = flats over shops, buildings only; 7 and 8 are placed schools, never painted.
  2, 4, 6 and 11 (townhouses, ADR 0076) are no longer on the board. Buildings also have 14 = two to four homes in one, 15 = a walk-up; ask `Zone::keeps`
  whether a building may stay on a lot, never whether the two are equal.
  Sent whole when the zone grid's version changes.
- Zoning (ADR 0083): `sweepZone` zones all that a drag's `path` (`[x0, y0, …]`; one point = a click)
  passes over, as one `ZoneSweep` command (`zone block|side|lot|area <zone> x y …` in command logs).
  `previewZones` answers `zonePreview` from the same sim function: `outlines` `[n, x0, y0, …]` per thing
  picked, `changes` `[x0, y0, x1, y1, zone]` per run of cells with the zone they have now, `closing` and
  `gone` `[height, n, x0, y0, …]` per building that would empty or be demolished at once, and
  `roads` `[ax, ay, bx, by]` per alley it would cut. Read-only. Outlines and `changes` leave out ground under roads (ADR 0079).
  `zoneColors` follows `zones` or `lots`, what to colour as zoned: `lots`, a zone byte per lot in the order of
  `lots`, and `loose`, the `zones` cells to colour around them. Display only.
  `sweepZone` carries `gone`, the preview's list on screen; if other buildings would be demolished it zones
  nothing and answers `zoneRefused` with `demolished`, how many.
- Pollution: four bytes per pollution cell, row-major, `[air, ground, noise, land_value]`,
  0 = none (land value: worthless, 128 = clean land with nothing nearby, ADR 0060) to 255 = full, plus a layout like the zones'; cells are
  4×4 zone cells sharing the zone origin (ADR 0037). A parallel `mood` array has one byte per
  cell: 0 = nobody lives there, else 1 + residents' mean mood × 254 / 100 (ADR 0058). Sent
  whole when either changes, at most once a real second while running; start, edits and pause
  flush immediately.
- Homes growing denser (ADR 0109): `density` carries `lots`, `[level, n, x0, y0, …]` per lot zoned 13 or 18: what its place carries, 0 = houses,
  1 = two to four homes, 2 = townhouses and walk-ups, 3 = apartments; sent like `taxes`. A home's card carries `next`, the zone of what could
  replace it, and `hold`, why not yet (`Hold`, 0 = about to, 11 = builders are busy); shops, offices and industry have them too (ADR 0110); `closing` with `hold` 1 = it makes way. `demand.houses` is the part of
  `residential` only houses answer.
- Seasons and weather (ADR 0115): eight days make a year, two to a season, from spring on day 1 (`Season::of`, `SEASON_DAYS`). Frame stats carry `year`,
  0 to 4 from the start of spring, and `warm`, whether today fills the beaches: all the sim knows of it. Weather, snow, leaves, crops and fog are worked out on the page
  from the clock (`web/src/seasons/weather.ts`), never sent, saved or hashed; nothing in the sim may ask for them. `seasons/dress.ts` teaches every
  lit (`MeshLambertMaterial`) material the year the first time it is drawn: say how one takes it with `userData.season` on it or on a group (`Kind`), `bare` for water, people and smoke.
- Busy places (ADR 0112): `bustle` carries `lots`, `[level, n, x0, y0, …]` per zoned lot, 0 = quiet to 1, in steps of a twentieth; empty while no land is zoned
  for shops or for any size; sent like `taxes`. A shop's card carries `footfall`: `score`, `onFoot` and `driving` a day, `corner`, `stop`. Whatever moves an agent
  onto another road calls `World::note_passing`. Small shops may stand on land zoned 13.
- Lots: `[n, x0, y0, …]` per lot, its outline's point count then its points, sent whole when
  the lots version changes (ADR 0018). Block preview: `[x, y]` per outline sample of the block
  under the cursor, closed; empty = no block. Read-only.
- Buildings: `[zone, height, roof, front, era, n, x0, y0, …]` per active building in ID order, not
  indexed by ID. Height is metres; n is the counter-clockwise footprint point count, with no
  repeated closing point. Roof is a stable palette index (0–3 for industry, 0 otherwise; ADR 0019).
  Era is the city's era when it was built, kept for life: 0 = village, 1 = town (ADR 0059).
  Front is the footprint edge (point `front` to the next) facing the lot's road, derived on
  write, not stored or hashed (ADR 0027).
  Zone is the building's original use; 7 = primary school, 8 = high school are placed
  schools (ADR 0055), which the page draws from `schools` instead. The worker sends a parallel `ids: Uint32Array`, one
  stable building ID per packed record in the same message (ADR 0029), and parallel `looks: Int8Array`
  (-1 run-down, 0 ordinary or not a home, 1 well kept, ADR 0087). `paintOnly` sends just `looks`,
  ordered as in this city's last full snapshot. The card gets `condition` (0 ordinary, 1 well kept,
  2–6 run-down after no power, no water, dirty air, noise or unhappy residents respectively, null
  for non-homes). Sent whole on buildings version changes,
  including growth, closure removals (ADR 0023)
  and removals from paused road edits. Growth snapshots are capped at four
  per real second; start, edits and pause flush immediately.
- Construction (ADR 0117): full `buildings` snapshots carry `sites`, `[id, from, until]` in ticks per building under construction. They are in `data` like the rest;
  the page takes them out and draws how far they are from `stats.tick` (`web/src/building-kit/sites.ts`). A `building` answer carries `works`, `done` in percent and
  `minutesLeft`, null once open. In the sim ask `building_open` whether people can live, work or shop there. `World::empty` builds at once; `with_construction`, the game and logs with `outside` do not.
  `parking` leaves sites out of `lots`.
- Power (ADR 0041, 0042, 0073): plants `[kind, x, y, half_size, front_x, front_y, terminal_x,
  terminal_y, output, grid, charge]` per plant (`PLANT_STRIDE`), kind 0 = coal, 1 = solar, 2 = wind,
  3 = gas, 4 = geothermal, 5 = nuclear, 6 = battery; output is what it gives now, below 0 for a battery that
  charges, and charge is how full a battery is, 0 to 1;
  the square footprint is turned to face the unit front (toward its road for coal, gas, nuclear and batteries, which must stand at one), and lines
  join at the terminal; lines `[ax, ay, bx, by]` per line; buildings
  `[x, y, height, grid, powered, n, x0, y0, …]` per standing building, grid -1 = none, ending
  in its lot outline (n = 0 for schools). Grid numbers are stable within one message only. Sent whole when plants, lines, grids
  or who is powered change; growth is capped like buildings. Plant preview: closed `[x, y]`
  footprint where the plant would stand (coal snapped beside a road) plus `ok`. Line preview: `ends` `[ax, ay, a_join, bx, by, b_join]`, join 1 = meets a line,
  plant or road; empty = refused for its place; plus `length`, `cost` and `affordable` (lines cost
  by the metre, ADR 0073; WASM appends the three to `ends`; `Sim.line_rates` prices them). `buildLine` carries an `id` and answers `lineBuilt` with
  the `end` the next line starts from, null = refused, for its price if `affordable` is false. Bulldoze order is as
  in the preview above. Placing
  a plant or line is refused when the city cannot pay (ADR 0052, 0073). Frames carry `power` stats;
  `reserve` is what batteries could give each hour until morning, `lasts` the minutes until the first
  run out, `batteriesShort` whether batteries, not plants, are missing,
  `batteriesCharging` whether nothing is: those that stand only have to charge (`Need` 12 and 13).
- Water (ADR 0052): networks follow roads, derived with power's road grids, no pipe tool.
  `placeWater`/`previewWater` take `kind` 0 = pump, 1 = tower and a point; the piece snaps
  beside the nearest road facing it, refused off roads, over other pieces or when unaffordable.
  `water` sends pieces `[kind, x, y, half_size, front_x, front_y, output, level, network]` per
  pump or tower (`WATER_PIECE_STRIDE`; output 0 for towers, level 0 for pumps) and buildings
  `[x, y, height, network, watered, n, x0, y0, …]` per standing dense building, network -1 = none,
  ending in its lot outline, stable within one message only. Sent whole when pieces, networks, tower
  levels or who has water change; growth is capped like buildings. Water preview answers
  `waterPreview` with a closed `[x, y]` footprint plus `ok`, like the plant preview. Frames
  carry `water` stats: `supply`, `used`, `demand`, `stored`, `capacity`, `dry`, `waiting`.
- Fire (ADR 0053): `fire` carries stations `[x, y, half_size, front_x, front_y]`
  (`STATION_STRIDE`), a square turned to face its road like coal; fires `[x, y, height, truck]`
  per burning building (`FIRE_STRIDE`), oldest first, truck 1 = one is on the way; ruins
  `[n, x0, y0, …]` per ruined lot like lots; `coverRoads` `[ax, ay, bx, by]` per rendered
  segment of a road a station reaches; `coverBuildings` `[x, y]` per covered building. Sent
  whole when stations, fires, ruins, the setting, roads, lots or buildings change; growth is
  capped like buildings. Station preview: closed `[x, y]` footprint plus `ok`. `setFires`
  turns the city's fires on or off (`fires on|off` in command logs; `station x y` places one).
  Frames carry `stats.fire` (`FireStats`). Flames, smoke and rubble are display only.
- Schools (ADR 0055): `placeSchool`/`previewSchool` take `kind` 0 = primary, 1 = high and a
  point; the school snaps beside the nearest road facing it, refused off roads, over roads
  and other pieces or when unaffordable (`school x y primary|high` in command logs).
  `schools` sends `[kind, x, y, half_size, front_x, front_y]` per school (`SCHOOL_STRIDE`),
  whole when one is placed or removed. `schoolPreview` answers with a closed `[x, y]` site
  plus `ok`, like the station preview. Seats, enrolment and graduating are sim-owned, saved
  and hashed (save version 12), and surfaced through the Schools data view, the school
  inspector card, citizen schooling lines and the population panel's education rows. An enrolled
  child walks to school between 7:30 and 8:00 (or gets a lift from a household adult with a car
  when past walking reach: `Activity::SchoolRun`), stays until about 14:30 and goes home, some by
  way of a shop or a park: citizen `activity` 3 = school, 5 = out of work for a break (ADR 0081). `Sim.prices` lists `[cost, upkeep]`
  for pump, tower, fire station, primary school, high school, bus stop (upkeep: a new line's buses), then
  every plant by kind; `Sim.plant_facts` lists what each plant gives in the same order.
  `Sim.utility_facts` adds `[inland pump output, river pump output, tower capacity, battery night hours]`
  to the worker’s `cityReset` prices (both pump outputs on clean ground). `inspectPlant` selects
  the plant or battery under a point and answers `plant`, as `inspectStation` does. `Sim.school_seats` lists the seats a new
  primary and high school open with (ADR 0055).
- Public spaces (ADR 0082): `placePark`/`previewPark` take `kind` (0 pocket park, 1 park, 2 plaza,
  3 playground, 4 beach) and a point; command logs use `park x y pocket|park|plaza|playground|beach`. A beach lies
  on the seashore nearest the point, with a road within 60 m (ADR 0101). `parks`
  sends `[kind, x, y, half_size, front_x, front_y]` and parallel stable building `ids` on edits.
  Like schools they have a service building (zone 12, never painted), drawn from `parks` instead;
  `parkPreview` carries a closed site and refusal `reason`. `Sim.park_facts` gives cost, upkeep,
  opening and closing hours and nominal capacity per kind. `Site` bit 1024 = nearby public space.
  `visitors` sends `people`, `[building, citizen, figure, child]` per person at one (`VISITOR_STRIDE`), figure being
  the agent they are drawn as, on change and at most once a real second; the places they take there are the page's.
- Buses (ADR 0069, 0078): `placeStop`/`previewStop` take `line` (null = new) and a point;
  `via: true` adds a pass-through point instead (`stop x y line` or `via x y line` in logs).
  New lines start with `stop x y line loop` and serve each stop once per round. Older lines
  keep out-and-back service even when extended, except while they have vias. `BusLine.looping`
  reports the effective mode. At an existing stop take up its line, or finish if it's the first on the line in hand.
  `stopPlaced` answers with the line (null = refused) and `finished`. `stopPreview` carries a
  closed `[x, y]` outline, `ok`, `affordable`, `joins`, `closes`, `unreachable` and `way`:
  `[x, y]` samples of the proposed round, new leg from `start` to `end` (exclusive) in floats; `walk`,
  the way on foot from the kerb to a platform, and `uncrossed` if no crossing is near one (ADR 0094).
  `transit` sends `stops`, `[x, y, front_x, front_y, line]` per stop (`BUS_STOP_STRIDE`) at
  its kerb, `vias`, `[line, x, y]` per via, and `routes`, `[line, n, x0, y0, …]` per round
  (including drafts with only one stop), whole when stops, vias, lines or roads change.
  `inspectStop`, or `inspect` of a bus, answers `line` (`BusLine`); `setUnits` at one of its
  stops sets its buses. `citizen` carries `bus` (0 none, 1 walking to the stop, 2 waiting,
  3 aboard) and `busLine`. Routes, halts and who is bound for a stop are derived, never saved.
- Council (ADR 0098): `enact` (with `until`, the `termDay` on screen, or it is refused) sets a policy (`Policy`: 0 bus fares, 1 parking fees, 2 required parking,
  3 home taxes, 4 shop and office taxes, 5 industry taxes, 1 = normal; ADR 0122) to a level 0 to 2
  (`enact fares|parking-fees|required-parking|home-taxes|trade-taxes|industry-taxes <level>` in command logs); refused while its last decision stands, with none left this
  session, or before its era. `council` answers with what is left, days, today's facts and `policies` (`level` null = a mix from
  before), when it changes, at most once a real second, at once on start, edits and pause. `World::empty` starts at the $8 fare,
  generated streets free. `SetParkingPolicy` sets parking by hand for command logs and tests only.
  `BusLine` carries `fare`, `fares` (dollars each) and `fareIncome`, stats carry `fares` (both estimates from
  yesterday's riders; riders pay on boarding), `citizen` carries `pricedOut`.
- Districts (ADR 0099): `drawDistrict` and `previewDistrict` take a drag's `path` as zoning does, always whole blocks, and `erase`
  (`district add|erase x y …` in command logs). `districtPreview` answers with `refusal` (0 none, 1 nothing there, 2 a decision holds its
  borders, 3 too many), `district`, `isNew` and `outlines` `[n, x0, y0, …]` per block. `districts` carries `cells`, a district byte per zone
  cell (0 = none), the zones' `layout`, `streets` `[ax, ay, bx, by, calm]` per segment of the streets inside, and `names` with where to
  write them; sent when a district or the roads change. `enactIn` decides one `DistrictPolicy` (0 calm streets) for a district, with
  `until` as `enact` and `version`, the `districtsVersion` on screen (`enact-in 1 calm-streets 1` in command logs); `council.districts` has each one's facts. Ask `roads.is_calm`, never the class, for a road's speed.
- Parking (ADR 0097): on reset or layout change, `parking` carries `garages`,
  `[kind, x, y, half_size, front_x, front_y, stalls, id]` per public lot (0) or garage (1);
  `curbs`, `[ax, ay, bx, by, lane, stalls]` per straight piece of kerb (`CURB_STRIDE`); and
  `lots`, `[stalls, buildingId, zone, x, y, front_x, front_y, width, n, x0, y0, …]`.
  Missing sections keep their layout. Occupancy is `garageUse`, `curbUse` and `lotUse` by garage, lane
  and building ID, `pressure` by road ID, and `curbCars` is `[x, y, heading, seed]` per car at the kerb
  (`CURB_CAR_STRIDE`). Kerb stalls come from `parking::curbs::stretches`, for
  both the count and the cars, clear of junctions, crosswalks and that side's bus stops. `buildings` carries a
  parallel `stalls: Uint8Array`, fixed when built, so gardens leave room for the driveway. Where driveways and garage
  doors go is `web/src/parking-driveways.ts`, display only.
- Busy sidewalks (ADR 0096): `sidewalks` carries `segments`, `[ax, ay, bx, by, class, road, left, right]` per
  rendered segment of each road with people on its sidewalks (`SIDEWALK_STRIDE`, `CROWD_STRIDE`): how much slower they
  walk for the crowd, 0 = not at all to 1 = the slowest, -1 = nobody there. Sent with `traffic`. Read-only, not saved.
- Data overlays (ADR 0057): `traffic` carries `segments`, `[ax, ay, bx, by, class, road, jam]`
  per rendered segment of each road with a car on it (`TRAFFIC_STRIDE`), road = stable road ID,
  jam 0 = flowing at the limit to 1 = lanes full of stopped cars; sent at most once a real
  second while running, at once on start, edits and pause. `services` carries `lots`,
  `[gaps, n, x0, y0, …]` per standing building: `Gap` bits 1 = no power, 2 = no water (dense),
  4 = no fire cover (only while fires are on past the threshold), then its lot outline; sent
  whole when power, water, fire, lots, buildings or that rule change, capped like buildings.
  `taxes` carries `lots`, `[level, n, x0, y0, …]` per standing building (ADR 0060): what each
  adult or filled job pays, 0 = least to 1 = most, -1 = nobody pays; sent whole when it
  changes, at most once a real second, at once on start, edits and pause.
  Read-only, not hashed. The page eases traffic colours per road ID; display only.
- Undo and redo (ADR 0051): the sim keeps the history and saves it with the city. `undo` and
  `redo` answer `historyResult` (`ok` false = refused); command logs write them as `undo` and
  `redo`, and continuous curves after the first as `curve … chain`. Frames carry `history`: the
  step kinds undo and redo would take (null = none), `undoRefund`, `redoCost` and
  `redoAffordable`. `previewHistory` answers `historyPreview`: `remove` and `restore`,
  `[n, x0, y0, …]` per road centreline, closed plant/pump/tower/station/school/public space outline or line's two
  ends, plus `ok` and `clearance` as for road previews; read-only, echoing the revision.
  A `sweepZone` that changed something is a step too (kinds `zone`, `unzone`), and a placed piece's step holds
  the zoning it took: the preview's `zones` is
  `[x0, y0, x1, y1, zone]` per run of cells that would change, with the zone it would get, and
  `closing` `[height, n, x0, y0, …]` per building that would empty and close.
  `undo`/`redo` send `shown`, the `clearance` list on show; the worker replies `historyPreview`
  with `keyId` instead of demolishing a building outside it (ADR 0051).
- Citizen inspection: `inspect` names a car or walker by its agent snapshot index; the worker maps it once
  to a citizen and answers `citizen` for that one citizen only, at once and after every frame
  and edit while selected (ADR 0022). Read-only, not hashed; names are derived from the seed and
  IDs, never stored or drawn from a gameplay RNG. Places are absent once their building is gone.
  The answer carries `age` (years; a child until 18), `child` (lives at home), `grewUp` (an
  adult who came of age in town) and `wantsHome` (still with their family, looking for a home
  of their own; ADR 0054), `mood` (0 to 100), `complaints` (codes 0 no power, 1 no water, 2 no
  fire station nearby, 3 dirty air, 4 noise, 5 no job, 6 long commute, 7 high taxes) and `commute` (clock
  minutes of the last trip to work, 0 = none; ADR 0058). `quickerThan` is the way they
  reckoned to beat by going as they do (1 walking, 2 cycling, 3 driving); 0 = nothing to say, as
  once off the bus (ADR 0072).
- Inspector cards (ADR 0061): `building` answers carry `people` (up to five full `citizen`
  records: residents, or assigned workers) and `ground` (`[x, y]` per outline point of its lot or
  a school's site); `citizen` answers carry `trip` (`done` 0 to 1, `minutesLeft` on a clear road;
  null when not under way). `inspectCitizen` selects a citizen by ID, as `inspect` does by car.
- Service budgets (ADR 0056): `setUnits` gives the fire station or school at `[x, y]` 1 to 6
  units, trucks or classes (`budget x y units` in command logs; not an undo step).
  `inspectStation` selects the station whose site holds a point and answers `station` as
  `inspectBuilding` answers `building`, null once gone. Both carry `budget` (`units`, `min`,
  `max`, `upkeep`, `unitUpkeep`, `jobs`; null for a building that is not a school).
- Town name and problem signs (ADR 0061): `townName` arrives with every `cityReset` and after
  `renameTown`; the name is saved after the world, never hashed, never a `Command`. `advice`
  lists what the city lacks, most pressing first: `{ need, count, here, at }` per sign (`Need`
  codes, `at` null without a place), sent when it changes, at most once a real second, at once on
  start, edits and pause. Read-only; the page only words it (`web/src/ui/signs.ts`).
- Requests (ADR 0116): `requests` carries `open`, per request `id`, `ask` (0 park, 1 primary school, 2 high school), `park` (kind that suits), `count` without it,
  `helped` at `at` (null = no room near them) and `full` (a full school that could take on classes), and `news`, `building`, `ask`, `asked` and `been` per piece
  built on request two to three days ago; sent with `advice`. A park is a wish, two at most; a school a shortage, which replaces its sign (`Need` 5 and 6 are never sent).
  `previewRequest` answers `requestHelp` for any spot: `helped`, `takes` (buildings), `homes` `[reached, n, x0, y0, …]`, `outline` and `reason` as
  `parkPreview`. Building goes through `placePark` and `placeSchool`; `notNow` turns one down (`not-now id` in command logs). A building's card carries `asked`, `[asked, been]`.
- Demand: frame stats carry `demand` in people for `residential`, `commercial`, `industrial` and
  `offices` (0 in a village; ADR 0075).
- Population: frame stats carry `population` (children included) and `children`;
  `unemployed` and its percentage count adults only (ADR 0054). `happiness` carries the
  residents' mean mood and a count per complaint code (ADR 0058).
- Eras (ADR 0059): frame stats carry `era` (0 = village, 1 = town) and `townPopulation`. A
  village refuses main roads, dense zones and nuclear plants, and its previews plan nothing for them; roads
  are drawn as dirt until the town era, and cost half to build and keep until then. `map`
  command logs replay as a village, `grid` as a town. `?test` on the dev server sends `init` with
  `test`: the `UnlockAll` command (`unlock` in command logs) makes the city a town with $100
  million, under its own key in browser storage.
- Building inspection: `inspectBuilding` selects a stable building ID from the geometry message's
  parallel `ids` array. Replaces citizen inspection and vice versa. The worker answers `building`
  at once and after every frame/edit while selected, echoing the selection counter; null after
  demolition. Capacity and occupancy are sim-owned residency/employment counts, not attendance. `watered`
  is false for a dry dense building (ADR 0052).
  `taxCents`, `payers` and, for homes, `land` with its `Site` bits explain its taxes (ADR 0060).
  Read-only, not hashed (ADR 0029).
- Riverside (ADR 0074): `Site` bit 512 = the river is close by, 4096 = the sea is instead (ADR 0101). `waterPreview` carries `output`, what a
  pump there would give (0 for a tower or away from roads).
- Shared cities: a `.city` file is the ADR 0033 save bytes unchanged; a link is `#city=` plus
  base64url(raw deflate(save bytes)) in the URL fragment, refused above 1,000,000 characters
  (`web/src/city-share.ts`, ADR 0035). Opening one replaces the local city as an independent copy.
- Money: the sim owns the balance, build costs, taxes, a flat grant and upkeep (ADR 0036);
  frames carry `balance`, `taxes` (`homeTaxes` plus `jobTaxes`, derived and never saved; ADR 0060), `grant`, `upkeep` (roads) `running` (by population, ADR 0122) and `utilities` (plants, pumps
  and towers; ADR 0052), in dollars and rates per clock hour. A fresh game city is an
  empty map (`World::empty`); the generated grid is for tests and benchmarks.
- Command logs: versioned text owned by `sim::replay` (ADR 0034); the third line is `river` (empty
  map with a river), `wide-river`, `delta`, `confluence`, `river-bend` (ADR 0080), `hills` (ADR 0100), `coast`, `bay`, `hilly-coast`,
  `peninsula` (ADR 0101), `map` (empty and flat)
  or `grid` (generated streets); fixtures live in
  `crates/sim/tests/replays/*.cmdlog`; together they must use every command kind and option
  (`tests/replay/coverage.rs`), so a new command needs a fixture line. Refresh `expect` lines only for intended gameplay changes
  with `BLESS_REPLAYS=1 cargo test -p sim --test replay`, never `--release`: optimised builds
  round `sin` and `cos` differently, so a hash only holds within one kind of build.
Change both sides (Rust writer, `protocol.ts` doc, `renderer.ts` reader) together.

## Shared build queue (Mac)
- At most two helpers building at once. No hand-set core limits. With `COORD_TEAM`, Cargo compiler
  and native runner calls and npm builds/tests share six low-priority cores across copies.
  `scripts/check.sh` takes all six in FIFO order. `scripts/queue status` shows jobs and waits.
  Owner shells bypass it. Force either way with `SIM_QUEUE=on` or `SIM_QUEUE=off`.
- Prefer `scripts/queue run timeout 600 cargo test …` for long jobs (also raw binaries, wasm-pack
  or npx), `scripts/queue check timeout 1800 scripts/check.sh` for a check. Put timeout inside:
  an outer timeout counts the wait. Don't wrap dev servers; only their wasm build queues.
  Bare Cargo queues individual compilers and runners, not Cargo itself; avoid concurrent commands
  in one worktree (they can bypass a wait there to release Cargo's target lock).

## Leave nothing running
- A session stops what it started before it reports: dev servers, browsers, tests, benchmarks and the
  scratch worktrees they ran in. Put a `timeout` on anything that could hang.
- `scripts/stop-leftovers.sh <dir>` stops every process working in a worktree or scratch copy (`--list`
  only names them). Run it before `git worktree remove`; a deleted folder does not stop its processes.
  Never run it on the repo root, where the owner's own dev server lives.
- Whoever started a helper session closes it once its work is merged.

## GitHub and merging
- A change a player would notice adds a file to `changes/` with it (`changes/README.md`), starting `Breaking:` if it raises the oldest
  save that opens. Never edit `CHANGELOG.md` or the version by hand: the release each Friday does (`docs/RELEASING.md`).
- GitHub only stores pushes. Do not open pull requests or add GitHub Actions; merge
  branches into `main` locally, then push `main`.
- All testing happens locally: `scripts/check.sh` must pass once on exactly what is pushed. Merge `main` into
  the branch and check there; if `main` has not moved, the merge has the same files and needs no second run.

## Checks before finishing a change
- Everything serialised in `World`, `Stats` included, is save layout, and postcard stores no field
  names. Mark new fields `#[serde(skip)]` or bump `SAVE_VERSION` with a migration. `tests/save/v38.city` to `v52.city`
  are real saves of the versions that open and must keep opening; add one from the outgoing build with each version bump, and never re-bless them.
  Versions before 38 are refused (ADR 0103, 0104, 0106).
- `scripts/check.sh` (4 to 5 minutes), once before each push (there is no CI, so nothing else catches a failure). Use the
  tests for what you touched while working. A push that only changes Markdown can skip it; the pre-commit hook still
  runs gitleaks. It covers: gitleaks over full history, the 500-line file limit, rustfmt, clippy `-D warnings` (host + wasm32), `cargo test -p sim`,
  WASM worker and frontend geometry tests (Node 24+), Biome lint/format, `tsc`, production build.
  `scripts/check.sh --fix` applies formatting and safe fixes first.
- **Look at it.** Any change that can alter what is on screen (`web/`, or a sim change to what a
  snapshot draws) needs a visual check in the running game, by whoever writes it.
  Tests passing is not a visual check, and neither is reading the diff.
  - Run `npm run dev -- --port <free port> --strictPort` in `web/` and drive headless Chrome
    (`playwright-core`, `channel: 'chrome'`, installed outside the repo) at `/?test`, which has
    everything unlocked. A new browser context leaves the player's saves alone.
  - Look at a busy town as well as an empty map: open one with `/?test#city=…` (the save bytes,
    raw deflate, base64url). Aim with `renderer.controls.setLookAt(x, height, -y + back, x, 0, -y)`
    on `window`; the page draws the sim's `y` as `-z`.
  - Open the screenshots once they are written (not in the same batch of calls) and study them, close up and from above. Cover the awkward cases for the
    change: bends, sharp angles, mixed road classes, day and night, before and after an upgrade.
  - Say in the report what was looked at and what was wrong. If no browser could run, say the
    visual check was not done.
  - Stop every server and browser you started. Leave the user's running.
- The repo is public. `.githooks/pre-commit` runs gitleaks on staged changes; enable it per clone
  with `git config core.hooksPath .githooks`. Never bypass it with `--no-verify`.
- `clippy.toml` bans `HashMap`/`HashSet` and `Instant::now`/`SystemTime::now` to protect
  determinism. Use `BTreeMap`/`BTreeSet` or `Vec` storage; only `#[allow]` with a comment where
  state is unaffected (benches).
- For perf-sensitive sim changes, rerun `traffic_bench` and compare ms/tick, at the default size
  (ADR 0011) and with `--scale la` (ADR 0012).

## Licensing
Only MIT / Apache-2.0 / BSD / ISC dependencies. Fonts may also be under the SIL Open Font License
(OFL): keep the licence file beside the font, as in `web/src/ui/fonts/`. GPL/AGPL projects
(Egregoria, Citybound, movsim) are reading material only; do not copy code from them.
