# 0113. A map has a past

- Status: Field use superseded by [0114](0114-agriculture.md); otherwise accepted
- Date: 2027-01-01
- Extends: [0036](0036-city-economy.md) (what a road costs), [0038](0038-sim-owned-road-guides.md), [0049](0049-grid-tool.md),
  [0104](0104-everyone-moves-in-by-a-road-from-outside.md), [0109](0109-homes-grow-denser-by-themselves.md)

## Context

A new map was empty land. Nothing on it gave a reason to build here rather than there, so two towns on one kind of map
began the same way and a grid came out as straight as it was dragged. Real towns lie over older lines: a farm lane became
the high street, a field's edge a property line, and the bridge stands where carts once crossed.

## Decision

- **The sim lays a past**, `Past` in `crates/sim/src/past/`: up to nine farms with their fields, the lanes that lead from them
  to the road from outside, and, where a river is in reach, one old crossing. The suggested first street leads into one
  of the lanes.
- **It is laid once, from the seed, and saved as lines.** It is not made again on opening as land is (ADR 0103), so later
  changes to how it is laid leave every saved town as it was. It uses only arithmetic and square roots, so native code and
  WASM lay the same.
- **Only maps with the road from outside have one.** Generated test towns, and command logs without `outside`, have none.
- **Roads along it cost less**: half along a lane or the crossing, its bridge included, and a quarter less along a field's edge.
  Along means within 12 m and roughly the same way, measured piece by piece, so a road that leaves the lane pays in full
  from there. The preview says what is saved. Undo gives back what was paid.
- **Growth prefers it**: lots on streets along an old line are built first, when the town wants slightly fewer people than
  it takes elsewhere, and carry denser homes a little sooner. It is a push, not a rule. Zoning still decides.
- **The road tool catches old lines**, as it does guide lines, and a grid bends: `BuildGrid` has `bend`, and a lattice point
  beside an old line slides onto it, by at most 28% of a block. Both go with the guide-line snap, so Shift or switching
  that snap off gives a straight grid. `bend` is in the command because a replay must build what the player saw.
- **It forbids nothing.** Lanes carry no traffic, and fields are in nobody's way. The page stops drawing them where roads,
  zones or lots lie.
- **Save version 43** holds the past after the rest. Version 42 and older open and go on without one.

## Consequences

- Old towns get no lanes: laying them under a standing town would change prices and growth in play.
- What a seed's map looks like to a new town depends on this code, as it does on `land/`. Saved towns are not affected, but
  command logs on a map with `outside` are: their hashes change whenever laying does.
- Lanes cross streams but keep from running along in them. Streams stay for looks only (ADR 0105).
- Some river maps have no crossing, where no bank near the first street suits one.
- Quarters (ADR 0108) pay less along old lines like any road, but do not bend to them yet.
