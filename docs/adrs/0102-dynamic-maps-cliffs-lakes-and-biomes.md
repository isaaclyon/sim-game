# 0102. Dynamic maps with cliffs, lakes and biomes

- Status: Accepted; relief, cliffs, saves and the land past the map superseded by [0103](0103-rivers-wear-the-land-and-saves-remake-it.md)
- Date: 2026-12-29
- Extends: [0074](0074-the-land-is-a-height-field-with-a-river.md),
  [0080](0080-kinds-of-map.md), [0100](0100-hills-are-the-same-land-raised.md),
  [0101](0101-the-sea-is-deep-water-and-beaches-lie-on-it.md)

## Context

ADRs 0080, 0100 and 0101 added eleven fixed kinds of map, all in the same temperate biome, with gentle
hills that never block building and no inland lakes. Players want starker terrain with unbuildable
cliffs, freshwater lakes, distinct biomes (desert, alpine, dense forest, lush coast) and dynamic
sliders to dial in a map or randomize one.

## Decision

- **`Climate`** lives on `Land`, saved with the city and sent in `land` and `mapPreview` messages.
  It holds three `0..=100` bytes: `warmth` (0 frigid to 100 scorching, temperate 50), `lushness`
  (0 arid to 100 verdant, temperate 60) and `forest` (0 treeless to 100 dense woods, temperate 45).
  Older saves and all classic `MapKind`s default to temperate (`50, 60, 45`), keeping existing
  cities and replay hashes untouched.
- **Light natural tie-ins.**
  - `warmth` scales how often beach days are warm: from 5% at warmth 0 through the classic 60% at
    warmth 50 (same hash check) up to 95% at warmth 100.
  - `lushness` below 40 reduces inland groundwater pump output down to 50% at lushness 0 (3,000
    instead of 6,000); river and lake banks still give 9,000, making fresh water vital in deserts.
- **Cliffs block building.** Any dry ground whose slope meets or exceeds `CLIFF_GRADE` (0.35 m/m,
  about 19°) is a cliff. Roads, zones, lots and placed pieces refuse cliffs (`Refusal::Cliff = 5`),
  as they refuse water. Gentler slopes remain buildable with the climb costs and speeds of ADR 0100.
  Existing `Hills` and `HillyCoast` maps stay below `CLIFF_GRADE`.
- **`MapSettings` drives dynamic map generation.** Eight `0..=100` sliders — `water`, `shoreline`,
  `lakes`, `relief`, `cliffs`, `forest`, `warmth` and `lushness` — together with a `seed`
  deterministically generate a height field and `Climate`:
  - `shoreline` + `water` carve an optional sea coast, bay or peninsula (`SEABED`).
  - `water` carves rivers draining to the sea or crossing the map (`BED`).
  - `lakes` + `water` carve closed inland freshwater lakes (`BED`), keeping the central town site
    dry.
  - `relief` + `cliffs` raise dry land into rolling hills, mesas, escarpments and ridges, keeping
    the central starting site flat and buildable.
- **Saves** bump `SAVE_VERSION` to 35 to append `Climate` (3 bytes). Older saves load with
  `Climate::TEMPERATE`. Command logs record custom maps as
  `custom cols rows water shoreline lakes relief cliffs forest warmth lushness`.
- **The page** derives ground, rock/cliff, snow, shore, field and tree palettes from `Climate`,
  paints steep triangles as rock faces and high cold ground as snow, scales wild tree density and
  conifer mix from `forest` and `warmth`, grows cacti instead of wild, roadside and garden trees where it
  is hot and arid (`Biome.desert`: `warmth` above 62, `lushness` below 22), and replaces the card grid in New Town with a live
  preview, quick presets (classic and biome), sliders and Randomize.
- **The page carries the land on past the map**, for display only. `web/src/relief-beyond.ts` mirrors the
  sim's heights at the map's edge and warps them, so cliffs and tops run on, and brings them down to the
  water; the distant hills get the same rock and snow. The shores of a peninsula, which ADR 0101 ran on
  straight, open out into a mainland.
- **Buildings of the climate** (`web/src/building-kit/climate.ts`), for display only. On maps with snow
  (`warmth` below 42) and on deserts, about half of the houses, townhouses, small shops and apartments up
  to 18 m take alpine or desert designs of their own; the rest look as they do anywhere. A hash of the footprint picks,
  so a building keeps its look, and temperate maps draw as before. `BuildingLayer.region` holds the
  climate, set with the land; tiles drawn for another one are redrawn.
- **Farms** (`web/src/scenery/fields.ts`) are patchworks of adjoining fields, only on gentle ground below
  the snow line.

## Consequences

- Classic `MapKind` values 0–10 remain supported in saves, command logs, CLI tools and presets.
- Cliffs are derived from the saved height field just like water rings, so no extra grid is saved.
- `Land::unbuildable` / `Land::blocked_ring` unify water and cliff checks across zoning, lots and
  placed pieces.
