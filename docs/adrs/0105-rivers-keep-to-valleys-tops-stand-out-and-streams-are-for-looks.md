# 0105. Rivers keep to valleys, tops stand out, and streams are for looks

- Status: Accepted; implemented
- Date: 2026-12-30
- Supersedes parts of: [0103](0103-rivers-wear-the-land-and-saves-remake-it.md) (the river of a hilly map is the river
  map's; no streams; how steep hills are held to their limit)

## Context

Worn land (0103) had real valleys, but the river ran where a level map would have it and hills only made room. Rolling
country looked flat from above, mountains were rounded mounds, no top stood out, and one hill had a round mark with spokes.

## Decision

- **The river looks for its way first** (`land/valley.rs`). Where hills will stand is known before any land is made, from the same
  noise (`ranges` in `terrain/shape.rs`). On the Hills map, and custom ones with a single river, it takes the cheapest way through the low parts of it, past the start at
  300 to 350 m, and swings where that is broad. So it is still water first, land once, and no try costs a whole run. Other maps draw their water as
  before, since it is what they are named after.
- **A few tops rise faster** (`terrain/peaks.rs`): up to four on the map, away from water and the start, and up to three
  greater ones on the skyline past it, each in another direction. They are not shapes put on the land: rivers cut their ridges as anywhere. Land
  on the map may stand up to 320 m, no longer 200; past it, higher the farther out, where nobody builds.
- **Hills are broader and higher, not steeper.** Slopes near `limit` ease towards the land some way round them (`creep::slump`). Cutting
  them to size left pyramids along the grid, which were the spokes, and sliding left steps.
- **Hills are lower where water leaves little room**, down to 55%, or no road could get past them.
- **Streams are read from where the finished land drains** (`terrain/streams.rs`) and sent to the page as `[n, x0, y0, half0, …]`. They
  are for looks: roads cross as if on a culvert, lots and zoned ground cover them, and no rule of the sim
  knows them. They are not in saves, which make them again.
- **The page draws the land's shape** (`web/src/scenery/`): ground is shaded by slope from the upper left, as on a map,
  woods keep to steeper ground and streams, and tops are drier.

## Consequences

- Hilly towns saved before this are refused, as 0103 has it for any change to the generator. Level towns still open.
- A map takes up to a fifth longer to make, still about a second in the browser.
- Very wet and very hilly custom maps have a steeper road in than before on some seeds, up to 19% on the worst.
- A stream that mattered (bridges, floods, a riverside) would have to be a thing of the sim: today's lie on the
  slope, not at the height of the water table that the river's outline, bridges and pumps go by.
