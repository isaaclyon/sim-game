// The land past the map (ADR 0102): the sim's heights end at the map's edge, so the page carries
// them on, or cliffs, tops and snow would stop in a square. Display only; nothing is built there.
import { fbm } from './scenery/noise.ts';

export type Height = (x: number, y: number) => number;

/** How far a mirrored point is moved, so that nobody sees the mirror: metres, and per metre out. */
const WARP = 700;
const WARP_RATE = 0.45;
/** The sides of a river's valley past the map, metres up per metre; at the edge they are as given. */
const VALLEY = 0.18;
const VALLEY_AT_EDGE = 2;
/** Level ground beside the water, metres. */
const BANK = 14;

const smooth = (v: number, to: number) => {
  const t = Math.min(Math.max(v / to, 0), 1);
  return t * t * (3 - 2 * t);
};

/** `v` folded back into `[low, high]` at either end, as often as it takes. */
function fold(v: number, low: number, high: number): number {
  const size = high - low;
  const past = (((v - low) % (2 * size)) + 2 * size) % (2 * size);
  return low + (past > size ? 2 * size - past : past);
}

/**
 * Heights past `edges`: the map's own, mirrored at its edge so they meet, and ever more warped
 * further out. They come down to the water wherever `shore`, metres from it, is small.
 */
export function beyond(inside: Height, edges: ArrayLike<number>, shore: Height): Height {
  const [x0, y0, x1, y1] = [edges[0], edges[1], edges[2], edges[3]];
  return (x, y) => {
    const out = Math.hypot(Math.max(x0 - x, 0, x - x1), Math.max(y0 - y, 0, y - y1));
    if (out === 0) return inside(x, y);
    const warp = Math.min(out * WARP_RATE, WARP) * 2;
    const h = inside(
      fold(x + (fbm(x / 1300, y / 1300, 41) - 0.5) * warp, x0, x1),
      fold(y + (fbm(x / 1300, y / 1300, 57) - 0.5) * warp, y0, y1),
    );
    if (h <= 0) return 0;
    const side = VALLEY_AT_EDGE + (VALLEY - VALLEY_AT_EDGE) * smooth(out, 500);
    return Math.min(h, Math.max(shore(x, y) - BANK, 0) * side);
  };
}
