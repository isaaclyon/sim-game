// The rivers and seas past the map (ADR 0103): the sim sends each river's middle and each sea's
// ring and shores, from the map's edge outwards.
import type { Pt } from '../building-kit/polygon.ts';

/** A river past the map: its two banks, point for point outwards. */
export type Arm = [Pt[], Pt[]];

interface SeaPast {
  ring: Ring;
  /** From the map's edge outwards, the first with the sea on its left. */
  shores: [Pt[], Pt[]];
}

const RING = -1;
/** A bank past the map starts at most this far from the end of the one it carries on, metres. */
const MEET = 60;

export class WaterBeyond {
  readonly arms: Arm[] = [];
  readonly seas: SeaPast[] = [];
  private readonly rivers: { half: number; line: Line }[] = [];
  private readonly shores: { ring: Ring; line: Line }[] = [];

  /** `water` as in `BeyondLand`. Where a bank ends on the map's edge, `ends`, one past it starts
   * at that very point. */
  constructor(water: Float32Array, ends: Pt[]) {
    const parts: { tag: number; line: Pt[] }[] = [];
    for (let i = 0; i < water.length; i += 2 + 2 * water[i + 1]) {
      const at = (_: unknown, k: number): Pt => [water[i + 2 + 2 * k], water[i + 3 + 2 * k]];
      parts.push({ tag: water[i], line: Array.from({ length: water[i + 1] }, at) });
    }
    const meet = (bank: Pt[]) => {
      let least = MEET;
      const start = bank[0];
      for (const end of ends)
        if (away(end, start) < least) {
          least = away(end, start);
          bank[0] = end;
        }
    };
    for (const [i, { tag, line }] of parts.entries())
      if (tag > 0) {
        const arm: Arm = [beside(line, -tag), beside(line, tag)];
        arm.forEach(meet);
        this.arms.push(arm);
        this.rivers.push({ half: tag, line: new Line(line) });
      } else if (tag === RING) {
        const shores: [Pt[], Pt[]] = [parts[i + 1].line, parts[i + 2].line];
        shores.forEach(meet);
        const ring = new Ring(line);
        this.seas.push({ ring, shores });
        for (const s of shores) this.shores.push({ ring, line: new Line(s) });
      }
  }

  /** The lesser of `best` and the metres to the nearest bank past the map; negative in the water. */
  distance(x: number, y: number, best: number): number {
    for (const { half, line } of this.rivers) best = Math.min(best, line.distance(x, y) - half);
    if (!this.seas.length) return best;
    let shore = Math.abs(best);
    for (const { line } of this.shores) shore = Math.min(shore, line.distance(x, y));
    const wet = best < 0 || this.seas.some(({ ring }) => ring.holds(x, y));
    return wet ? -shore : shore;
  }
}

const away = (a: Pt, b: Pt) => Math.hypot(a[0] - b[0], a[1] - b[1]);

/** The line moved `by` metres to its left. */
function beside(line: Pt[], by: number): Pt[] {
  return line.map((p, i) => {
    const [a, b] = [line[Math.max(i - 1, 0)], line[Math.min(i + 1, line.length - 1)]];
    const l = away(a, b) || 1;
    return [p[0] - ((b[1] - a[1]) / l) * by, p[1] + ((b[0] - a[0]) / l) * by];
  });
}

/** Pieces of a `Line` looked at together. */
const RUN = 12;

/** A line asked about many times over: only runs of it that may be nearest are looked at. */
class Line {
  private readonly points: Pt[];
  /** Per run: its first piece, and a circle round it. */
  private readonly runs: { from: number; x: number; y: number; r: number }[] = [];

  constructor(points: Pt[]) {
    this.points = points;
    for (let from = 0; from + 1 < points.length; from += RUN) {
      const some = points.slice(from, from + RUN + 1);
      const middle = some[some.length >> 1];
      const r = some.reduce((most, p) => Math.max(most, away(p, middle)), 0);
      this.runs.push({ from, x: middle[0], y: middle[1], r });
    }
  }

  distance(x: number, y: number): number {
    let best = Infinity;
    for (const { from, x: cx, y: cy, r } of this.runs) {
      const gap = Math.hypot(x - cx, y - cy);
      if (gap - r >= best) continue;
      const end = Math.min(from + RUN, this.points.length - 1);
      for (let i = from; i < end; i++) {
        const [a, b] = [this.points[i], this.points[i + 1]];
        const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
        const along = ((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy || 1);
        const t = Math.max(0, Math.min(1, along));
        best = Math.min(best, Math.hypot(x - a[0] - dx * t, y - a[1] - dy * t));
      }
    }
    return best;
  }
}

/** Metres of `y` in one strip of a `Ring`. */
const STRIP = 256;

/** A ring asked about many times over: `holds`, looking only at the sides near a point's `y`. */
export class Ring {
  readonly points: Pt[];
  /** Per strip, `[ax, ay, bx, by]` of each side that reaches into it; found when first asked. */
  private readonly strips = new Map<number, number[]>();

  constructor(points: Pt[]) {
    this.points = points;
  }

  holds(x: number, y: number): boolean {
    const strip = Math.floor(y / STRIP);
    let sides = this.strips.get(strip);
    if (!sides) {
      const [low, high] = [strip * STRIP, (strip + 1) * STRIP];
      sides = this.points.flatMap((a, i) => {
        const b = this.points[(i + 1) % this.points.length];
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
