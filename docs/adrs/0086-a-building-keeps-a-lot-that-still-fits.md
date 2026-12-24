# 0086. A building keeps its lot while the lot still fits between the roads

- Status: Accepted; implemented
- Date: 2026-12-23
- Supersedes: retiring every lot that a recut no longer matches, in [0016](0016-blocks-lots-and-alleys.md)
- Extends: [0018](0018-lots-cut-along-roads.md), [0051](0051-road-edit-history-revised.md), [0079](0079-wider-roads.md)

## Context

A road edit cuts the blocks near it into lots again, and retired every old lot the new cut did not match exactly,
with its building. Lots can differ from a fresh cut without anything being wrong with them. Alleys that zoning cut split
the streets around a block, so a fresh cut on the far side spaces its lots differently; undoing that zoning makes the block's
lots deeper. The next road built anywhere near then demolished them, and no preview said so: in a test town a street
leading away from the block took 19 of 25 homes after an undo, and up to 6 of 42 with no undo at all.

## Decision

- A recut keeps a lot it does not match if the lot has a building, its front point is still on a road, and no road as it is
  drawn, sidewalks included, lies on the building. A road ending at a junction does not reach across it. The lot takes
  the ID of the road now in front of it, and is cut down to what the roads leave of it. Any other unmatched lot is
  retired, as before.
- New lots are not added where they would overlap a lot that stays, by polygon and not only by cell. Under a square metre of overlap is cut off the new lot.
- So cutting twice is the same as cutting once: a building an edit leaves standing is not lost to a later edit
  that does not reach its lot. Undo and redo of zoning need no rule of their own.
- Every edit that can demolish shows what it would take at once: roads, grids, widening, bulldozing a road, zoning, undo and redo. The
  road preview uses both tests from the recut. It checks first which buildings still stand clear on a road,
  then cuts only blocks that could still match the other occupied lots. It never constructs replacements
  (`world/tests/unshown.rs` checks the result against the build). The worker checks the footprints shown again
  at the click and returns a fresh preview instead of carrying out a demolition the player has not seen.
- Lots heal. Road and alley edits cut vacant lots afresh. When a building closes, is bulldozed or cleared for a wider
  road or a placed piece, or a ruin goes, its block is cut again round the lots still in use. Once empty, keep the fresh cut even if
  it only replaces a clipped lot with several smaller ones. Otherwise require strictly more zone cells in lots
  and no change to any lot with a building or ruin. A block is tried once per change,
  never on a timer. Trying on vacancy rather than on growth needs no saved record of previous tries.
- We rejected giving each building the fresh lot under it. Fresh lots are spaced differently, so one can hold two
  buildings, and a building without a lot of its own cannot stand, not even to empty gradually.

## Consequences

- Road edits demolish fewer buildings everywhere, not only after an undo. A building goes when a road takes its
  ground or the road it faces is gone.
- Trimming a lot never closes its building. If the cells left would outvote the lot's zone, as on a partly
  unzoned lot, it keeps only the cells of its own zone and gives up the rest.
- A new road can be wider than the streets it leaves, and reach over the corner of a block whose lots it does
  not change. Every edit that builds roads takes the buildings on the ground of its new roads, with the strips and
  corners of 0085, and the preview lists them.
- A new road spares a building its sidewalk reaches less than 1 m into. Otherwise a main road out of a blunt
  corner took a whole store for 0.05 m². The asphalt never touches a building: at least 1 m of
  sidewalk is left, and the rounded kerbs at a junction come 0.75 m out at most. The recut uses the same ground for
  which buildings still stand clear, so a spared one stays when an edit splits that road, joins it or comes undone. A player
  who widens a road gets the strict test (0079). Undo and redo spare the same buildings where they make a road wider again:
  losing a store that stood there is worse than up to 1 m of sidewalk against a building that grew since.
- A kept lot can be shallower than a fresh one, with bare ground behind it, or beside it where no new lot fits, until its
  building goes. In a test town 5 to 7% of the zoned ground was bare after ten road edits, and under 1% once the
  buildings on odd lots had gone; those edits demolished 3 to 10 buildings instead of 17 to 63.
- A block recut around kept lots has fewer lots: 36 instead of 43 after one road through a replayed town.
- Saves are unchanged. Replays change where a road edit used to retire such lots.
