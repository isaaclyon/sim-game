# 0074. The land is a saved height field, and the first thing in it is a river

- Status: Accepted; saved heights superseded by [0103](0103-rivers-wear-the-land-and-saves-remake-it.md); amended by [0080](0080-kinds-of-map.md) (more kinds of map); extended by
  [0100](0100-hills-are-the-same-land-raised.md) (hills)
- Date: 2026-12-22
- Extends: [0033](0033-single-city-state-saves.md),
  [0034](0034-command-log-replay-tests.md), [0036](0036-money-build-costs-taxes-upkeep.md) and
  [0052](0052-water-follows-roads-and-supplies-dense-buildings.md)

## Context

The map is an endless lawn. The river and lake drawn on it are scenery: the page makes them up, and
roads run straight through them. Where to cross a river is the best decision geography can offer for
the work it takes ([exploration](../explorations/terrain.md)). Hills should follow later in the same
data, so the format has to hold them now.

## Decision

**`Land` holds one height every 16 m over the map**, in whole centimetres (`i16`), 0 being flat
ground. The game's 8 km map has 504 × 504. Between grid points the ground is flat triangles, so the
line where it crosses any height is exact, and every reader gets the same answer.

- The land is made once from the city's seed, using only add, multiply, divide and square root, then
  saved. It never changes: no command digs. A later generator cannot move the river under a city.
- **The river is all ground below `EDGE`** (-2.4 m). The land falls gently and evenly to that line
  for 24 m and past it, which keeps the 16 m grid from showing in the outline. The sim traces the
  outline once; lots are cut with it and the page draws it. How deep the water looks is the page's
  business.
- **The generator promises a town site**: a dry square at least 700 m across that holds the middle
  of the map, with the river along one side. The river crosses the whole map, north to south or west
  to east, 84 to 116 m wide.
- A map is either **River** or **Flat**. Flat stores no heights and is exactly the old map. On a
  River map nothing is built off the map, or a road could go round the end of the river.

**A bridge is a road over the river**, with no type, tool or record of its own. Where a road's
centreline is within 6 m of the river it stands on a bridge:

- That stretch is straight, with no junction and no road end. The same planner serves drafts, builds,
  undo, redo and alleys, so none can break this. A refused draft says why.
- Each metre of bridge costs $500, or $1,000 for a main road, on top of the road itself, and $1 or
  $2 an hour to keep. A village pays the full price: its half-price roads are dirt tracks, and a
  bridge is not. Changing the class of a bridge pays the difference, as for any road.
  These rates are measured. A first bridge costs about $50,000 of the $150,000 a town starts with.
  A village of 50 that built one with its first streets still had $80,000 after six hours and took a
  day and a half to be back where it began, on the grant; its upkeep is more than such a village
  pays in taxes. One street bridge carried a town of 1,000 whose every job was across the river at
  76% of the speed limit, against 83% over three bridges, so a second is wanted for growth and never
  forced on a small town.
- Grids and alleys never bridge. A grid leaves out the edges that would.

**Zones, lots, buildings, placed pieces and stops keep off the river.** Power lines cross it; their
ends stand on land.

**The riverside is worth something.** Land on the bank gains 0.15 of full land value, fading to nothing
over 128 m, beside the boosts of ADR 0060: more than schools or trees give, less than half of what a
shop next door does. The boosts now add up to more than the ceiling, so a home with everything gains
less from the last of them; none was cut, because that would change old cities. A home's card says
"By the river". A pump within 60 m of the river gives 9,000 instead of 6,000 (ADR 0052, amended) for the same money, less
on dirty ground as anywhere, and the pump tool says what the spot under the cursor would give. So
pumps, homes and bridges want the same bank.

**The page** draws the ground without depth, so the river's outline marks the pixels where the ground
is open and only the banks, the water and the undersides of bridges draw there. Past the map the river
runs on, made up by the page. Village bridges are timber, town bridges stone and steel. A new town
picks River (the default, with "Another river") or Flat from pictures in the menu; choosing there and
pressing Start replaces the old "are you sure" box. A first visit starts by a random river.

**Measured** on the same town of 6,300 on both maps: frames of 5.6 to 6.1 ms by the river against 5.7
to 6.3 ms on Flat, page memory equal, ticks no slower, and `traffic_bench` unchanged from main at both
scales.

**Saves** end with the land. Older saves have none and load as Flat. The state hash includes the land
only when there is some, so existing replays keep their hashes. A command log starts a river map with
`river cols rows`, beside `map` and `grid`; it rebuilds the land from the seed, so changing the
generator means refreshing those logs.

## Consequences

- River, lake, shore, bank and land are the words for this. "Water" stays the supply of ADR 0052.
- A bridge can be split, joined, upgraded and bulldozed with no new code, because it is a road.
- Industry can still take the bank without spoiling the river. Dirt carried downstream comes later.
- A river save is about 250 KB larger, nearly all zeros on a map without hills, so a link hardly
  grows. Hills will cost about 155,000 characters of a link's 1,000,000 (ADR 0035). A city too big for
  a link is still sent to Download.
- This slice draws the ground level right up to the river's edge. When hills are drawn, the last 24 m
  will show its gentle fall. Buildings will need level bases then, as the exploration describes.
- Agents, routes and buses know nothing about the land yet. Slope will be theirs to learn.
- The page assumes one river crossing the map from side to side. Lakes and forks need more from it.
