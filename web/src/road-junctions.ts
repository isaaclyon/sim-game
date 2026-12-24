// The shape of every place where roads meet, display only: the roads in order around it, where
// their kerbs meet, and an outline with rounded corners for the asphalt and the sidewalk. Paint
// (`road-crossings.ts`, `road-markings.ts`) measures from the same corners.
//
// Distances run along a road from the meeting point outward, offsets to its left looking out,
// so cars driving up to the junction are on the positive side.
import { setBays } from './bay-places.ts';
import { endKey, isCorner, type RoadEnd, roadEnds } from './road-bends.ts';
import { beyond, isMain, roadHalfWidth } from './road-widths.ts';

// `RoadClass` values, inlined so this module loads in Node tests without a bundler.
const ALLEY = 2;
const PEDESTRIAN = 6;

/** People walk this far outside the asphalt. */
export const WALK_OFFSET = 1;
/** How far out a junction may reach along a road, metres. */
const REACH = 45;
/** Kerbs round a corner from this far before the point where they would meet. */
const ROUND = 3;
const ALLEY_ROUND = 1.5;
const ROUND_STEPS = 6;
/** Two roads turning less than this from straight on share one kerb line, radians. */
const STRAIGHT_ON = Math.PI / 18;
/** A wide road narrows to the next one over this length per metre of difference. */
const TAPER = 5;
/** Radians per piece of an outer corner. */
const ARC_STEP = Math.PI / 24;

export type Pt = [number, number];

/** One straight piece of a road, seen from the junction. */
export interface Piece {
  segment: number;
  /** Whether the segment itself runs away from the junction. */
  outward: boolean;
  /** Metres from the junction to where it starts, and its own length. */
  start: number;
  length: number;
  x: number;
  z: number;
  ux: number;
  uz: number;
}

export interface Arm {
  cls: number;
  half: number;
  pieces: Piece[];
  /** Metres to the next junction, corner or dead end, at most `REACH` or past its mouth. */
  length: number;
  angle: number;
  /** Metres to where people cross it, from the sim, where a road wider than a main road meets
   * others; 0 elsewhere. */
  mouth: number;
}

/** The kerbs between an arm and the next one counterclockwise. */
export interface Corner {
  /** The roads run straight on, or away from each other: no kerb is broken here. */
  open: boolean;
  /** Where the kerbs meet, along the arm and along the next one. */
  at: [number, number];
  /** How far before that they start to round, metres. */
  round: number;
}

export interface Junction {
  x: number;
  z: number;
  /** Counterclockwise by angle. */
  arms: Arm[];
  /** `corners[i]` lies between `arms[i]` and the one after it. */
  corners: Corner[];
  /** The class its surface is drawn as. */
  cls: number;
  /** At a junction with lights, where the lines people walk beside the roads meet: they cross
   * straight on from there. The sim gives lights to four or more roads, one of them a main road. */
  walks: Corner[] | null;
}

const cache = new WeakMap<Float32Array, Junction[]>();
const mouths = new WeakMap<Float32Array, Float32Array>();
/** Paint keeps to the nearer half of an arm, so one with a mouth of its own is followed twice as
 * far as this much past it, metres: room for the solid lines at its stop line. */
const PAST_MOUTH = 20;

/** Keeps the sim's `mouths` and `bays` for these segments; call it before anything draws them. */
export function setMouths(segments: Float32Array, at: Float32Array, bays?: Float32Array) {
  mouths.set(segments, at);
  if (bays) setBays(segments, bays);
}

/** Every point where three or more roads meet, or two of different classes, from
 * `[ax, ay, bx, by, class]` per segment. Kept per snapshot, which is never written to. */
export function junctions(segments: Float32Array): Junction[] {
  const known = cache.get(segments);
  if (known) return known;
  const ends = roadEnds(segments);
  const out: Junction[] = [];
  for (const [key, at] of ends) {
    if (at.length < 2 || (at.length === 2 && at[0].cls === at[1].cls)) continue;
    const comma = key.indexOf(',');
    const [x, z] = [Number(key.slice(0, comma)), Number(key.slice(comma + 1))];
    const arms = at.map((e) => arm(segments, ends, e)).sort((a, b) => a.angle - b.angle);
    const lit = arms.length >= 4 && arms.some((a) => isMain(a.cls));
    const walks = lit ? cornersOf(arms, WALK_OFFSET) : null;
    out.push({ x, z, arms, corners: cornersOf(arms, 0), cls: surface(arms), walks });
  }
  cache.set(segments, out);
  return out;
}

/** Follows a road out from its end at a junction, through the pieces of a curve. */
function arm(segments: Float32Array, ends: Map<string, RoadEnd[]>, end: RoadEnd): Arm {
  const pieces: Piece[] = [];
  let length = 0;
  let next: RoadEnd | undefined = end;
  const [ax, az] = segments.subarray(end.segment * 5);
  const [bx, bz] = segments.subarray(end.segment * 5 + 2);
  const from = end.x * (bx - ax) + end.z * (bz - az) > 0 ? 0 : 1;
  const mouth = mouths.get(segments)?.[end.segment * 2 + from] ?? 0;
  const reach = mouth ? Math.max(REACH, 2 * (mouth + PAST_MOUTH)) : REACH;
  while (next && length < reach) {
    const i = next.segment * 5;
    const [ax, az, bx, bz] = segments.subarray(i, i + 4);
    const outward = next.x * (bx - ax) + next.z * (bz - az) > 0;
    const [x, z, fx, fz] = outward ? [ax, az, bx, bz] : [bx, bz, ax, az];
    const l = Math.hypot(bx - ax, bz - az);
    const { segment, x: ux, z: uz }: RoadEnd = next;
    pieces.push({ segment, outward, start: length, length: l, x, z, ux, uz });
    length += l;
    const at: RoadEnd[] = ends.get(endKey(fx, fz)) ?? [];
    next =
      at.length === 2 && at[0].cls === at[1].cls && !isCorner(at)
        ? at.find((e) => e.segment !== segment)
        : undefined;
  }
  const { cls, x, z } = end;
  const half = roadHalfWidth(cls);
  return { cls, half, pieces, length: Math.min(length, reach), angle: Math.atan2(z, x), mouth };
}

/** The class a junction's surface takes: that of a road running straight through, else of the
 * widest road, and paving where fewer than two roads with cars meet. */
function surface(arms: Arm[]): number {
  const driven = arms.filter((a) => a.cls !== PEDESTRIAN).length;
  if (driven < 2 && driven < arms.length) return PEDESTRIAN;
  const quiet = (a: Arm) => a.cls === ALLEY || a.cls === PEDESTRIAN;
  const rank = (a: Arm) => a.half * 2 - (quiet(a) ? 1 : 0);
  const best = arms.reduce((a, b) => (rank(b) > rank(a) ? b : a));
  if (arms.length === 3 && !arms.some((a) => a !== best && a.cls === best.cls)) {
    const [a, b] = arms.filter((o) => o !== best);
    if (a.cls === b.cls && !quiet(a) && straightOn(gap(a, b))) return a.cls;
  }
  return best.cls;
}

/** The angle counterclockwise from one arm to another, radians. */
export const gap = (a: Arm, b: Arm) => {
  const d = b.angle - a.angle;
  return d > 0 ? d : d + 2 * Math.PI;
};
export const straightOn = (angle: number) => Math.abs(angle - Math.PI) < STRAIGHT_ON;

const pieceAt = ({ pieces }: Arm, s: number) => {
  let k = 0;
  while (k < pieces.length - 1 && pieces[k + 1].start <= s) k++;
  return pieces[k];
};

/** The point `s` metres out along an arm, `o` metres to its left. */
export function along(a: Arm, s: number, o: number): Pt {
  const p = pieceAt(a, s);
  const d = s - p.start;
  return [p.x + p.ux * d - p.uz * o, p.z + p.uz * d + p.ux * o];
}

/** Where the left edge of `a`, `oa` metres out, crosses the right edge of `b`: how far along
 * each. Null if they run side by side. Curved arms are followed piece by piece. */
function meet(a: Arm, oa: number, b: Arm, ob: number): [number, number] | null {
  let [sa, sb] = [0, 0];
  const passes = a.pieces.length + b.pieces.length > 2 ? 4 : 1;
  for (let i = 0; i < passes; i++) {
    const [p, q] = [pieceAt(a, sa), pieceAt(b, sb)];
    const cross = p.ux * q.uz - p.uz * q.ux;
    if (Math.abs(cross) < 0.05) return null;
    const [ax, az] = along(a, sa, oa);
    const [bx, bz] = along(b, sb, -ob);
    const [dx, dz] = [bx - ax, bz - az];
    sa = Math.max(0, sa + (dx * q.uz - dz * q.ux) / cross);
    sb = Math.max(0, sb + (dx * p.uz - dz * p.ux) / cross);
  }
  return [sa, sb];
}

/** How far out an arm's left or right edge lies, `extra` metres outside its asphalt. */
export const armEdge = (a: Arm, extra: number, left: boolean) =>
  beyond(a.cls, extra, left === a.pieces[0].outward);

/** The corners between arms whose edges lie `extra` metres outside their asphalt. */
export function cornersOf(arms: Arm[], extra: number): Corner[] {
  return arms.map((a, i) => {
    const b = arms[(i + 1) % arms.length];
    const angle = gap(a, b);
    const open: Corner = { open: true, at: [0, 0], round: 0 };
    if (angle > Math.PI - STRAIGHT_ON) {
      // One kerb line, but a wide road narrows into the next.
      if (straightOn(angle)) {
        const taper = Math.abs(a.half - b.half) * TAPER;
        open.at = [a, b].map((o, k) =>
          o.half < [b, a][k].half ? Math.min(taper, o.length * 0.4) : 0,
        ) as [number, number];
      }
      return open;
    }
    const at = meet(a, armEdge(a, extra, true), b, armEdge(b, extra, false));
    // At a very sharp angle, or with the next junction close by, they part farther out than
    // this junction goes.
    if (!at || at[0] > a.length || at[1] > b.length)
      return {
        open: false,
        at: [Math.min(at?.[0] ?? 0, a.length), Math.min(at?.[1] ?? 0, b.length)],
        round: 0,
      };
    const paved = (a.cls === PEDESTRIAN) !== (b.cls === PEDESTRIAN);
    const base = paved ? 0 : a.cls === ALLEY || b.cls === ALLEY ? ALLEY_ROUND : ROUND;
    const round = Math.min(base, (a.length - at[0]) / 2, (b.length - at[1]) / 2);
    // Edges farther out turn round the same centre, so more tightly.
    return { open: false, at, round: Math.max(0, round - extra / Math.tan(angle / 2)) };
  });
}

/** The junction's outline, counterclockwise, with every road `extra` metres wider each side. */
export function outline({ x, z, arms, corners }: Junction, extra: number): Pt[] {
  const around = extra ? cornersOf(arms, extra) : corners;
  const out: Pt[] = [];
  arms.forEach((a, i) => {
    const b = arms[(i + 1) % arms.length];
    const { open, at, round } = around[i];
    const [ha, hb] = [armEdge(a, extra, true), armEdge(b, extra, false)];
    const n = arms.length;
    if (!open) {
      const p = along(a, at[0] + round, ha);
      const q = along(b, at[1] + round, -hb);
      out.push(p);
      if (round > 0) {
        const c = along(a, at[0], ha);
        for (let k = 1; k < ROUND_STEPS; k++) {
          const t = k / ROUND_STEPS;
          const [u, v, w] = [(1 - t) * (1 - t), 2 * t * (1 - t), t * t];
          out.push([u * p[0] + v * c[0] + w * q[0], u * p[1] + v * c[1] + w * q[1]]);
        }
      }
      out.push(q);
      return;
    }
    // Level with the corner across the road, then round the outside, from square to one road to
    // square to the next.
    const [before, after] = [around[(i + n - 1) % n], around[(i + 1) % n]];
    out.push(...kerb(a, at[0], before.at[1] + before.round, ha).reverse());
    const sweep = Math.max(0, gap(a, b) - Math.PI);
    const steps = Math.ceil(sweep / ARC_STEP - 1e-6);
    const r = Math.max(ha, hb);
    for (let k = 0; k <= steps; k++) {
      const t = a.angle + Math.PI / 2 + (steps ? (sweep * k) / steps : 0);
      out.push([x + Math.cos(t) * r, z + Math.sin(t) * r]);
    }
    out.push(...kerb(b, at[1], after.at[0] + after.round, -hb));
  });
  return out;
}

/** A road's edge from `from` metres out, or from its first bend, to `to`. */
function kerb(a: Arm, from: number, to: number, o: number): Pt[] {
  const stops = a.pieces.map((p) => p.start).filter((s) => s > from && s < to);
  if (from > 0) stops.unshift(from);
  if (to > from) stops.push(to);
  return stops.map((s) => along(a, s, o));
}
