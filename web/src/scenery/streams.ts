// Streams (ADR 0105): narrow water the sim traced down the valleys, drawn on the ground. They are for
// looks only: it goes under roads, lots and zoned ground in a culvert. `brooks.ts` draws them.
import type { Pt } from '../building-kit/polygon.ts';
import { type Brooks, brooks, length, mouthAt, type Run, type Station } from './brooks.ts';
import type { River } from './river.ts';

/** Side of the squares streams are looked up by, and how far from one `distance` still knows it. */
const CELL = 128;
export const STREAM_REACH = 90;
/** Numbers per point of a stream in the sim's `[n, x0, y0, half0, …]`. */
const POINT = 3;
/** Where it goes under a road or a lot is looked for this often, and less than this between two such
 * places is not worth drawing, metres. */
const STEP = 5;
const SHORT = 6;

const along = (a: Pt, b: Pt, t: number): Pt => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];

/** Where between 0 and 1 `past` turns true. */
function crossing(past: (t: number) => boolean): number {
  let [low, high] = [0, 1];
  for (let k = 0; k < 8; k++) {
    const t = (low + high) / 2;
    if (past(t)) high = t;
    else low = t;
  }
  return high;
}

const key = (i: number, k: number) => (i + 32768) * 65536 + k + 32768;

export class Streams {
  private readonly data: Float32Array;
  /** Per square, where in `data` the pieces near it start. */
  private readonly near = new Map<number, number[]>();

  constructor(data: Float32Array = new Float32Array()) {
    this.data = data;
    for (const [i, last] of this.lines())
      for (let k = i; k < last; k += POINT) {
        const [ax, ay, , bx, by] = data.subarray(k, k + 5);
        const [x0, x1] = [Math.min(ax, bx) - STREAM_REACH, Math.max(ax, bx) + STREAM_REACH];
        const [y0, y1] = [Math.min(ay, by) - STREAM_REACH, Math.max(ay, by) + STREAM_REACH];
        for (let u = Math.floor(x0 / CELL); u <= Math.floor(x1 / CELL); u++)
          for (let v = Math.floor(y0 / CELL); v <= Math.floor(y1 / CELL); v++) {
            const list = this.near.get(key(u, v));
            if (list) list.push(k);
            else this.near.set(key(u, v), [k]);
          }
      }
  }

  /** The first and last point of each stream. */
  private *lines(): Generator<[number, number]> {
    for (let i = 0; i < this.data.length; i += 1 + POINT * this.data[i])
      yield [i + 1, i + 1 + POINT * (this.data[i] - 1)];
  }

  /** Metres from the water of the nearest stream, negative in it; Infinity past `STREAM_REACH`. */
  distance(x: number, y: number): number {
    const list = this.near.get(key(Math.floor(x / CELL), Math.floor(y / CELL)));
    if (!list) return Infinity;
    let best = Infinity;
    const d = this.data;
    for (const k of list) {
      const [ax, ay] = [d[k], d[k + 1]];
      const [dx, dy] = [d[k + 3] - ax, d[k + 4] - ay];
      const t = Math.min(
        Math.max(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1), 0),
        1,
      );
      best = Math.min(best, Math.hypot(ax + dx * t - x, ay + dy * t - y) - d[k + 2]);
    }
    return best < STREAM_REACH ? best : Infinity;
  }

  /** What is drawn of the streams: where a point is `open`, the `share` of its width it has there, and down the bank of the `river` they end in,
   * across its sand. */
  geometry(
    open: (x: number, y: number) => boolean,
    share: (x: number, y: number) => number,
    river: River | null,
    bank: number,
  ): Brooks {
    const runs: Run[] = [];
    for (const [i, last] of this.lines()) runs.push(...this.cut(i, last, open, river));
    for (const { at } of runs) for (const s of at) s.half *= share(...s.p);
    return brooks(runs, bank);
  }

  /** The open stretches of the stream from `i` to `last`. */
  private cut(
    i: number,
    last: number,
    open: (x: number, y: number) => boolean,
    river: River | null,
  ): Run[] {
    const d = this.data;
    const out: Run[] = [];
    let run: Run | null = null;
    let was = false;
    for (let k = i; k < last; k += POINT) {
      const a: Pt = [d[k], d[k + 1]];
      let b: Pt = [d[k + 3], d[k + 4]];
      if (river && river.distance(...a) < 0) continue;
      const wet = !!river && river.distance(...b) < 0;
      if (river && wet)
        b = along(
          a,
          b,
          crossing((t) => river.distance(...along(a, b, t)) < 0),
        );
      const [from, to] = [d[k + 2], d[k + 5]];
      const at = (t: number): Station => ({ p: along(a, b, t), half: from + (to - from) * t });
      const n = Math.max(1, Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1]) / STEP));
      if (k === i) {
        was = open(...a);
        if (was) run = { at: [at(0)], walls: [false, false], mouth: null };
      }
      for (let j = 1; j <= n; j++) {
        const now = open(...along(a, b, j / n));
        if (now === was) continue;
        const cut = at(
          (j - 1 + crossing((t) => open(...along(a, b, (j - 1 + t) / n)) === now)) / n,
        );
        if (run) {
          run.at.push(cut);
          run.walls[1] = true;
          out.push(run);
        }
        run = now ? { at: [cut], walls: [true, false], mouth: null } : null;
        was = now;
      }
      run?.at.push(at(1));
      if (river && wet) {
        if (run) run.mouth = mouthAt(run, river);
        break;
      }
    }
    if (run) out.push(run);
    return out.filter((r) => length(r.at) > SHORT);
  }
}
