// Protocol messages for districts (ADR 0099). The sim picks the blocks and says which streets lie in one.

/** By the sim's `DistrictPolicy` codes. */
export const DistrictPolicy = { CalmStreets: 0 } as const;
export type DistrictPolicy = (typeof DistrictPolicy)[keyof typeof DistrictPolicy];

/** One district for its card on the council board: today's figures. */
export interface DistrictState {
  id: number;
  name: string;
  calm: boolean;
  /** The day calm streets may be decided again; null if they may be now. */
  heldUntil: number | null;
  /** Streets inside it that the rule holds for or would: no main roads, and none along its edge. */
  streets: number;
  residents: number;
  /** Private cars driving on those streets now, and those only passing through. */
  cars: number;
  passing: number;
}

export type DistrictCommand =
  /** Adds the blocks along `path`, `[x0, y0, …]` (one point = a click), to the district it starts in, or
   * to a new one; `erase` takes them out of theirs. */
  | { type: 'drawDistrict'; path: number[]; erase: boolean }
  | { type: 'previewDistrict'; path: number[]; erase: boolean; revision: number }
  /** `enact` for one district, by its number in the council message with that `districtsVersion`. */
  | {
      type: 'enactIn';
      district: number;
      policy: DistrictPolicy;
      level: number;
      until: number;
      version: number;
    };

/** Why a drag would change nothing. */
export const DistrictRefusal = { None: 0, Nothing: 1, Held: 2, TooMany: 3 } as const;
export type DistrictRefusal = (typeof DistrictRefusal)[keyof typeof DistrictRefusal];

export interface DistrictPreview {
  type: 'districtPreview';
  revision: number;
  refusal: DistrictRefusal;
  /** The district it would add to, 0 when taking blocks out, and whether that one is new. */
  district: number;
  isNew: boolean;
  /** `[n, x0, y0, …]` per block that would change. */
  outlines: Float32Array;
}

/** Sent whole when the ground or rules of a district change, or the roads. */
export interface DistrictMap {
  type: 'districts';
  /** District per zone cell, 0 = none; empty while there is none. The layout is the zones'. */
  cells: Uint8Array;
  layout: [number, number, number, number, number];
  /** `[ax, ay, bx, by, calm]` per segment of the streets inside, main roads left out. */
  streets: Float32Array;
  /** Where to write each name. */
  names: { id: number; name: string; x: number; y: number; calm: boolean }[];
}

export type DistrictMessage = DistrictMap | DistrictPreview;
