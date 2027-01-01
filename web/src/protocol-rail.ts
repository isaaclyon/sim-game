// The railway across the map (ADR 0118) and the town's service on it (ADR 0120). Re-exported from `protocol.ts`.
import type { Budget } from './protocol-inspect.ts';

/** In `land`: what lies there for good. Empty for a town without a railway. */
export interface RailLand {
  /** `[x, y]` along the middle of its two tracks, from end to end, both past the map. */
  line: Float32Array;
  /** `[ax, ay, bx, by]` per bridge, bank to bank; one that bends is several that meet. */
  bridges: Float32Array;
}

/** In every `frame`. */
export interface RailFrame {
  /** `[train, carriage, x, y, heading, last, town]` per carriage (`TRAIN_STRIDE`): which train, the same from
   * frame to frame, which carriage from the front, its middle, 1 for the last, and 1 if the town runs it. */
  trains: Float32Array;
  /** `[x, y, heading, line, halfWidth, closed]` per level crossing (`LEVEL_CROSSING_STRIDE`): the middle
   * of the tracks, the road's heading, metres to the stop lines either way, half the road with its
   * sidewalks, and 1 while trains have the way. */
  barriers: Float32Array;
}
export const TRAIN_STRIDE = 7;
export const LEVEL_CROSSING_STRIDE = 6;

/** In `roads`: `[x, y, halfSize, frontX, frontY, lineX, lineY, joined, town]` per station
 * (`RAIL_STATION_STRIDE`): its building, which turns its front away from the track, the middle of its
 * platforms, 1 once a street leads to it, and 1 if the town built it. */
export type RailStations = Float32Array;
export const RAIL_STATION_STRIDE = 9;

/** `Citizen.busLine` of somebody who goes by train. */
export const BY_TRAIN = 0xffffffff;

export type RailCommand =
  /** Adds a station where the line passes nearest the point (ADR 0120). Town era. */
  | { type: 'placeRailStation'; x: number; y: number }
  | { type: 'previewRailStation'; x: number; y: number; revision: number }
  /** Selects the railway station at the point. `setUnits` there sets the town's trains. */
  | { type: 'inspectRailway'; x: number; y: number; selection: number };

export type RailMessage =
  /** `reason`: 0 fits, 1 no railway near, 2 too near another station or the map's edge, 3 a road, 4 the land,
   * 5 another piece, 6 money. */
  | { type: 'railStationPreview'; reason: number; outline: Float32Array; revision: number }
  | { type: 'railway'; selection: number; railway: Railway | null };

/** A railway station as its card shows it. */
export interface Railway {
  /** The state's, here before the town. */
  state: boolean;
  /** Whether a street leads to it. */
  joined: boolean;
  /** The town's own trains each way for each of the state's. */
  budget: Budget;
  /** Of this station, dollars per clock hour. */
  upkeep: number;
  /** Clock minutes until the next train. */
  next: number;
  waiting: number;
  today: number;
  yesterday: number;
  ground: Float32Array;
}
