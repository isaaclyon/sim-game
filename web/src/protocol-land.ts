// The river, its bridges and the start of a new town (ADR 0074). Re-exported from `protocol.ts`.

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
  water: number;
  shoreline: number;
  lakes: number;
  relief: number;
  cliffs: number;
  forest: number;
  warmth: number;
  lushness: number;
}

export type LandCommand =
  /** The UI must confirm before requesting a fresh city and replacing the save. It starts
   * on a map of this kind (or dynamic `settings`), with the land `seed` makes. */
  | { type: 'newCity'; map: MapKind; seed: number; settings?: MapSettings }
  /** Asks what `seed` would make of a kind of map or `settings`. Answered with `mapPreview`. */
  | { type: 'previewMap'; map: MapKind; seed: number; settings?: MapSettings; rev?: number };

export type LandMessage =
  /** The city's rivers, once after every `cityReset` and before its roads: `[n, x0, y0, …]` per
   * ring of their edge, the river on the left, so islands run clockwise; `edges` is `[minX, minY,
   * maxX, maxY]`, where they leave the map. Both empty on a flat map. `heights` is each grid point's
   * height in centimetres, row by row over `edges`, empty without hills. `climate` is its biome. */
  | {
      type: 'land';
      river: Float32Array;
      edges: Float32Array;
      heights: Int16Array;
      climate: Climate;
    }
  /** `river`, `heights` and `climate` as in `land`; `bounds` is `[minX, minY, maxX, maxY]` of the map. */
  | {
      type: 'mapPreview';
      map: MapKind;
      seed: number;
      rev?: number;
      river: Float32Array;
      heights: Int16Array;
      bounds: [number, number, number, number];
      climate: Climate;
    };
