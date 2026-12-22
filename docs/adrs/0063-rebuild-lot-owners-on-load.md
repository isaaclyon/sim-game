# 0063. Rebuild the lot owner index on load

- Status: Accepted; implemented
- Date: 2026-12-21
- Extends: [0016](0016-blocks-lots-and-alleys.md) and [0033](0033-single-city-state-saves.md)

## Context

The first lot used to allocate a lot ID for every zone cell, about 4 MiB on the default map.
Saves also wrote that whole grid, even though each lot already lists its cells. Loading an old
save into a temporary grid would keep the WebAssembly heap that large for the rest of the session.

## Decision

- Each active lot's cell list determines ownership. Keep the reverse lookup in memory, allocating
  pages only where lots have claimed cells. Retired lots keep their history but own no cells.
- Save version 15 writes an empty sequence in the old grid's place. After validating the lot
  offsets and cell IDs, rebuild the index and reject overlapping claims.
- Read versions 12 through 14 with the same decoder. Stream the old grid into pages and check it
  against the rebuilt index before accepting the city.

## Consequences

Saves grow with the lots rather than the area available to zone. Older builds refuse version 15.
Lot IDs, command logs and the state hash are unchanged. Loading now visits each active lot's cells.
