// Arrows along one-way streets, showing which way cars go: white paint on both lanes, and
// larger ones over a road being drawn or turned round. Display only.
import { endKey, roadEnds } from './road-bends.ts';

// `RoadClass` values, inlined so this module loads in Node tests without a bundler.
const ONE_WAY = 4;
const ONE_WAY_BACK = 5;

/** Arrows keep this far from a junction, clear of its stop line, metres. */
const CLEAR = 10;

export const isOneWay = (cls: number) => cls === ONE_WAY || cls === ONE_WAY_BACK;

/** An arrow of length and width 1 pointing along +s: the `[s, o]` corners of its triangles. */
const TRIANGLES = [
  [-0.5, -0.17, -0.5, 0.17, 0.05, 0.17],
  [-0.5, -0.17, 0.05, 0.17, 0.05, -0.17],
  [0.05, -0.5, 0.05, 0.5, 0.5, 0],
];

export interface ArrowLook {
  /** Metres, nose to tail and across the head. */
  length: number;
  width: number;
  /** Metres left of the centreline, one arrow each. */
  offsets: number[];
  /** About how far apart they are along the road, metres. */
  every: number;
}

/** On the asphalt, one per lane. */
export const PAINTED: ArrowLook = { length: 4.5, width: 1.5, offsets: [-2, 2], every: 45 };
/** Over a draft, readable from high up. */
export const DRAFTED: ArrowLook = { length: 9, width: 5, offsets: [0], every: 30 };

/** Calls `triangle` with `[x, z]` × 3, counterclockwise from above, for every arrow on the
 * one-way streets of `[ax, ay, bx, by, class]` per segment. */
export function eachArrow(
  segments: Float32Array,
  look: ArrowLook,
  triangle: (corners: number[][]) => void,
) {
  const ends = roadEnds(segments);
  const crossing = (x: number, z: number) => (ends.get(endKey(x, z))?.length ?? 0) > 2;
  /** Consecutive segments between crossings: one road, curved or not. */
  let run: number[][] = [];
  const flush = () => {
    if (run.length) drawRun(run, look, triangle, crossing);
    run = [];
  };
  for (let i = 0; i < segments.length; i += 5) {
    const [ax, az, bx, bz, cls] = segments.subarray(i, i + 5);
    const last = run.at(-1);
    const continues =
      last && last[2] === ax && last[3] === az && last[4] === cls && !crossing(ax, az);
    if (!continues) flush();
    if (isOneWay(cls) && Math.hypot(bx - ax, bz - az) > 0) run.push([ax, az, bx, bz, cls]);
  }
  flush();
}

function drawRun(
  run: number[][],
  look: ArrowLook,
  triangle: (corners: number[][]) => void,
  crossing: (x: number, z: number) => boolean,
) {
  const lengths = run.map(([ax, az, bx, bz]) => Math.hypot(bx - ax, bz - az));
  const total = lengths.reduce((a, b) => a + b, 0);
  const [first, last] = [run[0], run[run.length - 1]];
  const pad = CLEAR;
  const from = crossing(first[0], first[1]) ? pad : 0;
  const to = total - (crossing(last[2], last[3]) ? pad : 0);
  if (to - from < look.length) return;
  const count = Math.max(1, Math.round((to - from) / look.every));
  const way = first[4] === ONE_WAY_BACK ? -1 : 1;
  let k = 0;
  let before = 0;
  for (let n = 0; n < count; n++) {
    const s = from + ((n + 0.5) * (to - from)) / count;
    while (k < run.length - 1 && before + lengths[k] < s) before += lengths[k++];
    const [ax, az, bx, bz] = run[k];
    const ux = (bx - ax) / lengths[k];
    const uz = (bz - az) / lengths[k];
    for (const offset of look.offsets) {
      const x = ax + ux * (s - before) - uz * offset;
      const z = az + uz * (s - before) + ux * offset;
      for (const t of TRIANGLES) {
        const corners: number[][] = [];
        for (let c = 0; c < 6; c += 2) {
          // Turned round, not mirrored, so the winding stays.
          const along = way * t[c] * look.length;
          const left = way * t[c + 1] * look.width;
          corners.push([x + ux * along - uz * left, z + uz * along + ux * left]);
        }
        triangle(corners);
      }
    }
  }
}
