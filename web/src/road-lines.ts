// Lines and strips along roads, display only: each is cut where a junction opens the kerb beside
// it, meets the next piece's at a bend and runs round the outside of a corner. Paint
// (`road-markings.ts`) and what stands between lanes (`road-dividers.ts`) are both laid by it.

import type * as THREE from 'three';
import { openings } from './crosswalk-space.ts';
import { endKey, MITRE_MAX, type RoadEnd, roadEnds, turn } from './road-bends.ts';
import { mouth, trim } from './road-crossings.ts';
import { sectionOf } from './road-designs.ts';
import { type Arm, type Junction, junctions, type Piece } from './road-junctions.ts';
import { taper } from './road-tapers.ts';

export const LINE = 0.15;
const DASH = 3;
const DASH_PERIOD = 9;
/** A dash cut shorter than this at a junction is left out. */
const SHORTEST_DASH = 1.2;
/** Radians per piece of a line round a corner. */
const CORNER_STEP = Math.PI / 24;
const ALLEY = 2;

/** Whether a strip is paint, stands on the road, or stands low enough for people to cross on. */
export type Stands = boolean | 'walked';

/** One segment of a road and what to lay along it; offsets are metres left of its middle. */
export interface Pen {
  cls: number;
  /** Its place in the segments. */
  segment: number;
  length: number;
  /** Metres along the road where the segment starts and ends, for rhythms across a curve. */
  start: number;
  chain: number;
  /** Where the line at an offset starts and ends, metres along the segment. */
  from(o: number, stands?: Stands): number;
  to(o: number, stands?: Stands): number;
  point(s: number, o: number): [number, number];
  /** A piece of a line from `s0` to `s1` metres along the segment. */
  strip(s0: number, s1: number, offset: number, width: number, color: THREE.Color): void;
  /** Metres along the segment to where the line `o` metres left stops before the junction past
   * its last end, or its first; it may lie on another segment of a curve. Undefined without one. */
  stop(o: number, last: boolean): number | undefined;
  /** The whole length, or the part `within`; what `stands` on the road stops short of every way across, unless `walked`. */
  solid(
    offset: number,
    width: number,
    color: THREE.Color,
    stands?: Stands,
    within?: [number, number],
  ): void;
  dashes(offset: number, color: THREE.Color): void;
}

/** Calls `draw` with a pen for every segment with paint, in order; it lays `quad`s of
 * `[left start, left end, right start, right end]`. */
export function traceRoads(
  segments: Float32Array,
  quad: (corners: number[][], color: THREE.Color) => void,
  draw: (pen: Pen) => void,
  sites?: Float32Array,
) {
  const ends = roadEnds(segments);
  /** The junctions near each segment, by index: toward its start and toward its end. */
  const near: ([Junction, Arm, Piece] | undefined)[][] = [[], []];
  // Two roads of different classes meeting are one road going on: its lines do not stop, unless
  // the narrower one's begin past a slope.
  for (const j of junctions(segments)) {
    const narrow = taper(j)?.narrow;
    for (const a of j.arms.length > 2 ? j.arms : narrow ? [narrow] : [])
      for (const p of a.pieces) near[p.outward ? 0 : 1][p.segment] = [j, a, p];
  }
  /** Where a line `o` metres to the left ends, past a point where the road turns by `angle`:
   * short of it inside the bend, so it meets the next road's line, and on to the meeting point
   * outside a gentle one. Outside a corner it stops level with the point and `corner` goes on. */
  const past = (angle: number, o: number) => {
    const by = -o * Math.tan(angle / 2);
    return by > 0 && Math.abs(angle) > MITRE_MAX ? 0 : by;
  };
  /** Carries a solid line round the outside of a corner, driving in along `(ux, uz)`. */
  const corner = (
    [x, z, ux, uz, angle]: number[],
    offset: number,
    width: number,
    color: THREE.Color,
  ) => {
    const steps = Math.ceil(Math.abs(angle) / CORNER_STEP);
    const at = (step: number, o: number) => {
      const a = (angle * step) / steps;
      const [c, s] = [Math.cos(a), Math.sin(a)];
      return [x - (uz * c + ux * s) * o, z + (ux * c - uz * s) * o];
    };
    const [lo, hi] = [offset - width / 2, offset + width / 2];
    for (let k = 0; k < steps; k++)
      quad([at(k, hi), at(k + 1, hi), at(k, lo), at(k + 1, lo)], color);
  };

  let chain = 0;
  let last: number[] = [];
  for (let i = 0; i < segments.length; i += 5) {
    const [ax, az, bx, bz, cls] = segments.subarray(i, i + 5);
    const length = Math.hypot(bx - ax, bz - az);
    // Curves arrive as consecutive samples; carry the dash rhythm across them.
    const continues = last[0] === ax && last[1] === az && last[2] === cls;
    const start = continues ? chain : 0;
    chain = start + length;
    last = [bx, bz, cls];
    if (length === 0 || cls === ALLEY) continue;
    const ux = (bx - ax) / length;
    const uz = (bz - az) / length;
    const atA = ends.get(endKey(ax, az)) ?? [];
    const atB = ends.get(endKey(bx, bz)) ?? [];
    const segment = i / 5;
    const [nearA, nearB] = [near[0][segment], near[1][segment]];
    /** Where lines stop for the junctions either way, before or past this segment included. */
    const opens = (o: number, stands: Stands = false) =>
      nearA
        ? (stands
            ? mouth(nearA[0], nearA[1], o, stands === 'walked')
            : trim(nearA[0], nearA[1], o)) - nearA[2].start
        : -Infinity;
    const shuts = (o: number, stands: Stands = false) =>
      nearB
        ? length +
          nearB[2].start -
          (stands
            ? mouth(nearB[0], nearB[1], -o, stands === 'walked')
            : trim(nearB[0], nearB[1], -o))
        : Infinity;
    const stop = (o: number, last: boolean) =>
      ((last ? nearB : nearA)?.[0].arms.length ?? 0) > 2 ? (last ? shuts(o) : opens(o)) : undefined;
    const other = (at: RoadEnd[]) =>
      at.length === 2 ? at.find((e) => e.segment !== segment) : undefined;
    const [before, after] = [other(atA), other(atB)];
    // Turns as driven from a to b.
    const turnA = before ? turn(-before.x, -before.z, ux, uz) : 0;
    const turnB = after ? turn(ux, uz, after.x, after.z) : 0;
    const from = (o: number, stands: Stands = false) => Math.max(opens(o, stands), -past(turnA, o));
    const to = (o: number, stands: Stands = false) =>
      Math.min(shuts(o, stands), length + past(turnB, o));

    /** A strip from `s0` to `s1` metres along the segment, centred `offset` metres to its left,
     * kept between the ends of its line. */
    const strip = (
      s0: number,
      s1: number,
      offset: number,
      width: number,
      color: THREE.Color,
      stands: Stands = false,
    ) => {
      if (Math.min(s1, to(offset, stands)) <= Math.max(s0, from(offset, stands))) return;
      const at = (s: number, o: number) => {
        const t = Math.min(Math.max(s, from(o, stands)), to(o, stands));
        return [ax + ux * t - uz * o, az + uz * t + ux * o];
      };
      const [lo, hi] = [offset - width / 2, offset + width / 2];
      quad([at(s0, hi), at(s1, hi), at(s0, lo), at(s1, lo)], color);
    };
    let gaps: number[][] | undefined;
    const solid = (
      offset: number,
      width: number,
      color: THREE.Color,
      stands: Stands = false,
      within: [number, number] = [-Infinity, Infinity],
    ) => {
      let [lo, end] = within;
      if (stands === true && sites?.length) {
        gaps ??= openings(sites, ax, az, ux, uz, length, sectionOf(cls)?.half);
        for (const [a, b] of gaps) {
          strip(lo, Math.min(a, end), offset, width, color, stands);
          lo = Math.max(lo, b);
        }
      }
      strip(lo, end, offset, width, color, stands);
      if (end < length || within[0] > 0) return;
      // The first of the two segments paints the corner they share.
      const outside = (angle: number, o: number) => Math.abs(angle) > MITRE_MAX && angle * o < 0;
      if (after && after.segment > segment && after.cls === cls && outside(turnB, offset))
        corner([bx, bz, ux, uz, turnB], offset, width, color);
      if (before && before.segment > segment && before.cls === cls && outside(turnA, offset))
        corner([ax, az, -before.x, -before.z, turnA], offset, width, color);
    };

    const point = (s: number, o: number): [number, number] => [
      ax + ux * s - uz * o,
      az + uz * s + ux * o,
    ];
    const dashes = (o: number, color: THREE.Color) => {
      const [opened, shut] = [opens(o), shuts(o)];
      const first = Math.floor((start + from(o)) / DASH_PERIOD);
      for (let k = first; k * DASH_PERIOD < start + to(o); k++) {
        const s0 = k * DASH_PERIOD - start;
        if (Math.min(s0 + DASH, shut) - Math.max(s0, opened) < SHORTEST_DASH) continue;
        strip(s0, s0 + DASH, o, LINE, color);
      }
    };
    draw({ cls, segment, start, length, stop, chain, from, to, point, strip, solid, dashes });
  }
}
