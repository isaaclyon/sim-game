// Paint at the places where roads meet, display only: crosswalks where people cross at lights,
// stop and give-way lines where cars wait, bike lanes carried across, and a crossing where a
// pedestrian street meets cars. The sim decides who waits (ADR 0009); this follows its rules
// from the roads alone.
import * as THREE from 'three';
import { baysOf } from './bay-places.ts';
import { MARKINGS } from './palette.ts';
import { StripKind } from './protocol-designs.ts';
import { oneWay } from './road-arrows.ts';
import { arriving, lookOf } from './road-designs.ts';
import {
  type Arm,
  along,
  armEdge,
  gap,
  type Junction,
  junctions,
  type Pt,
  WALK_OFFSET,
} from './road-junctions.ts';
import { taper } from './road-tapers.ts';
import { isMain } from './road-widths.ts';

// `RoadClass` values, inlined so this module loads in Node tests without a bundler.
const ALLEY = 2;
const PEDESTRIAN = 6;
const BIKE_LANES = 7;

/** Middle of the stop line, metres from the junction: just ahead of a waiting car's nose. Its
 * centre waits 11.8 m out, the sim's `JUNCTION_RADIUS` and the setback behind it. */
export const STOP_LINE = 9.2;
const STOP_WIDTH = 0.4;
/** Both shrink on short roads, as `radius` in the sim's junctions does. */
const JUNCTION_RADIUS = 8;
const RADIUS_SHARE = 0.3;
/** From a waiting car's centre to the stop line. */
const NOSE = 2.6;
/** Lines on the road end this far short of a stop line. */
const STOP_GAP = 0.3;

/** A crosswalk's bars, from the line people walk: toward the junction and away. */
const WALK_IN = 0.9;
const WALK_OUT = 1.5;
const BAR = 0.5;
const BAR_PERIOD = 1.1;
/** Of the crossing a pedestrian street makes over a road. */
const PLAZA_HALF = 3.4;

const GIVE_WAY = { dash: 0.6, period: 1.1, width: 0.3 };
/** The line between lanes is solid this far back from a stop line. */
const SOLID = 16;
const DIVIDER = 3;
const LINE = 0.15;
const BIKE = { centre: 3.4, width: 1.2, dash: 1, period: 2 };

const WHITE = new THREE.Color(MARKINGS.edge);
const GREEN = new THREE.Color(MARKINGS.bike);

type Quad = (corners: Pt[], color: THREE.Color) => void;

const drives = (a: Arm) => a.cls !== PEDESTRIAN;
const sides = (j: Junction, a: Arm) => {
  const i = j.arms.indexOf(a);
  const n = j.arms.length;
  // To the left the corner with the next arm, to the right with the one before.
  const [left, right] = [j.corners[i], j.corners[(i + n - 1) % n]];
  return {
    left: { open: left.open, start: left.at[0] + left.round, by: j.arms[(i + 1) % n] },
    right: { open: right.open, start: right.at[1] + right.round, by: j.arms[(i + n - 1) % n] },
  };
};
const mix = (a: number, b: number, t: number) => a + (b - a) * t;

/** Where cars coming up `a` wait, by the middle of the line their noses are at, `o` metres to
 * its left. */
function stopLine(j: Junction, a: Arm, o: number): number {
  const radius = Math.min(JUNCTION_RADIUS, a.length * RADIUS_SHARE);
  const nose = a.mouth
    ? a.mouth + STOP_LINE - JUNCTION_RADIUS
    : (radius / JUNCTION_RADIUS) * (STOP_LINE + NOSE) - NOSE;
  const walk = crosswalk(j, a);
  // Never on a crosswalk, which runs far up a road that joins at a sharp angle.
  return walk ? Math.max(nose, walkLine(a, walk, o) + WALK_OUT + STOP_GAP + STOP_WIDTH / 2) : nose;
}

/** How far out a crosswalk is, `o` metres left of the middle of its road. */
const walkLine = (a: Arm, [right, left]: [number, number], o: number) => {
  const [l, r] = [armEdge(a, WALK_OFFSET, true), armEdge(a, WALK_OFFSET, false)];
  return mix(right, left, (o + r) / (l + r));
};

/** How far from the junction the line `o` metres left of arm `a` stops. */
export function trim(j: Junction, a: Arm, o: number): number {
  if (j.arms.length === 2) return taper(j)?.length ?? 0;
  if (j.walks && drives(a)) return stopLine(j, a, o) + STOP_WIDTH / 2 + STOP_GAP;
  const { left, right } = sides(j, a);
  // An alley only breaks the line along the kerb it opens.
  const kerb = Math.abs(o) > a.half - 0.5;
  const passes = (s: typeof left) =>
    s.open || (s.by.cls === ALLEY && a.cls !== ALLEY && !kerb && carriesOn(j, a));
  if (passes(left) && passes(right)) return 0;
  if (passes(left)) return o > 0.5 ? 0 : right.start;
  if (passes(right)) return o < -0.5 ? 0 : left.start;
  return mix(right.start, left.start, (o + a.half) / (2 * a.half));
}

/** How far from the junction what stands `o` metres left of the middle stops: clear of every way
 * across, or where people walk over it, at the far side of the crosswalk. */
export function mouth(j: Junction, a: Arm, o = 0, walked = false): number {
  const walk = walked && drives(a) ? crosswalk(j, a) : null;
  if (walk) return walkLine(a, walk, o) - WALK_IN - 0.3;
  if (j.arms.length === 2 || (j.walks && drives(a))) return trim(j, a, 0);
  const { left, right } = sides(j, a);
  return Math.max(left.open ? 0 : left.start, right.open ? 0 : right.start);
}

/** The arm of the same class that runs straight on from this one, if any. */
const carriesOn = (j: Junction, a: Arm) =>
  j.arms.find((b) => b !== a && b.cls === a.cls && Math.abs(gap(a, b) - Math.PI) < Math.PI / 12);

/** Where people cross arm `a`, along its right and left kerbs: straight on from the sidewalks of
 * the roads beside it. Null without lights, or if no
 * road is there to walk on from. */
function crosswalk(j: Junction, a: Arm): [number, number] | null {
  const i = j.arms.indexOf(a);
  const n = j.arms.length;
  if (!j.walks) return null;
  const [left, right] = [j.walks[i], j.walks[(i + n - 1) % n]];
  if (left.open && right.open) return null;
  const l = left.open ? right.at[1] : left.at[0];
  const r = right.open ? left.at[0] : right.at[1];
  return Math.max(l, r) + WALK_OUT + STOP_WIDTH < a.length ? [r, l] : null;
}

/** Whether cars drive up `a` toward the junction. */
function arrives(a: Arm): boolean {
  const way = oneWay(a.cls);
  return way ? way > 0 !== a.pieces[0].outward : drives(a);
}

/** The stretch a stop line covers and the lines between the lanes behind it, metres left. */
function waits(segments: Float32Array, a: Arm): { span: [number, number]; between: number[] } {
  const look = lookOf(a.cls);
  if (!look)
    return {
      span: [oneWay(a.cls) ? 0.4 - a.half : 0.3, a.half - 0.4],
      between: isMain(a.cls) ? [DIVIDER] : oneWay(a.cls) ? [0] : [],
    };
  const lanes = arriving(look, a.pieces[0].outward, [StripKind.Car, StripKind.Bus, StripKind.Bike]);
  // The turn lanes that come here too (ADR 0095).
  const { segment, outward } = a.pieces[0];
  for (const s of look.strips)
    if (baysOf(segments, segment, look, s).some((b) => b.back === outward))
      lanes.push(outward ? [s.right, s.left] : [-s.left, -s.right]);
  lanes.sort((x, y) => x[0] - y[0]);
  const between = lanes.slice(1).map(([lo]) => lo);
  return { span: [lanes[0][0] + 0.3, lanes[lanes.length - 1][1] - 0.3], between };
}

/** Signal posts that would stand on the asphalt, `[x, y, new x, new y]` each. The sim puts every
 * post at the arm's mouth and `side` metres right of its road, or beside its asphalt if that is
 * wider, but where another road joins at a sharp angle that is in its mouth; those move back to
 * the kerb beside their stop line. */
export function movedPosts(segments: Float32Array, side: number): number[][] {
  const out: number[][] = [];
  for (const j of junctions(segments))
    for (const a of j.walks ? j.arms : []) {
      const { open, start } = sides(j, a).left;
      const from = a.mouth || Math.min(JUNCTION_RADIUS, a.length * RADIUS_SHARE);
      if (open || start <= from + 1 || !arrives(a)) continue;
      const to = Math.min(Math.max(start, stopLine(j, a, a.half)), a.length);
      const post = Math.max(side, a.half);
      out.push([...along(a, from, post), ...along(a, to, post)]);
    }
  return out;
}

/** Paints every junction of `[ax, ay, bx, by, class]` per segment. */
export function paintCrossings(segments: Float32Array, quad: Quad) {
  for (const j of junctions(segments)) {
    if (j.arms.length < 3) continue;
    const plaza = paintPlaza(j, quad);
    const lit = !!j.walks;
    for (const a of j.arms) {
      if (!drives(a) || a.length < 4) continue;
      const stop = (o: number) => stopLine(j, a, o);
      const near = plaza ? null : crosswalk(j, a);
      if (near) bars(a, near, quad);
      if (!arrives(a) || stop(0) * 2 > a.length) continue;
      const {
        span: [lo, hi],
        between,
      } = waits(segments, a);
      if (lit) {
        across(a, stop(lo), stop(hi), lo, hi, STOP_WIDTH, quad);
        for (const o of between)
          lengthwise(a, stop(o), Math.min(stop(o) + SOLID, a.length / 2), o, quad);
      } else if (!isMain(a.cls) && a.cls !== ALLEY && j.arms.some((b) => isMain(b.cls))) {
        const at = (o: number) => Math.max(stop(o), trim(j, a, o) + 0.2);
        for (let o = lo; o + GIVE_WAY.dash <= hi + 0.01; o += GIVE_WAY.period)
          across(a, at(o), at(o + GIVE_WAY.dash), o, o + GIVE_WAY.dash, GIVE_WAY.width, quad);
      }
    }
    carryBikes(j, !plaza, quad);
  }
}

/** A bar across the road from offset `lo` at `s0` metres out to `hi` at `s1`. */
function across(a: Arm, s0: number, s1: number, lo: number, hi: number, width: number, quad: Quad) {
  const w = width / 2;
  quad(
    [along(a, s1 - w, hi), along(a, s1 + w, hi), along(a, s0 - w, lo), along(a, s0 + w, lo)],
    WHITE,
  );
}

/** A solid line between lanes, following a curve. */
function lengthwise(a: Arm, from: number, to: number, o: number, quad: Quad) {
  for (const p of a.pieces) {
    const [s0, s1] = [Math.max(from, p.start), Math.min(to, p.start + p.length)];
    if (s1 <= s0) continue;
    const at = (s: number, side: number): Pt => {
      const d = s - p.start;
      return [p.x + p.ux * d - p.uz * side, p.z + p.uz * d + p.ux * side];
    };
    const [l, r] = [o + LINE / 2, o - LINE / 2];
    quad([at(s0, l), at(s1, l), at(s0, r), at(s1, r)], WHITE);
  }
}

/** The bars of a crosswalk over arm `a`, along the way cars go. */
function bars(a: Arm, walk: [number, number], quad: Quad) {
  const count = Math.floor((2 * a.half - 0.3) / BAR_PERIOD);
  for (let k = 0; k < count; k++) {
    const o = (k - (count - 1) / 2) * BAR_PERIOD;
    const s = (side: number) => walkLine(a, walk, side);
    const [r, l] = [o - BAR / 2, o + BAR / 2];
    quad(
      [
        along(a, s(l) - WALK_IN, l),
        along(a, s(l) + WALK_OUT, l),
        along(a, s(r) - WALK_IN, r),
        along(a, s(r) + WALK_OUT, r),
      ],
      WHITE,
    );
  }
}

/** Where a pedestrian street meets one road with cars, people cross it on the street's own
 * line: bars over the road, as wide as the paving. True if painted. */
function paintPlaza(j: Junction, quad: Quad): boolean {
  const cars = j.arms.filter(drives);
  if (cars.length !== 2 || cars.length === j.arms.length) return false;
  const [a, b] = cars;
  if (Math.abs(gap(a, b) - Math.PI) > Math.PI / 12) return false;
  const half = Math.min(a.half, b.half);
  const count = Math.floor((2 * half - 0.3) / BAR_PERIOD);
  for (let k = 0; k < count; k++) {
    const o = (k - (count - 1) / 2) * BAR_PERIOD;
    const [r, l] = [o - BAR / 2, o + BAR / 2];
    quad(
      [
        along(b, PLAZA_HALF, -l),
        along(a, PLAZA_HALF, l),
        along(b, PLAZA_HALF, -r),
        along(a, PLAZA_HALF, r),
      ],
      WHITE,
    );
  }
  return true;
}

/** The middle of the bike lane that comes up arm `a`, or leaves by it; null for none. */
function bikeLane(a: Arm, comes: boolean): number | null {
  if (a.cls === BIKE_LANES) return comes ? BIKE.centre : -BIKE.centre;
  const look = lookOf(a.cls);
  const outward = a.pieces[0].outward === comes;
  const lane = look && arriving(look, outward, [StripKind.Bike])[0];
  return lane ? ((comes ? 1 : -1) * (lane[0] + lane[1])) / 2 : null;
}

/** Green dashes joining the bike lanes of a street that runs straight through. */
function carryBikes(j: Junction, crossed: boolean, quad: Quad) {
  for (const a of j.arms) {
    const from = bikeLane(a, true);
    const b = from === null ? undefined : carriesOn(j, a);
    const to = b ? bikeLane(b, false) : null;
    if (!b || from === null || to === null) continue;
    // Each arm paints the side its own cars come up on.
    const inner = (arm: Arm, o: number) => {
      const walk = crossed ? crosswalk(j, arm) : null;
      return walk ? Math.min(...walk) - WALK_IN - 0.2 : trim(j, arm, o);
    };
    const p = along(a, inner(a, from), from);
    const q = along(b, inner(b, to), to);
    const [dx, dz] = [q[0] - p[0], q[1] - p[1]];
    const length = Math.hypot(dx, dz);
    const [ux, uz] = [dx / length, dz / length];
    const count = Math.floor((length - 0.5) / BIKE.period);
    const w = BIKE.width / 2;
    for (let k = 0; k < count; k++) {
      const s = length / 2 + (k - (count - 1) / 2) * BIKE.period - BIKE.dash / 2;
      const at = (d: number, o: number): Pt => [p[0] + ux * d - uz * o, p[1] + uz * d + ux * o];
      quad([at(s, w), at(s + BIKE.dash, w), at(s, -w), at(s + BIKE.dash, -w)], GREEN);
    }
  }
}
