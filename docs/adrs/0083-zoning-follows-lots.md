# 0083. Zoning picks blocks, street sides and lots, never free-hand shapes

- Status: Accepted; implemented
- Date: 2026-12-22
- Extends: [0014](0014-zone-grid.md), [0016](0016-blocks-lots-and-alleys.md), [0018](0018-lots-cut-along-roads.md)
  and [0034](0034-command-log-replay-tests.md)

## Context

A click zoned a whole block, but a drag painted a rectangle that ignored blocks and cut lots in two. The
owner wanted drags that snap to blocks, and blocks that are half shops, half homes.

## Decision

- **One command, `ZoneSweep { pick, path, zone }`** (`zone` in command logs), sent on release. `pick` says what
  the path selects: `block`, `side`, `lot` or `area`. One point is a click. The path is looked at every 4 m,
  so a fast drag skips nothing. No zone unzones.
- **The unit is the strip lots are cut from** (ADR 0018). Every block has these strips before it is zoned, so
  a side or a lot can be picked on bare land. Strips that a standing lot joins are picked together, with all
  of that lot's cells. So no lot can get two zones.
- **A street side** is the strips facing one run of street, up to a corner of more than 30° or a dead end.
  A strip has one front, so a corner lot belongs to one side. The two short ends of a plain block have no
  strips of their own (ADR 0018); their corner lots belong to the long sides.
- **Side picks also take cells near a street that no strip holds**, such as inside a tight curve, so nothing
  is left over. The middle of a deep block, beyond a lot's reach, is zoned by a block pick only, which may cut
  alleys. An alley that would cross a placed piece (ADR 0085) is left out and the block still zoned; the
  preview shows only the alleys that are cut.
- **A drag passes over roads**, out to the kerb of each at its own width: following one does not pick both its sides. A click on one picks what is
  beside it.
- **`area` stays, as a rectangle of cells.** It is the only way to zone land that no streets enclose yet.
- **The preview runs the same selection as the command** and lists the ground that changes with its zone now,
  buildings that would close (ADR 0023), roads that would be cut and buildings those would demolish.
- **The release sends the path the preview showed**, even if the drag ends where it began. The page drops
  points that lie within a metre of the line without them, and stops at 8,000 points with a message.
- **A release never demolishes what was not shown.** The preview is asked again whenever lots, zones or
  buildings change. The release sends the demolitions on screen, and the worker compares them with the
  sim's answer in the same turn as the edit. If any are new it zones nothing and says how many. Buildings
  that would only close empty gradually, so for those the refresh is enough.
- **Zoned land is coloured by lot outline**, with the colour of the paint, whatever stands there. Grid cells show
  only where there is no zoned lot, and never where they would stick out of a lot over unzoned ground.
- **Ground a wider road took** (ADR 0079) is left out of the preview. Its paint is still set, so it matches
  its lot if the road narrows again.
- `PaintZone` and `FillBlock` stay for saved command logs and tests. The page no longer sends them.

## Consequences

- The save layout is unchanged. Each release is an undo step (ADR 0051, amended).
- What a side means follows how lots are cut. Changing ADR 0018's strips changes what a saved `zone side`
  or `zone lot` line selects.
