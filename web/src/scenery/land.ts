// Decorative land around and under the city: ground patches, woods and fields, placed from the
// map extent alone; it never affects the sim (issue #27).

import { hilly, liftAt } from '../relief.ts';
import { type Biome, biomeOf } from './biome.ts';
import { type Field, fieldIndex, placeFields } from './fields.ts';
import { fbm } from './noise.ts';
import { Past } from './past.ts';
import type { River } from './river.ts';
import { Streams } from './streams.ts';

export type Patch = 'grass' | 'grassLight' | 'grassDark' | 'meadow' | 'dirt' | 'woodsFloor';

/** Woods stand in clumps from about this far inside the countryside's border, metres. */
const CLUMPS = 700;
/** Trees thin out over this many metres into the clumps, whose first are hardly wider than they are. */
export const MINGLE = 260;
/** The woods the road from outside ends in reach this far to its sides, up to this much more, and
 * as a whole this far from its end, metres. */
const END_WOODS = [130, 330, 1500];

/** Woods keep to slopes too steep to plough, from the first grade to the second, and to streams, this
 * far from them, metres; open ground has the fewer. As shares of the noise that places them. */
const SLOPES = [0.05, 0.2, 0.17];
const BESIDE = [16, 60, 0.2];
const OPEN = 0.045;
/** How far to each side a slope is measured, metres. */
const LIE = 60;
/** Woods this deep have all their trees; they thin out from here to their edge, and to as far outside it. */
export const THICK = 0.045;
/** Valley floors are greener than what stands this far off, as deep as from the first to the second below
 * it and no steeper than from the third to the fourth. All but the last two in metres. */
const VALLEY = { away: 230, deep: [1.5, 16], flat: [0.05, 0.14] };

export class Land {
  readonly extent: [number, number, number, number];
  readonly fields: Field[];
  readonly inField: (x: number, y: number) => boolean;
  private readonly inOldField: (x: number, y: number) => boolean;
  /** The sim's river, or null where there is no water. */
  readonly river: River | null;
  readonly streams: Streams;
  readonly biome: Biome;
  /** What the sim says was here before the town. */
  readonly past: Past;
  /** The ends of the road from outside, `tails` in the `land` message. */
  private readonly ends: Float32Array;

  /** `extent` is `[x0, y0, x1, y1]` in sim metres, including any margin around the map. */
  constructor(
    extent: [number, number, number, number],
    river: River | null = null,
    biome: Biome = biomeOf(),
    ends: Float32Array = new Float32Array(),
    streams: Streams = new Streams(),
    past: Past = new Past(),
  ) {
    this.extent = extent;
    this.river = river;
    this.streams = streams;
    this.biome = biome;
    this.ends = ends;
    this.past = past;
    const old = past.fields(biome);
    this.inOldField = fieldIndex(old);
    this.fields = [...old, ...placeFields(this)];
    this.inField = fieldIndex(this.fields);
  }

  /** Metres from the nearest shore; negative in the water. */
  waterDistance(x: number, y: number): number {
    if (!this.river) return Infinity;
    // What is laid at a point asks this several times over, and far out it takes a while.
    const last = this.lastShore;
    if (x !== last[0] || y !== last[1]) this.lastShore = [x, y, this.river.distance(x, y)];
    return this.lastShore[2];
  }
  private lastShore: [number, number, number] = [Number.NaN, 0, 0];

  /** Metres outside the countryside, or as a negative number how far inside it. */
  outside(x: number, y: number): number {
    const [x0, y0, x1, y1] = this.extent;
    const [dx, dy] = [Math.max(x0 - x, x - x1), Math.max(y0 - y, y - y1)];
    return dx > 0 && dy > 0 ? Math.hypot(dx, dy) : Math.max(dx, dy);
  }

  /** Metres past where woods stop being drawn tree by tree and stand in clumps, which keeps a
   * ragged way inside the countryside: a straight edge would show from the air. */
  clumped(x: number, y: number): number {
    return this.outside(x, y) + CLUMPS * (0.25 + 1.5 * fbm(x / 620 + 7, y / 620 - 3, 41));
  }

  woods(x: number, y: number): boolean {
    return this.depth(x, y) > 0;
  }

  /** How far into a wood this is, as a share of the noise that places them; outside one, negative. */
  depth(x: number, y: number): number {
    if (this.waterDistance(x, y) <= 14 || this.streams.distance(x, y) < 2) return -1;
    if (this.past.trodden(x, y) || this.inOldField(x, y)) return -1;
    const more = fbm(x / 330 + 11, y / 330 + 4, 9) - this.biome.woodsThreshold;
    // No lie of the land makes up for more than this.
    const depth = more < -SLOPES[2] - BESIDE[2] ? more : more + this.shelter(x, y);
    return depth <= 0 && this.hidesRoad(x, y) ? THICK : depth;
  }

  /** How much more woods like it here than on open ground, for the slope and the streams nearby. */
  private shelter(x: number, y: number): number {
    if (this.biome.desert) return 0;
    let out = 0;
    if (hilly()) {
      const [dx, dy] = [
        liftAt(x + LIE, y) - liftAt(x - LIE, y),
        liftAt(x, y + LIE) - liftAt(x, y - LIE),
      ];
      const slope = Math.hypot(dx, dy) / (2 * LIE);
      out += SLOPES[2] * ramp(slope, SLOPES[0], SLOPES[1]) - OPEN;
    }
    const gap = this.streams.distance(x, y);
    // Here and there along it, not one hedge from end to end.
    if (gap < BESIDE[1])
      out +=
        BESIDE[2] *
        (1 - ramp(gap, BESIDE[0], BESIDE[1])) *
        ramp(fbm(x / 210 - 4, y / 210 + 6, 31), 0.35, 0.6);
    return out;
  }

  /** How much of a green valley floor this is, 0 to 1. */
  valley(x: number, y: number): number {
    if (!hilly()) return 0;
    const { away, deep, flat } = VALLEY;
    const [e, w] = [liftAt(x + away, y), liftAt(x - away, y)];
    const [n, s] = [liftAt(x, y + away), liftAt(x, y - away)];
    const below = (e + w + n + s) / 4 - liftAt(x, y);
    if (below <= deep[0]) return 0;
    const slope =
      Math.hypot(liftAt(x + 24, y) - liftAt(x - 24, y), liftAt(x, y + 24) - liftAt(x, y - 24)) / 48;
    return ramp(below, deep[0], deep[1]) * (1 - ramp(slope, flat[0], flat[1]));
  }

  /** Whether the road from outside is lost from sight here: it ends in woods of its own (ADR 0104). In a
   * desert rocks hide it instead (`crags.ts`). */
  private hidesRoad(x: number, y: number): boolean {
    if (this.biome.desert) return false;
    const { ends } = this;
    for (let i = 0; i < ends.length; i += 1 + 2 * ends[i]) {
      const last = i + 2 * ends[i] - 1;
      if (Math.hypot(x - ends[last], y - ends[last + 1]) > END_WOODS[2]) continue;
      const wide = END_WOODS[0] + END_WOODS[1] * fbm(x / 160 - 5, y / 160 + 9, 23);
      for (let k = i + 1; k < last; k += 2) {
        const [ax, ay, bx, by] = ends.subarray(k, k + 4);
        const [dx, dy] = [bx - ax, by - ay];
        const t = Math.min(
          Math.max(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1), 0),
          1,
        );
        if (Math.hypot(ax + dx * t - x, ay + dy * t - y) < wide) return true;
      }
    }
    return false;
  }

  patch(x: number, y: number): Patch {
    if (this.woods(x, y)) return 'woodsFloor';
    if (fbm(x / 140, y / 140, 5) > 0.79) return 'dirt';
    const v = fbm(x / 380 + 3, y / 380 - 2, 3);
    return v < 0.36 ? 'grassDark' : v < 0.56 ? 'grass' : v < 0.68 ? 'grassLight' : 'meadow';
  }
}

function ramp(v: number, from: number, to: number): number {
  const t = Math.min(Math.max((v - from) / (to - from), 0), 1);
  return t * t * (3 - 2 * t);
}
