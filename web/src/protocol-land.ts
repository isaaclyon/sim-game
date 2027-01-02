// The river, its bridges and the start of a new town (ADR 0074). Re-exported from `protocol.ts`.

import type { RailLand } from './protocol-rail.ts';

/** New towns: 75 intervals of 120 m plus two 480 m margins, just under the 10 km save limit. */
export const MAP_SIZE = { cols: 76, rows: 76 } as const;

/** Floats per bridge in `roads.bridges`. */
export const BRIDGE_STRIDE = 5;

/** Why the land refuses a road, matching the sim's `Refusal`; 0 = it does not. */
export const LandRefusal = {
  None: 0,
  /** It would end over the river. */
  End: 1,
  /** It would bend over the river. */
  Bend: 2,
  /** It would meet another road over the river. */
  Junction: 3,
  /** It would leave the map. */
  OffMap: 4,
  /** It would cross an unbuildable cliff (ADR 0102). */
  Cliff: 5,
  /** It would run along the railway or into its station, or meet a road or bend at the track (ADR 0118). */
  Railway: 6,
} as const;
export type LandRefusal = (typeof LandRefusal)[keyof typeof LandRefusal];

/** What water a map has (ADR 0080), matching the sim's `MapKind`. */
export const MapKind = {
  Flat: 0,
  River: 1,
  WideRiver: 2,
  Delta: 3,
  Confluence: 4,
  RiverBend: 5,
  Hills: 6,
  /** The sea's (ADR 0101). */
  Coast: 7,
  Bay: 8,
  HillyCoast: 9,
  Peninsula: 10,
} as const;
export type MapKind = (typeof MapKind)[keyof typeof MapKind];

/** What a road draft makes of the land: `bridges` as in `roads`, what they add to its price in
 * dollars, and why it is refused. */
export interface BridgeDraft {
  refusal: LandRefusal;
  cost: number;
  bridges: Float32Array;
}

/** Biome and climate of a map, each 0–100 (ADR 0102). */
export interface Climate {
  warmth: number;
  lushness: number;
  forest: number;
}

export const TEMPERATE: Climate = { warmth: 50, lushness: 60, forest: 45 };

/** Sliders for dynamic map generation, each 0–100 (ADR 0102). */
export interface MapSettings {
  agriculture: number;
  water: number;
  shoreline: number;
  lakes: number;
  relief: number;
  cliffs: number;
  forest: number;
  warmth: number;
  lushness: number;
}

/** The land past the map (ADR 0103), which the sim makes with the map, a level one too. */
export interface BeyondLand {
  /** `[x0, y0, cell, cols, rows]` per grid (`BEYOND_STRIDE`), the widest first, each holding the
   * next. The finest that holds a point has its height. */
  frames: Float32Array;
  /** The heights on those grids one after the other, row by row, in decimetres; 0 over water. */
  heights: Int16Array;
  /** `[half, n, x0, y0, …]` per river that leaves the map: half its width and its middle from
   * the map's edge outwards; then per sea `[-1, n, …]`, the ring round it, and `[-2, n, …]` twice,
   * its shores from the map's edge outwards, the first with the sea on its left. */
  water: Float32Array;
}
export const BEYOND_STRIDE = 5;

/** What joins a town to the rest of the world (ADR 0123), `Connections` in the sim: there is always one.
 * Land without room for a railway gets the highway whatever is asked. */
export const Connections = { Both: 0, Highway: 1, Railway: 2 } as const;
export type Connections = (typeof Connections)[keyof typeof Connections];

/** The UI must confirm before requesting a fresh city and replacing the save. It starts on a map of
 * this kind (or dynamic `settings`), with the land `seed` makes. */
export type LandCommand = {
  type: 'newCity';
  agriculture?: number;
  map: MapKind;
  seed: number;
  settings?: MapSettings;
  /** Both if absent, as in `previewMap`. */
  connections?: Connections;
};

/** Asks `map-preview.worker.ts`, not the town's, what `seed` would make of a kind of map or
 * `settings`. A `rough` answer comes several times sooner and misses the smaller valleys. */
export interface PreviewMap {
  type: 'previewMap';
  agriculture?: number;
  map: MapKind;
  seed: number;
  settings?: MapSettings;
  connections?: Connections;
  rev?: number;
  rough?: boolean;
}

/** Its answer: `river`, `heights` and `climate` as in `land`; `bounds` is `[minX, minY, maxX, maxY]`
 * of the map. */
export interface MapPreview extends Omit<PreviewMap, 'type' | 'settings'> {
  type: 'mapPreview';
  river: Float32Array;
  heights: Int16Array;
  bounds: [number, number, number, number];
  climate: Climate;
  /** `[x, y]` along the road from outside (ADR 0104), from end to end; empty if `rough` or
   * without one. */
  road: Float32Array;
  /** As in `land`. */
  streams: Float32Array;
  /** `old.lines` as in `land` (ADR 0113); empty if `rough`. */
  old: Float32Array;
  /** `rail.line` as in `land` (ADR 0118); empty if `rough`. */
  rail: Float32Array;
}

export type LandMessage =
  /** The city's rivers, once after every `cityReset` and before its roads: `[n, x0, y0, …]` per
   * ring of their edge, the river on the left, so islands run clockwise; `edges` is `[minX, minY,
   * maxX, maxY]`, where they leave the map. Both empty on a flat map. `heights` is each grid point's
   * height in centimetres, row by row over `edges`, empty without hills. `climate` is its biome.
   * `beyond` is the land past the map. */
  {
    type: 'land';
    river: Float32Array;
    /** How much of the shore is rock at each point of `river`, in the same order: 0 = sand to 255 (ADR 0107). */
    rocky: Uint8Array;
    edges: Float32Array;
    heights: Int16Array;
    climate: Climate;
    beyond: BeyondLand;
    /** `[ax, ay, bx, by]` of a first street to suggest, from the road from outside (or the station, without one) towards the
     * middle (ADR 0104); empty for a city without that road. */
    firstStreet: Float32Array;
    /** Where that road is only seen, past where its cars come and go: `[n, x0, y0, …]` per end, outwards. */
    tails: Float32Array;
    /** What was here before the town (ADR 0113): `[kind, n, x0, y0, …]` per old farm lane (0), field edge (1)
     * and river crossing (2), and `[x, y]` per corner of each field, four to one. Empty for older towns. */
    old: { lines: Float32Array; fields: Float32Array };
    /** `[n, x0, y0, half0, …]` per stream on the map and past it, from its source down (ADR 0105): points
     * and half its width there, metres. For looks only. */
    streams: Float32Array;
    rail: RailLand;
  };
