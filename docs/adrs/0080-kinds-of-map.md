# 0080. A new town starts on one of six kinds of map, drawn from a seed and checked

- Status: Accepted; implemented; "Saves do not change" superseded by [0103](0103-rivers-wear-the-land-and-saves-remake-it.md)
- Date: 2026-12-23
- Amends: [0074](0074-the-land-is-a-height-field-with-a-river.md)
- Extends: [0034](0034-command-log-replay-tests.md)

## Context

ADR 0074 has two maps: a river along one side of the town, or none. Its land, bridges, lots and saves
already work with any outline of water. Only the generator, the page's river geometry and the
river-or-flat flag assumed a single river from side to side.

## Decision

**`MapKind` names what a town starts on:** Flat, River, Wide river, Delta, Confluence ("Two rivers" in the
game) and River bend. A kind and a seed always make the same land. The middle of the map is the town site on all.

- **River** keeps its generator and random stream, so its seeds make the rivers they always made.
- **Wide river** is the same course about twice as wide.
- **Delta** splits above the middle and its arms split again, with a channel between two of them: six
  pieces of land. The town starts on one of them, 3 to 5 km².
- **Confluence:** two rivers meet, and the town starts on the point between them.
- **River bend:** the river goes round three sides of the town, past one or two islands of 3 to 5 hectares.

**Delta, Confluence and River bend are drawn, checked and tried again.** Courses are smooth lines
through points moved at random. Land is accepted only if the site in the middle is dry, the start has at
least 1.8 km², there is the right number of pieces and none under 1.8 hectares, no water is cut off, rivers
leave the map apart from each other and from its corners, and each piece is within a 260 m bridge of another.
Each of the 12 tries strays less from the plain shape of its kind, and the last is that shape. Tests cover
60 seeds of each; an ignored test covers 3,000.

**Saves do not change.** They hold the land's heights, not its kind, so no version bump is needed, old
cities are untouched, and later work on a generator cannot move water under a town.

**Command logs** name the kind in their third line: `wide-river`, `delta`, `confluence` and `river-bend` beside
`river`, `map` and `grid`. A log stores a seed, so changing a generator breaks logs made on its maps.
Change one only on purpose, and refresh the fixtures.

**The page** measures distance to the nearest bank from the sim's outline, so it draws any number of
channels, islands and mouths. `land` also carries the map's `edges`, where rivers run on into the scenery.

## Consequences

- Bridge prices stay as they are. From the start, the shortest first bridge costs about $33,000 to $56,000, and
  about $94,000 to $106,000 over a wide river, of the $150,000 a town begins with.
- On a delta every way out of the first island is a bridge, so roads never get round the water.
- Coast is left out: the sea would have to go on past the map, and the page draws land there.
- Hills will need courses that follow the slope. These run over flat land.
