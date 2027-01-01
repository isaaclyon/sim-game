// The railway across the map (ADR 0118). Re-exported from `protocol.ts`.

/** In `land`: what lies there for good. Empty for a town without a railway. */
export interface RailLand {
  /** `[x, y]` along the middle of its two tracks, from end to end, both past the map. */
  line: Float32Array;
  /** `[ax, ay, bx, by]` per bridge, bank to bank; one that bends is several that meet. */
  bridges: Float32Array;
}

/** In every `frame`. */
export interface RailFrame {
  /** `[train, carriage, x, y, heading, last]` per carriage (`TRAIN_STRIDE`): which train, the same from
   * frame to frame, which carriage from the front, its middle, and 1 for the last. */
  trains: Float32Array;
  /** `[x, y, heading, line, halfWidth, closed]` per level crossing (`LEVEL_CROSSING_STRIDE`): the middle
   * of the tracks, the road's heading, metres to the stop lines either way, half the road with its
   * sidewalks, and 1 while trains have the way. */
  barriers: Float32Array;
}
export const TRAIN_STRIDE = 6;
export const LEVEL_CROSSING_STRIDE = 6;

/** In `roads`: `[x, y, halfSize, frontX, frontY, lineX, lineY, joined]`: the station's building, which
 * turns its front to the town, the middle of its platforms, and 1 once a street leads to it. Empty
 * without a station. */
export type RailStation = Float32Array;
