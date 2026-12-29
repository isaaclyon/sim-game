// The sim's rivers as the page needs them (ADR 0074, 0080): how far a point is from one, and
// where they run on past the map. Inside the map their banks are the sim's outline, whatever its
// shape; past the map each runs on from where it leaves, and is made up.
import type { Pt } from '../building-kit/polygon.ts';
import { type Bank, Banks } from './banks.ts';

/** Past the map a river keeps turning over this distance, then swings this far, always the same
 * way, so rivers side by side never meet. */
const EASE = 300;
const SWING = 260;
const SWING_LENGTH = 1500;
/** The way a river leaves is read this far inside the map. */
const INSIDE = 40;
/** Further out than anything asks how far the sea is, metres. */
const FAR_OUT = 100_000;

/** A river's mouth is never this wide, metres; anything wider is the sea (ADR 0101). */
const SEA_WIDTH = 900;
/** The shore is the sea's if one of these distances out from it is farther from any bank than
 * the middle of a river, metres. */
const OFFSHORE = [90, 180, 300];
const RIVER_DEEP = 60;

/** Where a river, or one end of a coast, leaves the map. */
interface Mouth {
  /** Which coordinate runs out of the map, 0 = x or 1 = y, which way, and where it leaves. */
  axis: 0 | 1;
  way: 1 | -1;
  edge: number;
  /** The middle of the river there, half its width, and how the middle moves a metre outwards. */
  centre: number;
  half: number;
  slope: number;
  /** Which way a peninsula's shore turns off to the mainland behind it, or 0. */
  flare: -1 | 0 | 1;
}

/** A peninsula widens into its mainland past the map: how far sideways its shores end up going per
 * metre out, and over how many metres they turn. */
const FLARE = 2.6;
const FLARE_TURN = 1300;
/** Its bays and capes: how far each kind moves the shore, over how many metres out. They never
 * outdo `FLARE`, so the shore does not double back. */
const CAPES: [number, number][] = [
  [900, 720],
  [270, 230],
];

/** An outline and the outlines of the islands in it. */
export interface Water {
  outer: Pt[];
  islands: Pt[][];
}

/** The sea past the map: its coast runs on from both ends, `from` with the sea on its left going
 * out and `to` coming in. */
interface Sea {
  from: Mouth;
  to: Mouth;
  /** The map's edge between them, corners included. */
  rim: Pt[];
  outline: Outline;
}

export class River {
  /** The sim's outline: closed rings, the river on their left. */
  readonly rings: Pt[][] = [];
  /** `[x0, y0, x1, y1]` where rivers leave the map. */
  private readonly edges: readonly number[];
  private readonly banks: Bank[] = [];
  private readonly mouths: Mouth[] = [];
  private readonly seas: Sea[] = [];
  private readonly index: Banks;

  /** `rings` and `edges` as in the `land` message, not empty. */
  constructor(rings: Float32Array, edges: ArrayLike<number>) {
    this.edges = Array.from(edges);
    for (let i = 0; i < rings.length; i += 1 + 2 * rings[i])
      this.rings.push(
        Array.from(
          { length: rings[i] },
          (_, k): Pt => [rings[i + 1 + 2 * k], rings[i + 2 + 2 * k]],
        ),
      );
    for (const ring of this.rings) this.cut(ring);
    this.index = new Banks(this.banks, this.edges);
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
    // The river leaves between the end of one bank and the start of the next.
    for (const [i, before] of mine.entries()) {
      const after = mine[(i + 1) % mine.length];
      const rim = this.rim(ring, before[before.length - 1], after[0]);
      const wide = rim.slice(1).reduce((sum, p, k) => sum + away(p, rim[k]), 0);
      if (wide < SEA_WIDTH) this.mouths.push(this.mouth(before, after));
      else this.seas.push(this.sea(this.end([...before].reverse()), this.end(after), rim));
    }
  }

  /** The part of `ring` that runs along the map's edge from `a` to `b`. */
  private rim(ring: Pt[], a: Pt, b: Pt): Pt[] {
    const from = ring.indexOf(a);
    const out = [a];
    for (let k = 1; k <= ring.length; k++) {
      const p = ring[(from + k) % ring.length];
      out.push(p);
      if (p === b) break;
    }
    return out;
  }

  /** Where a coast leaves the map, from the points of its shore there inwards. */
  private end(shore: Pt[]): Mouth {
    const a = shore[0];
    const side = this.edges.findIndex((e, i) => a[i % 2] === e);
    const axis = (side % 2) as 0 | 1;
    const edge = this.edges[side];
    const c = shore.find((p) => Math.abs(p[axis] - edge) >= INSIDE) ?? shore[shore.length - 1];
    const depth = Math.abs(c[axis] - edge);
    const slope = depth > 0 ? (a[1 - axis] - c[1 - axis]) / depth : 0;
    return { axis, way: side < 2 ? -1 : 1, edge, centre: a[1 - axis], half: 0, slope, flare: 0 };
  }

  private sea(from: Mouth, to: Mouth, rim: Pt[]): Sea {
    // Both shores leave by one side and the sea goes round the other three: a peninsula.
    if (from.axis === to.axis && from.way === to.way && this.cornersOf(rim).length === 4) {
      from.flare = from.centre < to.centre ? -1 : 1;
      to.flare = from.flare === 1 ? -1 : 1;
    }
    return { from, to, rim, outline: new Outline(this.seaOutline({ from, to, rim }, FAR_OUT)) };
  }

  /** The corners of the map on a stretch of its edge. */
  private cornersOf(rim: Pt[]): Pt[] {
    const [x0, y0, x1, y1] = this.edges;
    return rim.slice(1, -1).filter(([x, y]) => (x === x0 || x === x1) && (y === y0 || y === y1));
  }

  /** The sea past the map for `reach` metres, its shore first. */
  private seaOutline({ from, to, rim }: Omit<Sea, 'outline'>, reach: number): Pt[] {
    const [x0, y0] = this.edges;
    const [out, back] = [this.shore(from, reach), this.shore(to, reach).reverse()];
    // Past where a peninsula's shore left the frame sideways, the corner is on the mainland.
    const inland = (p: Pt) =>
      [from, to].some((m, i) => {
        const last = i ? back[0] : out[out.length - 1];
        return (
          m.flare !== 0 &&
          p[m.axis] === m.edge &&
          p[1 - m.axis] === this.edges[m.flare < 0 ? 1 - m.axis : 3 - m.axis] &&
          Math.abs(last[m.axis] - m.edge) < reach
        );
      });
    // Out along one end of the coast, round the corners the sea has, and in along the other.
    const corners = this.cornersOf(rim)
      .filter((p) => !inland(p))
      .map(([x, y]): Pt => [x === x0 ? x - reach : x + reach, y === y0 ? y - reach : y + reach]);
    // The far end of each stands on the frame the corners are on.
    return [...out, ...corners, ...back, ...rim.slice(1, -1).reverse()];
  }

  private shore(m: Mouth, reach: number): Pt[] {
    const out: Pt[] = [];
    // Where the frame ends sideways, which only a peninsula's shore gets to.
    const end = this.edges[m.flare < 0 ? 1 - m.axis : 3 - m.axis] + m.flare * reach;
    const beyond = (d: number) => m.flare !== 0 && (this.middle(m, d)[0] - end) * m.flare >= 0;
    const at = (d: number, across = this.middle(m, d)[0]) => {
      const along = m.edge + m.way * d;
      out.push(m.axis ? [across, along] : [along, across]);
    };
    for (let d = 0, last = 0, step = 10; d < reach; last = d, d += step, step *= 1.03) {
      if (beyond(d)) {
        for (let k = 0; k < 30; k++) {
          const middle = (last + d) / 2;
          if (beyond(middle)) d = middle;
          else last = middle;
        }
        at(d, end);
        return out;
      }
      at(d);
    }
    at(reach);
    return out;
  }

  /** The seas past the map, for filling. */
  seasBeyond(reach: number): Pt[][] {
    return this.seas.map((s) => this.seaOutline(s, reach));
  }

  private readonly coast = new WeakMap<Bank, number[]>();

  /** Blend between river and sea at the nearest stretch of bank, as drawn on the ground. */
  seaAt(x: number, y: number): number {
    if (!this.seas.length) return 0;
    let best = Infinity;
    let sea = 0;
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
      }
    }
    return sea;
  }

  /** How much of the sea's shore each point of a bank is: 1 on it, 0 on a river, and between
   * where a river comes out. */
  seaside(bank: Bank): number[] {
    if (!this.seas.length) return bank.map(() => 0);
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

  private mouth(before: Bank, after: Bank): Mouth {
    const [a, b] = [before[before.length - 1], after[0]];
    const side = Math.max(this.edgeOf(a, b), 0);
    const axis = (side % 2) as 0 | 1;
    const edge = this.edges[side];
    const deep = (p: Pt) => Math.abs(p[axis] - edge) >= INSIDE;
    const [c, d] = [
      [...before].reverse().find(deep) ?? before[0],
      after.find(deep) ?? after[after.length - 1],
    ];
    const across = (p: Pt) => p[1 - axis];
    const depth = (Math.abs(c[axis] - edge) + Math.abs(d[axis] - edge)) / 2;
    const centre = (across(a) + across(b)) / 2;
    return {
      axis,
      way: side < 2 ? -1 : 1,
      edge,
      centre,
      half: Math.abs(across(a) - across(b)) / 2,
      slope: depth > 0 ? (centre - (across(c) + across(d)) / 2) / depth : 0,
      flare: 0,
    };
  }

  /** The middle of a river `past` metres after it leaves the map, and how it slopes there. */
  private middle({ centre, slope, flare }: Mouth, past: number): [number, number] {
    const left = Math.exp(-past / EASE);
    const turn = Math.hypot(past, FLARE_TURN);
    let [capes, bend] = [0, 0];
    if (flare)
      for (const [size, length] of CAPES) {
        // The two shores differ.
        const at = past / length + flare;
        capes += size * (Math.sin(at) - Math.sin(flare));
        bend += (size / length) * Math.cos(at);
      }
    return [
      centre +
        slope * EASE * (1 - left) +
        SWING * (1 - Math.cos(past / SWING_LENGTH)) +
        flare * (FLARE * (turn - FLARE_TURN) + capes * (past / turn)),
      slope * left +
        (SWING / SWING_LENGTH) * Math.sin(past / SWING_LENGTH) +
        flare * (FLARE + bend) * (past / turn),
    ];
  }

  /** Metres from the nearest bank, negative in the river. Past the map never too much by more
   * than a bend adds. */
  distance(x: number, y: number): number {
    const [x0, y0, x1, y1] = this.edges;
    const inside = this.index.distance(x, y);
    if (x >= x0 && x <= x1 && y >= y0 && y <= y1) return inside;
    let best = Math.abs(inside);
    for (const m of this.mouths) {
      const [out, across] = m.axis ? [y, x] : [x, y];
      const past = (out - m.edge) * m.way;
      if (past <= 0) continue;
      const [centre, slope] = this.middle(m, past);
      best = Math.min(best, (Math.abs(across - centre) - m.half) / Math.hypot(1, slope));
    }
    for (const { from, to, outline } of this.seas) {
      let shore = Math.abs(inside);
      for (const m of [from, to]) {
        const [out, across] = m.axis ? [y, x] : [x, y];
        const past = (out - m.edge) * m.way;
        if (past <= 0) continue;
        const [centre, slope] = this.middle(m, past);
        shore = Math.min(shore, Math.abs(across - centre) / Math.hypot(1, slope));
      }
      best = Math.min(best, outline.holds(x, y) ? -shore : shore);
    }
    return best;
  }

  /** The rivers past the map for `reach` metres: each one's two banks, point for point. */
  beyond(reach: number): [Pt[], Pt[]][] {
    return this.mouths.map((m) => {
      const sides: [Pt[], Pt[]] = [[], []];
      for (let d = 0, step = 10; d < reach; d += step, step *= 1.03) {
        const [centre] = this.middle(m, d);
        const out = m.edge + m.way * d;
        for (const [i, across] of [centre - m.half, centre + m.half].entries())
          sides[i].push(m.axis ? [across, out] : [out, across]);
      }
      return sides;
    });
  }

  /** Every bank, in the map and for `reach` metres past it. */
  outline(reach: number): Bank[] {
    const out = [...this.banks];
    for (const [low, high] of this.beyond(reach)) {
      // The bank with the river on its left runs one way on each side.
      const [a, b] = low;
      const turn = (b[0] - a[0]) * (high[0][1] - a[1]) - (b[1] - a[1]) * (high[0][0] - a[0]);
      out.push(turn > 0 ? low : [...low].reverse(), turn > 0 ? [...high].reverse() : high);
    }
    for (const { from, to } of this.seas)
      out.push(this.shore(from, reach), this.shore(to, reach).reverse());
    return out;
  }

  /** The water in the map, for filling: outlines and the islands inside each. */
  waters(): Water[] {
    const waters = this.rings
      .filter((r) => area(r) > 0)
      .map((outer): Water => ({ outer, islands: [] }));
    for (const island of this.rings.filter((r) => area(r) < 0))
      (waters.find((w) => new Outline(w.outer).holds(...island[0])) ?? waters[0])?.islands.push(
        island,
      );
    return waters;
  }
}

/** Metres of `y` in one strip of an `Outline`. */
const STRIP = 256;

/** A ring asked about many times over: `holds`, looking only at the sides near a point's `y`. */
class Outline {
  private readonly ring: Pt[];
  /** Per strip, `[ax, ay, bx, by]` of each side that reaches into it; found when first asked. */
  private readonly strips = new Map<number, number[]>();

  constructor(ring: Pt[]) {
    this.ring = ring;
  }

  holds(x: number, y: number): boolean {
    const strip = Math.floor(y / STRIP);
    let sides = this.strips.get(strip);
    if (!sides) {
      const [low, high] = [strip * STRIP, (strip + 1) * STRIP];
      sides = this.ring.flatMap((a, i) => {
        const b = this.ring[(i + 1) % this.ring.length];
        return Math.max(a[1], b[1]) >= low && Math.min(a[1], b[1]) <= high ? [...a, ...b] : [];
      });
      this.strips.set(strip, sides);
    }
    let inside = false;
    for (let i = 0; i < sides.length; i += 4) {
      const [ay, by] = [sides[i + 1], sides[i + 3]];
      if (ay > y !== by > y && x < sides[i] + ((sides[i + 2] - sides[i]) * (y - ay)) / (by - ay))
        inside = !inside;
    }
    return inside;
  }
}

const away = (a: Pt, b: Pt) => Math.hypot(a[0] - b[0], a[1] - b[1]);

/** Twice the area inside a ring, negative if it runs clockwise. */
function area(ring: Pt[]): number {
  return ring.reduce((sum, a, i) => {
    const b = ring[(i + 1) % ring.length];
    return sum + a[0] * b[1] - b[0] * a[1];
  }, 0);
}
