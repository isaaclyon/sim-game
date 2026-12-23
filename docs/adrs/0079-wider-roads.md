# 0079. A wider road takes land up to the outside of its sidewalks

- Status: Accepted; implemented; the undo confirmation is now in
  [0051](0051-road-edit-history-revised.md)
- Date: 2026-12-22
- Supersedes: keeping every building on a class change in [0048](0048-drawing-over-roads-changes-their-class.md)
  and unrestricted upgrades past placed buildings in [0050](0050-click-to-change-road-class.md).
  Also supersedes joining old pairs in [0040](0040-straight-joins.md) and running a second
  join pass over restored records in [0051](0051-road-edit-history-revised.md).

## Context

The saved lot follows a fixed 4 m half-width. Growth avoided the asphalt plus 0.8 m, not
all of the sidewalk. Keeping the same buildings after an upgrade could put a wall in a lane.
Recutting whole blocks to a different width would evict even buildings with ample yards.

## Decision

- Keep the saved parcel, its owner index and the underlying zone paint (0014, 0063).
  Derive the usable lot by subtracting sampled road strips, including square caps as for
  building footprints. Use `frontage::kerb` for each road's half-width including sidewalk.
  Mask cells with centres under roads. The largest single piece without holes is buildable.
  Rebuild this view on load without touching standing buildings. A change of width alone
  does not recut parcels.
- Join only newly formed two-road nodes after a build or bulldoze. An existing pair can
  become the same class, but joining it might move a kerb on a slight bend, or change the
  parcel cut even on a straight. Keep this pass-through node and its snap point. Extending
  a road can still join the extension. Undo and redo replay the recorded joins directly:
  a further join pass could erase the old node when undoing a side street.
- Only widening clears existing footprints. Test for positive area in common, including
  beside other roads at junctions. Remove through ordinary demolition (0045); refuse the
  whole edit instead if a school, station, power or water site is hit. Bus stops follow the
  kerb as before. The grid never changes a road's class.
- Both click and drawing previews carry the demolition count and footprints, or the kind
  of site blocking the widening. A draft adding legs as well previews their normal lot
  retirements on scratch roads and lots. Charges and upkeep are unchanged.
- Undo refunds the edit, redo charges again (0051). Narrowing exposes the underlying paint again, not the
  buildings lost. Widening again checks what stands there now. Hover or focus shows
  today's demolition count and footprints. A destructive keyboard shortcut takes a second
  press, checked against the current count in the same worker turn as the edit.

## Consequences

No save change or cleanup sweep. Existing overlaps can remain until the road is widened or
buildings are replaced. New buildings can be smaller, changing capacity, taxes and replays.
