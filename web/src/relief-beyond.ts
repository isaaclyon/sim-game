// The land past the map (ADR 0103), on the grids the sim made it on. Display only.
import { BEYOND_STRIDE, type BeyondLand } from './protocol-land.ts';

export type Height = (x: number, y: number) => number;

/** Metres above the plain past the map, as `Beyond::height` in the sim has it: straight lines
 * between the points of the finest grid there; past the last grid, the height at its edge. */
export function grids({ frames, heights }: BeyondLand): Height {
  const layers: { x0: number; y0: number; cell: number; cols: number; rows: number; at: number }[] =
    [];
  for (let i = 0, at = 0; i < frames.length; i += BEYOND_STRIDE) {
    const [x0, y0, cell, cols, rows] = frames.subarray(i, i + BEYOND_STRIDE);
    layers.unshift({ x0, y0, cell, cols, rows, at });
    at += cols * rows;
  }
  return (x, y) => {
    const g =
      layers.find(
        (l) =>
          x >= l.x0 &&
          y >= l.y0 &&
          x <= l.x0 + (l.cols - 1) * l.cell &&
          y <= l.y0 + (l.rows - 1) * l.cell,
      ) ?? layers[layers.length - 1];
    const s = Math.min(Math.max((x - g.x0) / g.cell, 0), g.cols - 1);
    const t = Math.min(Math.max((y - g.y0) / g.cell, 0), g.rows - 1);
    const [i, k] = [Math.min(Math.floor(s), g.cols - 2), Math.min(Math.floor(t), g.rows - 2)];
    const o = g.at + k * g.cols + i;
    const low = heights[o] + (heights[o + 1] - heights[o]) * (s - i);
    const high = heights[o + g.cols] + (heights[o + g.cols + 1] - heights[o + g.cols]) * (s - i);
    return (low + (high - low) * (t - k)) / 10;
  };
}
