// Boundaries enclose a property before loose props are placed. Only real obstructions
// (buildings, public spaces, roads and the entrance) cut openings; random choice never removes a side.
import * as THREE from 'three';
import type { MeshBuilder } from '../building-kit/mesh.ts';
import { inside, offset, type Pt } from '../building-kit/polygon.ts';
import type { Clearance } from '../scenery/clearance.ts';
import { board, YardBuilder } from './fences.ts';
import { fitter, meetsAny, ROAD_GAP, sides } from './placement.ts';

const hedge = new THREE.Color(0x56794d);
const steel = new THREE.Color(0x737d80);
const white = new THREE.Color(0xeee9dc);
const block = new THREE.Color(0xa39d92);
export type BoundaryStyle = 'hedge' | 'metal' | 'picket' | 'wall' | 'none' | 'broken';
const mix = (a: Pt, b: Pt, t: number): Pt => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];

/** Pavements are this wide, metres, as in renderer.ts. A lot's outline runs to the asphalt. */
const PAVEMENT = 2;

/** The lot with its sides along roads moved back behind the pavement. */
export function behindPavement(lot: Pt[], roads: Clearance): Pt[] {
  const n = lot.length;
  const gap = (p: Pt) => roads.roadGap(p[0], p[1]);
  const back = lot.map((a, i) => {
    const b = lot[(i + 1) % n];
    const side = [a, mix(a, b, 0.5), b].map(gap);
    // A side that only ends at the road runs away from it.
    return Math.max(...side) < 1 ? PAVEMENT - Math.min(...side) : 0;
  });
  if (!back.some(Boolean)) return lot;
  return lot.map((p, i) => {
    const h = (i + n - 1) % n;
    const [d, e] = [back[h], back[i]];
    if (!d && !e) return p;
    const [a, b] = [inward(lot[h], p), inward(p, lot[(i + 1) % n])];
    // Where the two moved sides meet; nearly straight corners move straight back.
    const det = a[0] * b[1] - a[1] * b[0];
    const far = Math.max(d, e);
    if (Math.abs(det) < 0.2) return [p[0] + b[0] * far, p[1] + b[1] * far];
    return [p[0] + (d * b[1] - e * a[1]) / det, p[1] + (e * a[0] - d * b[0]) / det];
  });
}

/** The unit normal into a counter-clockwise ring from its side `ab`. */
function inward(a: Pt, b: Pt): Pt {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const length = Math.hypot(dx, dy) || 1;
  return [-dy / length, dx / length];
}

/** Joined strips share their corner points, including at angled and concave corners. */
export function boundary(
  mb: MeshBuilder,
  lot: Pt[],
  obstacles: Pt[][],
  roads: Clearance,
  style: BoundaryStyle,
): Pt[][] {
  if (style === 'none') return [];
  const line = behindPavement(lot, roads);
  const outer = offset(line, -0.2);
  const inner = offset(line, -0.65);
  const reserved: Pt[][] = [];
  // When a strip's long side lies wholly on one road or inside an obstacle, no smaller piece of
  // that strip could fit either. An obstacle holds the whole side if it holds both ends and the
  // side meets none of its walls; even a touch counts, since a side may leave a concave
  // obstacle through one corner and return through another.
  const walls = obstacles.map(sides);
  const blocked = (p: Pt, q: Pt) =>
    roads.holds(p, q, ROAD_GAP) ||
    obstacles.some((ring, k) => inside(p, ring) && inside(q, ring) && !meetsAny(p, q, walls[k]));
  for (let i = 0; i < lot.length; i++) {
    const j = (i + 1) % lot.length;
    const length = Math.hypot(lot[j][0] - lot[i][0], lot[j][1] - lot[i][1]);
    const strip = (a: number, b: number): Pt[] => [
      mix(outer[i], outer[j], a),
      mix(outer[i], outer[j], b),
      mix(inner[i], inner[j], b),
      mix(inner[i], inner[j], a),
    ];
    const runs: [number, number][] = [];
    // Every piece lies within the whole strip, so what it could touch is found once.
    const fits = fitter(strip(0, 1), lot, obstacles, roads);
    const cut = (a: number, b: number) => {
      const shape = strip(a, b);
      if (fits(shape)) {
        const last = runs.at(-1);
        if (last && Math.abs(last[1] - a) < 1e-8) last[1] = b;
        else runs.push([a, b]);
        return;
      }
      if ((b - a) * length < 0.2) return;
      if (blocked(shape[0], shape[1]) || blocked(shape[3], shape[2])) return;
      const middle = (a + b) / 2;
      cut(a, middle);
      cut(middle, b);
    };
    cut(0, 1);
    for (const [a, b] of runs) {
      const shape = strip(a, b);
      reserved.push(shape);
      if (style === 'hedge') mb.prism(shape, 0, 0.9, hedge, true);
      else if (style === 'wall') mb.prism(shape, 0, 2.1, block, true);
      else fence(mb, shape, style === 'picket' || style === 'broken', style === 'broken');
    }
  }
  return reserved;
}

/** Open panels share solid posts and rails. Pickets have pointed, two-sided board faces. */
function fence(mb: MeshBuilder, strip: Pt[], picket: boolean, broken: boolean) {
  const [a, b] = [mix(strip[0], strip[3], 0.5), mix(strip[1], strip[2], 0.5)];
  const length = Math.hypot(b[0] - a[0], b[1] - a[1]);
  if (length < 0.1) return;
  const n: Pt = [-(b[1] - a[1]) / length, (b[0] - a[0]) / length];
  const side = (p: Pt, d: number): Pt => [p[0] + n[0] * d, p[1] + n[1] * d];
  const rail = [side(a, -0.04), side(b, -0.04), side(b, 0.04), side(a, 0.04)];
  const color = broken ? new THREE.Color(0x9b835f) : picket ? white : steel;
  for (const h of broken ? [0.33] : picket ? [0.3, 0.7] : [0.45, 1.65])
    mb.prism(rail, h, h + 0.08, color, true);
  const bars = Math.max(1, Math.ceil(length / (picket ? 0.5 : 0.7)));
  const u: Pt = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
  for (let k = 0; k <= bars; k++) {
    const c = mix(a, b, k / bars);
    const post = k === 0 || k === bars || k % (picket ? 5 : 4) === 0;
    if (broken && !post && (k % 7 === 1 || k % 7 === 2)) continue;
    if (!picket || post) {
      // Upright cylinders keep their full footprint inside the reserved boundary strip.
      const radius = post ? 0.065 : 0.025;
      const height = picket ? 1.08 : post ? 1.85 : 1.73;
      if (mb instanceof YardBuilder) {
        mb.posts.add(
          [c[0] - radius, c[1] - radius],
          [c[0] + radius, c[1] + radius],
          c,
          height,
          color,
        );
      } else mb.cylinder(c, 0, radius, height, 4, color);
    } else {
      // Flat boards avoid six box faces per picket. Both sides are visible; rails give depth.
      const w = Math.min(0.09, length / bars / 3);
      const left: Pt = [c[0] - u[0] * w, c[1] - u[1] * w];
      const right: Pt = [c[0] + u[0] * w, c[1] + u[1] * w];
      if (mb instanceof YardBuilder)
        mb.boards.add(left, right, c, broken && k % 3 === 0 ? 0.6 : 1, color);
      else board(mb, left, right, c, n, color);
    }
  }
}
