# 0103. Rivers wear the land, it goes on past the map, and a save makes it again

- Status: Accepted; implemented
- Date: 2026-12-30
- Supersedes parts of: [0074](0074-the-land-is-a-height-field-with-a-river.md) and
  [0080](0080-kinds-of-map.md) (saves hold heights), [0100](0100-hills-are-the-same-land-raised.md) (how hills are
  made and saved), [0102](0102-dynamic-maps-cliffs-lakes-and-biomes.md) (how relief and cliffs are made, and the
  land the page invents past the map)

## Context

Hills were noise: round lumps and pits with no valley leading anywhere. Past the map's edge the page made up land of its
own, and the square of the map showed. The [exploration](../explorations/realistic-terrain.md) compared ways to do better, and
the owner chose worn land, inside and outside, and accepted that older towns no longer open.

## Decision

- **Rivers wear the land and soil creeps** (`crates/sim/src/land/terrain/`). Land rises where the recipe says, water
  runs down it and cuts by slope and by how much land drains through a point, and creep rounds what is left. Everything drains to
  the water the map already has. Relief, cliffs, warmth and lushness set the recipe (`shape.rs`) and blend without
  steps. Warm dry land with cliffs lies in level beds, which stand out as mesas.
- **Without cliffs asked for there are none.** Rolling maps are held below `CLIFF_GRADE` everywhere, so a road can go
  anywhere. The first streets have level ground, at the height the land has there.
- **The land past the map comes from the same run.** Five grids, from 256 m cells reaching 22 km out to the map's own 16 m, each start
  from the one before. The page is sent those grids and invents nothing. Flat and river maps stay level inside, and hills start
  some way past them. `Land::height_anywhere` answers for both sides of the edge.
- **Water first, land once.** Courses and coasts are drawn, checked and tried again on level land as before; only the
  accepted one is raised. This keeps a map under about a second.
- **A rough picture is the first three grids** of the same run, so New Town can show it while sliders move and the full one resembles it.
  A worker of its own makes them, so the town in play does not stop.
- **A save holds the `Source`** (kind or settings, and seed) and a checksum of the heights. Loading makes the land
  again, inside and out, and refuses the town if the checksum differs. Maps over 10 km a side and settings past 100 are refused
  before any land is made, or a short link could ask for hours of work. The save version is 36 and all others are refused, in
  words the player sees in full, on a page where a new town can be started.
- **One result on every machine.** Only adds, multiplies, divides and square roots, and dice from the seed. `tests/land/pinned.txt`
  holds hashes that the native and the WASM build both have to make.

AI diffusion was looked at and left out: over a gigabyte to download, a strong graphics card, 30 m between points where we have 16 m, and training data
with unclear terms.

## Consequences

- **Any change to what the generator makes refuses the hilly towns saved before it.** Saves and links are small and the outside is
  always the same, at that price. When towns have to survive, either keep the old generator beside the new under another `Source`, or save heights.
- Opening a town on hills takes as long as making its map, up to about a second in the browser.
- ADR 0100's other rules stand: roads cost and slow by their climb, everything is built flat and lifted when drawn.
- Steep settings make steep maps. The start stays open to the land around it.

## What later work has to know

- **Rivers that follow valleys** turn "water first, land once" round. Courses are drawn on level land and hills rise round them. A
  river chosen by the drainage needs the coarse grid first, then the checks, then the finer grids, or every retry costs a whole run. The
  first grid is about a quarter of the work, by cells times rounds (not timed on its own).
- **Feeder streams**: how much land drains through every point is worked out (`flow.rs`) and thrown away. A stream could be
  read from it. But all water lies at the height of the plain, and the outline, bridges, pumps and riverside go by ground below it, so a stream up a
  hillside has to be a new thing of its own, or for looks only.
- **Standout peaks**: `squash` bends tops over from 120 m and `SUMMIT` stops them at 200 m on the map. Both are ours to change;
  heights would fit up to 327 m.
- **Bigger rolling hills** must also be broader, since `Recipe::limit` holds their slope.
- **Woods** are placed by the page from noise and know nothing of slopes facing or streams. For streams the page would need the drainage sent.
- **Rock on rugged points**: `crags.rs` knows which stretches of shore are rugged and does not keep it.
