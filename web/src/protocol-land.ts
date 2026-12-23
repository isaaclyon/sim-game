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
} as const;
export type LandRefusal = (typeof LandRefusal)[keyof typeof LandRefusal];

/** What a road draft makes of the land: `bridges` as in `roads`, what they add to its price in
 * dollars, and why it is refused. */
export interface BridgeDraft {
  refusal: LandRefusal;
  cost: number;
  bridges: Float32Array;
}

export type LandCommand =
  /** The UI must confirm before requesting a fresh city and replacing the save. `river` starts
   * it beside the river `seed` makes, else on a flat map. */
  | { type: 'newCity'; river: boolean; seed: number }
  /** Asks what river `seed` would make. Answered with `riverPreview`. Changes nothing. */
  | { type: 'previewRiver'; seed: number };

export type LandMessage =
  /** The city's river, once after every `cityReset` and before its roads: `[n, x0, y0, …]` per
   * ring of its edge, the river on the left; empty on a flat map. It never changes. */
  | { type: 'land'; river: Float32Array }
  /** `river` as in `land`; `bounds` is `[minX, minY, maxX, maxY]` of the map. */
  | {
      type: 'riverPreview';
      seed: number;
      river: Float32Array;
      bounds: [number, number, number, number];
    };
