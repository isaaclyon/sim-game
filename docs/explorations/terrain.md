# Terrain, rivers and lakes in the build area

An exploration for the owner to decide from. Nothing here is built for real. "Measured" means I ran
it, "read" means I found it in the code, and "guess" means neither.

## Recommendation

**Build a gentle height field, and ship the river first.** The map stores one height every 16 m.
The first slice uses it only for a river, a lake and flat land. Hills come later in the same data,
so nothing is redone. Roads lie on the ground, bridges cross water, buildings stand on level bases.
No cuttings, no tunnels, no digging.

The river gives most of the play for the least work. Hills look good at once, but they need three or
four rules before they change what a player builds.

This moves terrain up. ROADMAP says "the map is flat until much later" and keeps terrain in the
parking lot, so starting it is a roadmap change.

![The mock bridge](terrain/bridge.jpg)
![Houses on a slope](terrain/hillside.jpg)

![The whole town](terrain/over.jpg)

More in `/tmp/shot/terrain/`: far, low sun, night, zone tint and road tool on a hill.

**Names.** ADR 0052 owns "water": supply, pumps, towers. Call the new things **river**, **lake**,
**shore** and **bridge**, and the whole thing the **land** (`Land` in the sim).

## What it does to play

Ranked by play gained for the work.

| # | Decision for the player | What it touches | Work |
|---|---|---|---|
| 1 | **Where to cross.** A bridge costs several times a street, so towns get few, and they jam | Budget: a price per metre over the river in `plan_cost`. Routing, buses and bikes need no change: a bridge is a road, and few of them is the whole effect | Small |
| 2 | **Who gets the riverside.** Homes and shops near a shore are worth more | Land value: one more `boost` in `pollution/mod.rs`. Home taxes follow it (ADR 0060). Boosts share one ceiling, so others must shrink a little | Small |
| 3 | **Clean river or factory river.** Industry on the bank dirties the river downstream and spoils pumps and riverside value there | Pollution: a value per stretch of river, carried one way. Pumps already lose output on dirty ground | Medium |
| 4 | **Pumps by the river give more**, so waterworks want the same bank as homes | Pumps: a factor on output. Old maps keep today's output | Small |
| 5 | **Flat land or a view.** Hills cost more to build on, are slower to climb, and are worth more | Budget, land value, lane speed, bikes, walking | Medium |
| 6 | **Wind turbines on hilltops** | Wind: output times height. One line, but only matters once hills exist | Small |

Adds little, so leave out: **floods** (a loss the player cannot plan against, and sandbox has no
failure), **ferries and boats** (a second transport system), **soil and farming** (no farms yet),
**bus routes avoiding slopes** (nobody would notice).

## Where the map comes from

- **Seeded generation, in the sim.** New city offers a few named kinds, such as River, Lakes, Hills
  and Flat, each with a picture and a "another one" button. Players cannot fix a bad map, so the
  generator must promise a wide flat bank near the middle.
- **Hand-made maps** can come later in the same format. **Editing tools** come last, if ever: they
  need undo, and they move ground under a standing town.
- **Today's scenery.** The river and lake in `scenery/land.ts` are drawings you can build over. On new
  maps the sim's land replaces them. Woods and fields stay decoration.
- **Old saves and links** load as Flat, with today's drawn river, and play the same. This needs save
  version 20: the land goes at the end of the payload, as buses and bikes did, and older versions get
  none. Flat land adds nothing to the state hash, so existing replays keep their `expect` lines.
- **Save the heights, not the seed.** Then improving the generator never changes an existing city.
  Command logs get a new third line, such as `land river 5`, next to `map` and `grid`. The generator
  must avoid `sin` and `cos`, which round differently between builds.

## The options

| | (a) Flat, with rivers | (b) Gentle heights (recommended) | (c) Full slopes, cuttings, tunnels |
|---|---|---|---|
| Play | Rows 1 to 4 above | All six rows | Adds road engineering, little town planning |
| Sim | Refuse or price things over a river; clip lots | Plus a price and speed per road from its slope | Roads get their own heights; crossings may not meet; lots get retaining walls |
| Drawing | Banks and bridges | Everything stands on heights: the prototype does this | New ground mesh at every road edit |
| Risk | Low | Medium, mostly drawing | High: rewrites snapping, junctions and lots |
| Size (guess) | 1 | 2 | 6 or more |

### What in the sim assumes a flat plane

Under (b) the sim keeps thinking in x and y. Height is something it looks up. That keeps most files
untouched.

| Part | Files | Change under (b) |
|---|---|---|
| Roads, curves | `road/mod.rs`, `geometry.rs` | None to shapes. `lane_len` stays the flat length: at 12% slope it is under 1% short |
| Driving speed, routes | `road/mod.rs`, `path/mod.rs` | Small. `lane_speed` is already per direction, so uphill and downhill can differ. `add_shape`, `set_class` and `split_road` must set it from the slope |
| Building roads | `snap/mod.rs`, `world/roads.rs`, `world/money.rs` | Medium. After `plan`: refuse too steep, refuse a bend, junction or road end over the river, price the bridge |
| Guides, grid tool | `guide.rs`, `world/grid` | Small. Guides stay flat. The grid drops legs that fail, as it already does |
| Joining, splitting | `road/join.rs`, `snap/exact.rs` | Small. Undo must rebuild a bridge exactly |
| Junctions | `junction/*` | None, if junctions are refused on bridges and steep ground |
| Zones, lots | `zone.rs`, `block/lots.rs`, `block/alleys.rs` | Medium. Cells in the river cannot be painted. `land()` also cuts away the river outline, or a block between two bridges grows lots in it. Alleys must not cross |
| Buildings | `building/*` | None. The level base is drawn, never stored |
| Plants, pumps, stations, schools, stops | `world/power`, `water`, `fire`, `school`, `transit` | Small. One shared check in `spot_fits`. Power lines may cross |
| Walking, bikes | `world/walking.rs`, `world/cycling.rs` | Small. Slower uphill, and hills shorten how far people ride |
| Hash, saves | `world/persist`, state hash | Small. Hash the land once; it never changes |

Under (c), the "none" rows all become large.

## How it draws

The prototype runs behind `?test&terrain`. It lifts everything already drawn from one height
texture, in one new file (`terrain-spike.ts`) and small hooks elsewhere.

- **Ground** is a mesh on the height points. It now writes depth, so hills hide what is behind them.
- **Flat layers** (yards, roads, paint, zone tint, haze, previews) are cut into pieces no longer than
  16 m and lifted in the shader. They still write no depth and keep today's draw order. The ground is
  pushed back slightly so they never sink into it. The new junctions and crossings needed no change.
- **Cars, people, trees and lamps** are lifted by the height under them. Cars do not tilt yet.
- **Buildings** stand at the highest ground under them, with walls carried down to the lowest.
- **Shadows** work, using the same lift. **Picking** walks the ray along the ground; the road tool
  previewed correctly on a hill.

What looked wrong:

- Doors on the low side hang above the ground, up to about a storey on the steepest lots. They need
  steps, or houses that face uphill.
- Banks zigzag at 16 m. They need a smooth outline, which the sim needs for lots anyway.
- Bridge ends are blunt, and the low deck leaves no room for boats.
- The camera does not follow the ground when panned (read, not tried).
- Not checked: tall coal plants and stations on slopes, warning badges (they stay at height 0), rising
  buildings, and a lost graphics context.

## What it costs

Measured on this machine (Apple M5), headless Chrome at 1400 × 850, a town of 19,751 people on an 8 km
map, the same city with and without the land. Each frame waits for the graphics card to finish.

| | Flat today | Prototype |
|---|---|---|
| Frame, eight views | 3.2 to 4.9 ms | 6.3 to 8.9 ms |
| Triangles drawn | 1.5 to 2.6 million | 7.0 to 8.1 million |
| Scenery buffers | 21 MB | 142 MB |
| Page memory (JS heap) | 70 to 130 MB | about 740 to 790 MB |
| Making the map in the sim | none | 7 ms, once |
| 1 million height lookups | none | 2.4 ms |
| Save size | 3.97 MB | 0.25 MB more, or 0.12 MB compressed |

- **The extra drawing is mostly waste.** Of about 5.5 million extra triangles, 2.2 million are farm
  fields cut far too fine, 2.1 million are
  the haze layer over the whole map (drawn twice), and 1.2 million are
  distant ground at full detail. Drawing in tiles, coarser far away, should win most of it back
  (guess: under 1.5 ms extra). The memory figure is also from my crude cutting code.
- **Ticks should not get slower.** Slope is worked out when a road is built and stored as its speed.
  The prototype sim knows nothing of the land, so this is reasoning, not a measurement. The town
  above runs at 0.095 ms a tick today.
- **Share links are the real squeeze.** The land adds about 155,000 characters to a link, and the
  limit is 1,000,000. `cross.city` is already at about 993,000 and would no longer fit. The
  19,751-person town does not fit even without land. Heights every 32 m would need about a quarter.

## Slices, each playable

1. **A river to build beside.** New city offers River or Flat. Roads over the river become bridges at
   a bridge price; the preview shows it. Zones, lots and pieces keep off the river. Save version 20.
   *The player chooses where to cross.* Needs an ADR for the land format.
2. **The riverside is worth something.** Shore land value, and better pumps by the river.
   *The player chooses who gets the bank.*
3. **Hills.** Heights switched on, slope price and speed, hill views, turbines by height, steps at
   doors, tiled ground. *The player chooses between cheap flat land and a view.*
4. **A river that carries dirt.** Factories spoil the water downstream. *The player plans upstream
   and downstream.*
5. **More maps.** Lakes, coast, several kinds in the New city picker, perhaps hand-made ones.

Stopping after slice 2 still leaves a better game. Slice 3 is the big one.

## Risks

- **Bad maps.** A river in the wrong place ruins a start. Test many seeds for enough flat land.
- **First minutes get harder.** A village has $150,000. If a bridge is dear, the far bank should be a
  goal and never a need.
- **Traffic on bridges.** Few crossings make jams on purpose. In the prototype the riverside
  street at the bridge already queued at 9 in the morning. Run `traffic_bench` on a river map before setting prices.
- **Councilors (M6)** will have to plan around the land, so it is easier to do the land first.

## What the owner decided

River first and hills later, ahead of the rest of M6. New cities start on a River map, with Flat as a
choice. A village can afford its first bridge, but it is dear: the far bank is a goal, never a need.
Links are left alone; a city too big for one is shared as a file. The format is
[ADR 0074](../adrs/0074-the-land-is-a-height-field-with-a-river.md), which differs from the sketch
above where the two disagree.

The prototype behind the pictures and measurements is on the branch `spike/terrain`.
