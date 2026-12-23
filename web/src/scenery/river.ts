// The sim's river as the page needs it (ADR 0074): how far a point is from it, and where it runs
// on past the map. It crosses the map from side to side, so every line across the way it runs
// meets it once. Inside the map its banks are the sim's outline; past the map they are made up.
import type { Pt } from '../building-kit/polygon.ts';

/** Metres between the places its width is measured. */
const STEP = 8;
/** Past the map it eases to this half width, over this distance, and swings this far. */
const HALF = 50;
const EASE = 300;
const SWING = 260;
const SWING_LENGTH = 1500;

/** One bank of the river, the river on its left. */
export type Bank = Pt[];

export class River {
  /** The sim's outline: closed rings, the river on their left. */
  readonly rings: Pt[][] = [];
  /** Which coordinate runs along the river: 0 = x, 1 = y. */
  private readonly axis: 0 | 1;
  private readonly from: number;
  private readonly to: number;
  /** Both banks across the river at every `STEP` along it. */
  private readonly low: number[] = [];
  private readonly high: number[] = [];

  /** `rings` as in the `land` message, not empty. */
  constructor(rings: Float32Array) {
    for (let i = 0; i < rings.length; i += 1 + 2 * rings[i])
      this.rings.push(
        Array.from(
          { length: rings[i] },
          (_, k): Pt => [rings[i + 1 + 2 * k], rings[i + 2 + 2 * k]],
        ),
      );
    const points = this.rings.flat();
    const range = (axis: 0 | 1): [number, number] => {
      let [lo, hi] = [Infinity, -Infinity];
      for (const p of points) [lo, hi] = [Math.min(lo, p[axis]), Math.max(hi, p[axis])];
      return [lo, hi];
    };
    const [x, y] = [range(0), range(1)];
    this.axis = y[1] - y[0] > x[1] - x[0] ? 1 : 0;
    [this.from, this.to] = this.axis ? y : x;
    this.measure();
  }

  /** Notes where the outline crosses each line across the river. */
  private measure() {
    const last = Math.floor((this.to - this.from) / STEP);
    for (let k = 0; k <= last; k++) {
      this.low.push(Infinity);
      this.high.push(-Infinity);
    }
    for (const ring of this.rings)
      for (const [i, a] of ring.entries()) {
        const b = ring[(i + 1) % ring.length];
        const [s, t] = [this.along(a), this.along(b)];
        const first = Math.ceil((Math.min(s, t) - this.from) / STEP);
        const end = Math.min(Math.floor((Math.max(s, t) - this.from) / STEP), last);
        for (let k = first; k <= end; k++) {
          const f = s === t ? 0 : (this.from + k * STEP - s) / (t - s);
          for (const v of s === t ? [this.across(a), this.across(b)] : [this.mix(a, b, f)]) {
            this.low[k] = Math.min(this.low[k], v);
            this.high[k] = Math.max(this.high[k], v);
          }
        }
      }
  }

  private along = (p: Pt) => p[this.axis];
  private across = (p: Pt) => p[1 - this.axis];
  private mix = (a: Pt, b: Pt, f: number) => this.across(a) + (this.across(b) - this.across(a)) * f;
  private point = (along: number, across: number): Pt =>
    this.axis ? [across, along] : [along, across];

  /** Where both banks are at `along`, in the map or past it. */
  banks(along: number): [number, number] {
    const last = this.low.length - 1;
    const past = Math.max(this.from - along, along - this.from - last * STEP);
    if (past > 0) {
      const [k, inner] = along < this.from ? [0, 5] : [last, last - 5];
      const middle = (i: number) => (this.low[i] + this.high[i]) / 2;
      const eased = 1 - Math.exp(-past / EASE);
      const slope = (middle(k) - middle(inner)) / (5 * STEP);
      const centre = middle(k) + slope * EASE * eased + SWING * (1 - Math.cos(past / SWING_LENGTH));
      const half = (this.high[k] - this.low[k]) / 2;
      const wide = half + (HALF - half) * eased;
      return [centre - wide, centre + wide];
    }
    const v = (along - this.from) / STEP;
    const k = Math.min(Math.floor(v), last - 1);
    const at = (side: number[]) => side[k] + (side[k + 1] - side[k]) * (v - k);
    return [at(this.low), at(this.high)];
  }

  /** Metres from the nearest bank, negative in the river. Exact on a straight reach and never
   * too much by more than a bend adds. */
  distance(x: number, y: number): number {
    const p: Pt = [x, y];
    const along = this.along(p);
    const [low, high] = this.banks(along);
    const gap = Math.max(low - this.across(p), this.across(p) - high);
    if (gap > 600) return gap / 2;
    const near = this.across(p) * 2 < low + high ? 0 : 1;
    const slope = (this.banks(along + STEP)[near] - this.banks(along - STEP)[near]) / (2 * STEP);
    return gap / Math.hypot(1, slope);
  }

  /** The river past the map for `reach` metres at both ends: its two banks, point for point. */
  beyond(reach: number): [Pt[], Pt[]][] {
    const end = this.from + (this.low.length - 1) * STEP;
    return [-1, 1].map((way) => {
      const sides: [Pt[], Pt[]] = [[], []];
      for (let d = 0, step = 10; d < reach; d += step, step *= 1.03) {
        const along = way < 0 ? this.from - d : end + d;
        const [low, high] = this.banks(along);
        sides[0].push(this.point(along, low));
        sides[1].push(this.point(along, high));
      }
      return sides;
    });
  }

  /** Every bank, in the map and for `reach` metres past it, without the map's edges, where the
   * outline only closes. */
  outline(reach: number): Bank[] {
    const out: Bank[] = [];
    const ends = [this.from, this.to];
    const onEdge = (a: Pt, b: Pt) => ends.some((e) => this.along(a) === e && this.along(b) === e);
    for (const ring of this.rings) {
      const n = ring.length;
      const start = ring.findIndex((p, i) => onEdge(ring[(i + n - 1) % n], p));
      let bank: Bank = [];
      for (let k = 0; k <= n; k++) {
        const p = ring[(Math.max(start, 0) + k) % n];
        const from = ring[(Math.max(start, 0) + k + n - 1) % n];
        if (k > 0 && onEdge(from, p)) {
          if (bank.length > 1) out.push(bank);
          bank = [];
        }
        bank.push(p);
      }
      if (bank.length > 1) out.push(bank);
    }
    for (const [low, high] of this.beyond(reach)) {
      // The bank with the river on its left runs one way on each side.
      const [a, b] = low;
      const turn = (b[0] - a[0]) * (high[0][1] - a[1]) - (b[1] - a[1]) * (high[0][0] - a[0]);
      out.push(turn > 0 ? low : [...low].reverse(), turn > 0 ? [...high].reverse() : high);
    }
    return out;
  }
}
