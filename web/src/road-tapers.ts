// Paint where a wide road narrows into the next one, display only: the lines along its kerbs and
// its middle lean over to those of the narrower road, whose own lines begin past the slope.
import * as THREE from 'three';
import { MARKINGS } from './palette.ts';
import { divides, isDesign, lookOf } from './road-designs.ts';
import { type Arm, along, type Junction, junctions, type Pt } from './road-junctions.ts';
import { isMain } from './road-widths.ts';

const LINE = 0.15;
const EDGE_IN = 0.2;
const DOUBLE_GAP = 0.2;
const WHITE = new THREE.Color(MARKINGS.edge);
const YELLOW = new THREE.Color(MARKINGS.centre);

/** The narrower of two roads that meet, and how far along it the slope between them goes. Only
 * where one is a design: the presets differ too little to need it. */
export function taper(j: Junction): { narrow: Arm; wide: Arm; length: number } | null {
  if (j.arms.length !== 2 || !j.arms.some((a) => isDesign(a.cls))) return null;
  const [a, b] = j.arms;
  const [narrow, wide, k] = a.half < b.half ? [a, b, 0] : [b, a, 1];
  // `at` is along the arm and along the next one, so the second corner has them the other way.
  const length = Math.max(j.corners[0].at[k], j.corners[1].at[1 - k]);
  return length > 0.5 ? { narrow, wide, length } : null;
}

/** Where traffic one way ends and the other begins, `[lo, hi]` metres left of the arm: apart if
 * something stands between. Null on a one-way road. */
function middle(a: Arm): [number, number] | null {
  const look = lookOf(a.cls);
  if (!look) return [0, 0];
  if (look.way) return null;
  const driven = look.strips.filter((s) => !divides(s.kind));
  const lo = Math.max(...driven.filter((s) => !s.back).map((s) => s.left));
  const hi = Math.min(...driven.filter((s) => s.back).map((s) => s.right));
  return a.pieces[0].outward ? [lo, hi] : [0 - hi, 0 - lo];
}

type Quad = (corners: Pt[], color: THREE.Color) => void;

export function paintTapers(segments: Float32Array, quad: Quad) {
  for (const j of junctions(segments)) {
    const t = taper(j);
    if (!t) continue;
    const { narrow, wide, length } = t;
    const lean = (from: number, to: number, color: THREE.Color) => {
      const [p, q, w] = [along(narrow, 0, from), along(narrow, length, to), LINE / 2];
      const run = Math.hypot(q[0] - p[0], q[1] - p[1]);
      const [nx, nz] = [(-(q[1] - p[1]) / run) * w, ((q[0] - p[0]) / run) * w];
      quad(
        [
          [p[0] + nx, p[1] + nz],
          [q[0] + nx, q[1] + nz],
          [p[0] - nx, p[1] - nz],
          [q[0] - nx, q[1] - nz],
        ],
        color,
      );
    };
    if (isMain(wide.cls))
      for (const s of [-1, 1]) lean(s * (wide.half - EDGE_IN), s * (narrow.half - EDGE_IN), WHITE);
    const [from, to] = [middle(wide), middle(narrow)];
    if (!from || !to) continue;
    // Seen from the narrower arm, the wide one's left is its right.
    const [lo, hi] = [0 - from[1], 0 - from[0]];
    const apart = (v: number, s: number) => v + (from[1] - from[0] < 0.1 ? s * DOUBLE_GAP : 0);
    const onto = (v: number, s: number) => v + (to[1] - to[0] < 0.1 ? s * DOUBLE_GAP : 0);
    lean(apart(lo, -1), onto(to[0], -1), YELLOW);
    lean(apart(hi, 1), onto(to[1], 1), YELLOW);
  }
}
