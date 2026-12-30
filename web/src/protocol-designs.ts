// Road classes and the player's own road designs (ADR 0084). Re-exported from `protocol.ts`.

/** Road classes, matching the sim's `RoadClass` (ADR 0017). Main roads carry long
 * trips; the sim lays alleys to reach deep lots; tree-lined streets are quieter and raise land
 * value beside them (ADR 0062). */
export const RoadClass = {
  Street: 0,
  Main: 1,
  Alley: 2,
  TreeLined: 3,
  /** Cars go one way, in the order its points are drawn or listed (ADR 0066). */
  OneWay: 4,
  /** The same, against the order of its points in `roads`; only the sim makes these. */
  OneWayBack: 5,
  /** No cars, for people on foot (ADR 0068). */
  Pedestrian: 6,
  /** A bike lane along each side (ADR 0070). */
  BikeLanes: 7,
  /** A main road whose kerb lanes are for buses (ADR 0077). */
  BusLanes: 8,
} as const;
/** The road from outside, which comes with the map (ADR 0104): the player builds none and changes
 * nothing about it. */
export const OUTSIDE_ROAD = 9;
export type Preset = (typeof RoadClass)[keyof typeof RoadClass];
/** A preset, or a design of the player's own (`road-designs.ts`). */
export type RoadClass = number;

/** What lies side by side on a road, matching the sim's `StripKind`. */
export const StripKind = {
  Car: 0,
  Bus: 1,
  Bike: 2,
  Trees: 3,
  Median: 4,
  Barrier: 5,
  /** The pavement of one side: both ends of a layout, or neither. */
  Sidewalk: 6,
  /** Where people wait for buses on the inner lane beside it (ADR 0094). */
  Platform: 7,
  /** On-street parallel parking strip (ADR 0097). */
  Parking: 8,
} as const;
export type StripKind = (typeof StripKind)[keyof typeof StripKind];

/** `back` strips carry traffic towards the start of the road; dividers ignore it. */
export interface Strip {
  kind: StripKind;
  back: boolean;
  /** Decimetres, in steps of 2. */
  width: number;
  /** On a lane for cars the `TurnBit`s the player drew, on a median or trees the `BayBit`s of the
   * ways it makes room for a turn lane (ADR 0095); 0 or absent = the usual turns, and none. */
  turns?: number;
}

/** What lies side by side, left to right along the road, and its rank. */
export interface Layout {
  main: boolean;
  strips: Strip[];
}

/** What is wrong with a layout, matching the sim's `Fault`. */
export const Fault = {
  None: 0,
  NoCars: 1,
  TooWide: 2,
  TooManyLanes: 3,
  Crossed: 4,
  BusAlone: 5,
  BusInside: 6,
  TwoBikeLanes: 8,
  StripWidth: 9,
  TooManyStrips: 10,
  TooManyDesigns: 11,
  WalkTooWide: 13,
  WalkPlace: 14,
  PlatformPlace: 15,
  TurnLanePlace: 16,
  Arrows: 17,
} as const;
export type Fault = (typeof Fault)[keyof typeof Fault];

/** What to know of a road before building it, matching the sim's `NOTE_*` bits. */
export const Note = {
  OneWay: 1,
  Wide: 2,
  Walled: 4,
  Trees: 8,
  Buses: 16,
  BikesOneSide: 32,
  SingleFile: 64,
  Uneven: 128,
  BikesInside: 256,
  Wider: 512,
  Widest: 1024,
  Parted: 2048,
  RightOverBuses: 4096,
  SideLanes: 8192,
  Platforms: 16384,
  Stages: 32768,
  TurnLanes: 65536,
  Parking: 131072,
} as const;

/** Turns a lane allows, matching the sim's `TURN_*` bits. */
export const TurnBit = { Left: 1, On: 2, Right: 4 } as const;

/** Ways a strip between lanes makes room for a turn lane: for cars going along the road, and
 * for those coming back, matching the sim's `BAY_*` bits. */
export const BayBit = { On: 1, Back: 2 } as const;

/** A strip's direction and turns in one byte, as the sim packs them. */
export const packStrip = (s: Strip) => (s.back ? 1 : 0) | ((s.turns ?? 0) << 1);

export interface DesignQuote {
  fault: Fault;
  /** The strip at fault, or -1. */
  strip: number;
  /** Metres between the pavements, and the most that fit. */
  width: number;
  room: number;
  /** Dollars per metre to build, and to keep per clock hour; 0 with a fault. */
  price: number;
  upkeep: number;
  /** `Note` bits. */
  notes: number;
  /** Metres of pavement on each side of a layout without sidewalk strips. */
  pavement: number;
  /** Metres a road may reach from its middle, and how much farther the sidewalk at fault does. */
  reach: number;
  beyond: number;
  /** `TurnBit`s per strip: what cars there may do at a junction, where dividers part the lanes
   * going their way (ADR 0092). Between lanes, the `BayBit`s a strip has room for (ADR 0095).
   * 0 for other strips. Empty with a fault. */
  turns: number[];
  /** How many roads are built to the class it was started from. */
  roads: number;
}

export type DesignCommand =
  /** What the sim makes of a layout. Changes nothing; answered with `designQuote`. */
  | { type: 'quoteDesign'; layout: Layout; revision: number; from: RoadClass | null }
  /** What giving every road of `class`, whichever way it runs, this layout would do (ADR 0096).
   * Changes nothing; answered with `refitPreview`. */
  | { type: 'previewRefit'; class: RoadClass; layout: Layout; revision: number }
  /** Does it, keeping the layout as a design under `name`; with `replace` the one they had leaves the
   * road board. `cost` and `shown`, the preview's `lost`, are what the player saw: if it would now
   * cost something else or take more, nothing changes and a fresh `refitPreview` answers. Else
   * `refitDone` does. One undo step. */
  | {
      type: 'refitRoads';
      class: RoadClass;
      layout: Layout;
      name: string;
      replace: boolean;
      cost: number;
      shown: Float32Array;
      revision: number;
    }
  /** Keeps a design and lists it under `name`; answered with `designSaved`. */
  | { type: 'saveDesign'; layout: Layout; name: string }
  /** Takes a design off the road board; roads built to it stand. */
  | { type: 'hideDesign'; class: number };

export type DesignMessage =
  /**
   * Every design by number, sent after each `cityReset`, before `roads`, and when one is added,
   * renamed or hidden. `layouts` is `[main, hidden, n, then kind, packed, width per strip]`
   * each, packed as `packStrip` does.
   * A road's class in every message is 16 plus twice its design's number, plus 1 if it runs
   * against the way it was designed. `sections` is `[half, left, right, n, then left per
   * strip]` each: centimetres from the middle to the edge of the asphalt and to the outer edges
   * of the left and right pavements, and each strip's left edge right of the middle, looking along the layout (ADR 0089).
   */
  | { type: 'designs'; layouts: Uint8Array; names: string[]; sections: Int16Array }
  /** Presets to start from, packed like `designs`, by `RoadClass`; empty for one without.
   * `widths` is `[narrowest, usual, widest]` decimetres per `StripKind`. `sections` has every
   * preset's, as in `designs` but without strips. `ready` has more to start from, by name, packed
   * together (ADR 0091). */
  | {
      type: 'presetDesigns';
      layouts: Uint8Array[];
      widths: Uint8Array;
      sections: Int16Array;
      ready: { layouts: Uint8Array; names: string[] };
    }
  /** `roads` would change for `cost` dollars, all or none. `reclass` is `[n, x0, y0, …]` per road that
   * would, `kept` `[code, x, y]` per road that cannot and stays: a refusal code as in `clearance`
   * and its middle. `lost` and `cutOff` are as `clearance` and `cutOff` in `roadPreview`. */
  | {
      type: 'refitPreview';
      roads: number;
      cost: number;
      affordable: boolean;
      reclass: Float32Array;
      kept: Float32Array;
      lost: Float32Array;
      cutOff: Float32Array;
      /** False when it is more roads than undo can take back. */
      undoable: boolean;
      revision: number;
    }
  /** The roads changed, to this class. */
  | { type: 'refitDone'; class: RoadClass }
  | { type: 'designQuote'; quote: DesignQuote; revision: number }
  /** The class to draw with, or null if the sim refused the design. */
  | { type: 'designSaved'; class: number | null };
