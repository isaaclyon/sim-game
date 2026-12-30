// The sim's rivers as the page needs them (ADR 0074, 0080): how far a point is from one, and their
// banks. On the map those are the sim's outline, whatever its shape; `river-beyond.ts` has the rest.
import type { Pt } from '../building-kit/polygon.ts';
import { type Bank, Banks } from './banks.ts';
import { type Arm, Ring, WaterBeyond } from './river-beyond.ts';

/** The shore is the sea's if one of these distances out from it is farther from any bank than
 * the middle of a river, metres. */
const OFFSHORE = [90, 180, 300];
const RIVER_DEEP = 60;

/** Squares whose corners tell how far water is where all of them are `far` from a bank, metres. */
const SQUARES = [
  { side: 1024, far: 1600 },
  { side: 256, far: 450 },
];

/** An outline and the outlines of the islands in it. */
export interface Water {
  outer: Pt[];
  islands: Pt[][];
}

export class River {
  /** The sim's outline: closed rings, the river on their left. */
  readonly rings: Pt[][] = [];
  /** Points of `rings`, which banks are made of, by how much of the shore there is rock. */
  private readonly rocky = new WeakMap<Pt, number>();
  /** `[x0, y0, x1, y1]` where rivers leave the map. */
  private readonly edges: readonly number[];
  private readonly banks: Bank[] = [];
  private readonly past: WaterBeyond;
  private readonly index: Banks;
  private readonly squares = SQUARES.map((s) => ({ ...s, corners: new Map<number, number>() }));

  /** `rings` and `edges` as in the `land` message, not empty; `past` as `beyond.water` there, `rocky` as
   * there. */
  constructor(
    rings: Float32Array,
    edges: ArrayLike<number>,
    past: Float32Array = new Float32Array(),
    rocky: Uint8Array = new Uint8Array(),
  ) {
    this.edges = Array.from(edges);
    for (let i = 0; i < rings.length; i += 1 + 2 * rings[i])
      this.rings.push(
        Array.from(
          { length: rings[i] },
          (_, k): Pt => [rings[i + 1 + 2 * k], rings[i + 2 + 2 * k]],
        ),
      );
    if (rocky.length)
      for (const [i, p] of this.rings.flat().entries())
        if (rocky[i]) this.rocky.set(p, rocky[i] / 255);
    for (const ring of this.rings) this.cut(ring);
    this.index = new Banks(this.banks, this.edges);
    this.past = new WaterBeyond(
      past,
      this.banks.flatMap((b) => [b[0], b[b.length - 1]]),
    );
  }

  /** The edge of the map `a` and `b` both stand on, as an index into `edges`, or -1. */
  private edgeOf(a: Pt, b: Pt): number {
    return this.edges.findIndex((e, i) => a[i % 2] === e && b[i % 2] === e);
  }

  /** Cuts a ring into its banks, leaving out the map's edge, where it only closes. */
  private cut(ring: Pt[]) {
    const n = ring.length;
    const next = (i: number) => ring[(i + 1) % n];
    const start = ring.findIndex((p, i) => this.edgeOf(ring[(i + n - 1) % n], p) >= 0);
    if (start < 0) {
      this.banks.push([...ring, ring[0]]);
      return;
    }
    const mine: Bank[] = [];
    let bank: Bank = [ring[start]];
    for (let k = 0; k < n; k++) {
      const p = ring[(start + k) % n];
      const q = next(start + k);
      if (this.edgeOf(p, q) < 0) bank.push(q);
      else {
        if (bank.length > 1) mine.push(bank);
        bank = [q];
      }
    }
    this.banks.push(...mine);
  }

  /** How much of the shore at a point of a bank is rock, 0 = sand to 1 (ADR 0107). */
  rock(p: Pt): number {
    return this.rocky.get(p) ?? 0;
  }

  private readonly coast = new WeakMap<Bank, number[]>();

  /** Blend between river and sea at the nearest stretch of bank, as drawn on the ground. */
  seaAt(x: number, y: number): number {
    return this.past.seas.length ? this.shoreAt(x, y)[0] : 0;
  }

  /** The same, and how much of it is rock there. */
  shoreAt(x: number, y: number): [number, number] {
    let best = Infinity;
    let [sea, rock] = [0, 0];
    for (const bank of this.banks) {
      const weights = this.seaside(bank);
      for (let i = 1; i < bank.length; i++) {
        const [a, b] = bank[i - 1];
        const dx = bank[i][0] - a;
        const dy = bank[i][1] - b;
        const along = ((x - a) * dx + (y - b) * dy) / (dx * dx + dy * dy || 1);
        const t = Math.max(0, Math.min(1, along));
        const d = (x - a - t * dx) ** 2 + (y - b - t * dy) ** 2;
        if (d >= best) continue;
        best = d;
        sea = weights[i - 1] * (1 - t) + weights[i] * t;
        rock = this.rock(bank[i - 1]) * (1 - t) + this.rock(bank[i]) * t;
      }
    }
    return [sea, rock];
  }

  /** How much of the sea's shore each point of a bank is: 1 on it, 0 on a river, and between
   * where a river comes out. */
  seaside(bank: Bank): number[] {
    if (!this.past.seas.length) return bank.map(() => 0);
    const cached = this.coast.get(bank);
    if (cached) return cached;
    const wide = bank.map((p, i) => {
      const [a, b] = [bank[Math.max(i - 1, 0)], bank[Math.min(i + 1, bank.length - 1)]];
      const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
      const l = away(a, b) || 1;
      // Out from the shore and to both sides, to see past an island close by.
      const open = OFFSHORE.some((d) =>
        [-0.87, 0, 0.87].some((side) => {
          const ahead = side ? 0.5 : 1;
          const x = p[0] + ((dx * side - dy * ahead) / l) * d;
          const y = p[1] + ((dy * side + dx * ahead) / l) * d;
          return this.distance(x, y) < -RIVER_DEEP;
        }),
      );
      return open ? 1 : 0;
    });
    const n = 6;
    const weights = wide.map((_, i) => {
      const some = wide.slice(Math.max(0, i - n), i + n + 1);
      return some.reduce<number>((sum, v) => sum + v, 0) / some.length;
    });
    this.coast.set(bank, weights);
    return weights;
  }

  /** Metres from the nearest bank, negative in the river. Exact near one; farther off it is read
   * between the corners of a square, which is close enough and far quicker. */
  distance(x: number, y: number): number {
    for (const { side, far, corners } of this.squares) {
      const [i, k] = [Math.floor(x / side), Math.floor(y / side)];
      const corner = (i: number, k: number) => {
        const key = (i + 32768) * 65536 + k + 32768;
        let d = corners.get(key);
        if (d === undefined) {
          d = this.exact(i * side, k * side);
          corners.set(key, d);
        }
        return d;
      };
      const [a, b, c, d] = [corner(i, k), corner(i + 1, k), corner(i, k + 1), corner(i + 1, k + 1)];
      if (Math.min(a, b, c, d) < far && Math.max(a, b, c, d) > -far) continue;
      const [s, t] = [x / side - i, y / side - k];
      return (a + (b - a) * s) * (1 - t) + (c + (d - c) * s) * t;
    }
    return this.exact(x, y);
  }

  private exact(x: number, y: number): number {
    const [x0, y0, x1, y1] = this.edges;
    const inside = this.index.distance(x, y);
    if (x >= x0 && x <= x1 && y >= y0 && y <= y1) return inside;
    return this.past.distance(x, y, Math.abs(inside));
  }

  /** The rivers past the map. */
  arms(): Arm[] {
    return this.past.arms;
  }

  /** The seas past the map, for filling. */
  seasBeyond(): Pt[][] {
    return this.past.seas.map((s) => s.ring.points);
  }

  /** Every bank, the water on its left. One that leaves the map runs on past the edge in one line,
   * so that what is drawn along it turns with it there. */
  outline(): Bank[] {
    const out = [...this.banks];
    // An arm's second bank is left of the way out.
    for (const [right, left] of this.past.arms) out.push(right, [...left].reverse());
    for (const { shores } of this.past.seas) out.push(shores[0], [...shores[1]].reverse());
    return joined(out);
  }

  /** The water in the map, for filling: outlines and the islands inside each. */
  waters(): Water[] {
    const waters = this.rings
      .filter((r) => area(r) > 0)
      .map((outer): Water => ({ outer, islands: [] }));
    for (const island of this.rings.filter((r) => area(r) < 0))
      (waters.find((w) => new Ring(w.outer).holds(...island[0])) ?? waters[0])?.islands.push(
        island,
      );
    return waters;
  }
}

/** The banks, those that start where another ends made one with it. */
function joined(banks: Bank[]): Bank[] {
  const same = (a: Pt, b: Pt) => a[0] === b[0] && a[1] === b[1];
  const last = (bank: Bank) => bank[bank.length - 1];
  const out: Bank[] = [];
  for (const piece of banks) {
    let bank = piece;
    const before = out.findIndex((b) => same(last(b), bank[0]));
    if (before >= 0) bank = [...out.splice(before, 1)[0], ...bank.slice(1)];
    const after = out.findIndex((b) => same(b[0], last(bank)));
    if (after >= 0) bank = [...bank, ...out.splice(after, 1)[0].slice(1)];
    out.push(bank);
  }
  return out;
}

const away = (a: Pt, b: Pt) => Math.hypot(a[0] - b[0], a[1] - b[1]);

/** Twice the area inside a ring, negative if it runs clockwise. */
function area(ring: Pt[]): number {
  return ring.reduce((sum, a, i) => {
    const b = ring[(i + 1) % ring.length];
    return sum + a[0] * b[1] - b[0] * a[1];
  }, 0);
}
