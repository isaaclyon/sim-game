// Trees in the gardens of homes and small shops. They are most of a city's greenery, as ordinary
// streets have few of their own, so unlike the rest of a garden they are drawn zoomed out too.
import * as THREE from 'three';
import { type Building, houseDoorAt, seeded } from '../building-kit/kit.ts';
import type { MeshBuilder } from '../building-kit/mesh.ts';
import { area, type Edge, edge, inside, type Pt } from '../building-kit/polygon.ts';
import { TREES } from '../palette.ts';
import { Zone } from '../protocol.ts';
import { cactusGardens, gardenCactus } from '../scenery/cactus.ts';
import type { Clearance } from '../scenery/clearance.ts';
import { rectangle } from './placement.ts';

const SEED = 0x7ee5;
const bark = new THREE.Color(0x8a6f50);
const leaves = TREES.garden.map((c) => new THREE.Color(c));
/** Widest crown, and how far a trunk keeps from walls, fences and paths so that it fits. */
const CROWN = 2;
const ROOM = CROWN + 0.2;
/** From the asphalt: the crown stays off the sidewalk. */
const ROAD_ROOM = 4.6;
const OCTAGON = Array.from({ length: 8 }, (_, i): Pt => {
  const a = (i / 4) * Math.PI;
  return [Math.cos(a), Math.sin(a)];
});
const APART = 4.6;
/** One tree for this much open ground, square metres. */
const GROUND = 110;
const MOST = 5;
const TRIES = 5;

/** What a tree must leave free: ways in, and the furniture behind the building. */
function kept(b: Building, front: Edge): Pt[][] {
  const back = edge(b.ring, (b.front + Math.floor(b.ring.length / 2)) % b.ring.length);
  const rear = rectangle(back, back.L / 2, 2.6, Math.min(back.L, 10), 5.2);
  if (b.zone === Zone.CommercialLow) {
    const side = edge(b.ring, (b.front + 1) % b.ring.length);
    // Shops are paved or parked on all along the front, with a bay at the side.
    return [
      rectangle(front, front.L / 2, 30, front.L, 60),
      rectangle(side, side.L * 0.7, 4, 2.8, 5),
      rear,
    ];
  }
  if (b.zone === Zone.ResidentialLow || b.zone === Zone.Plex)
    return [rectangle(front, houseDoorAt(b), 30, 1.6, 60), rear];
  return [rectangle(front, front.L / 2, 30, Math.min(5.5, front.L), 60)];
}

/** Whether `p` is at least `room` metres from every side of `ring`. */
function clearOf(p: Pt, ring: Pt[], room: number): boolean {
  for (let i = 0; i < ring.length; i++) {
    const [a, b] = [ring[i], ring[(i + 1) % ring.length]];
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy || 1);
    const u = Math.max(0, Math.min(1, t));
    if (Math.hypot(p[0] - a[0] - dx * u, p[1] - a[1] - dy * u) < room) return false;
  }
  return true;
}

/**
 * Plants the garden and returns the ground its trees take, for everything placed later. The same
 * trees stand at every zoom and however well the home is kept: only the lot decides.
 */
export function yardTrees(
  mb: MeshBuilder,
  lot: Pt[],
  b: Building,
  roads: Clearance,
  drive: Pt[] | null,
  far: boolean,
): Pt[][] {
  const rand = seeded(b.ring, SEED);
  const open = Math.abs(area(lot)) - Math.abs(area(b.ring));
  // Some gardens are leafier than others.
  const want = Math.round(Math.min(MOST, open / GROUND) * (0.3 + 0.7 * rand()));
  if (want < 1) return [];
  const avoid = [b.ring, ...kept(b, edge(b.ring, b.front)), ...roads.parksNear(lot)];
  if (drive) avoid.push(drive);
  const [xs, ys] = [lot.map((p) => p[0]), lot.map((p) => p[1])];
  const [x0, y0] = [Math.min(...xs), Math.min(...ys)];
  const [w, d] = [Math.max(...xs) - x0, Math.max(...ys) - y0];
  const trees: Pt[] = [];
  for (let k = 0; k < want * TRIES && trees.length < want; k++) {
    const p: Pt = [x0 + rand() * w, y0 + rand() * d];
    if (!inside(p, lot) || !clearOf(p, lot, ROOM)) continue;
    if (trees.some((t) => Math.hypot(t[0] - p[0], t[1] - p[1]) < APART)) continue;
    if (avoid.some((ring) => inside(p, ring) || !clearOf(p, ring, ROOM))) continue;
    if (roads.roadGap(...p) < ROAD_ROOM) continue;
    trees.push(p);
  }
  const plant = cactusGardens() ? gardenCactus : broadleaf;
  for (const p of trees) plant(mb, p, seeded([p], SEED), far);
  return trees.map(([x, y]) => OCTAGON.map(([u, v]): Pt => [x + u * CROWN, y + v * CROWN]));
}

/** A round crown on a trunk; far away a single squat shape of the same size. */
function broadleaf(mb: MeshBuilder, c: Pt, rand: () => number, far: boolean) {
  const scale = 0.75 + rand() * 0.25;
  const r = CROWN * scale;
  const trunk = 1.7 + rand() * 0.7;
  const leaf = leaves[Math.floor(rand() * leaves.length)];
  if (far) {
    mb.cylinder(c, trunk, r, r * 1.7, 5, leaf, r * 0.4);
    return;
  }
  mb.cylinder(c, 0, 0.2, trunk + 0.3, 5, bark);
  mb.cylinder(c, trunk, r * 0.55, r * 0.6, 7, leaf, r);
  mb.cylinder(c, trunk + r * 0.6, r, r * 0.6, 7, leaf, r * 0.85);
  mb.cylinder(c, trunk + r * 1.2, r * 0.85, r * 0.55, 7, leaf, r * 0.3);
}
