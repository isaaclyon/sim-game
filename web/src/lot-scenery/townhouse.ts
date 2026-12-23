// Ground around a townhouse (ADR 0076): a paved front area behind iron railings, a path to the
// stoop, and a fenced garden behind. Neighbours share their side lines, so each lot draws half
// of a fence's thickness and one side's railings, and together they make one of each.

import * as THREE from 'three';
import { type Building, seeded } from '../building-kit/kit.ts';
import type { MeshBuilder } from '../building-kit/mesh.ts';
import { depthBehind } from '../building-kit/parts.ts';
import { along, clip, edge, inside, obb, type Pt } from '../building-kit/polygon.ts';
import { roofed, roofPlanes } from '../building-kit/roof.ts';
import { STOOP, STOOP_WIDTH, stoopAt } from '../building-kit/townhouses.ts';
import type { Clearance } from '../scenery/clearance.ts';
import { behindPavement } from './boundary.ts';
import { YardBuilder } from './fences.ts';
import { fits, meetsAny, rectangle, sides } from './placement.ts';
import { planting } from './planting.ts';
import { tree } from './props.ts';

const paving = new THREE.Color(0xc3b8a6);
const flags = new THREE.Color(0xb4a996);
const iron = new THREE.Color(0x33373a);
const timber = new THREE.Color(0x9b7f5c);
/** Sheds: darker than the fence they stand by, under a roof that shows from above. */
const shed = new THREE.Color(0x7d6a55);
const shingles = new THREE.Color(0x8d8f8c);
const board = new THREE.Color(0xa88c68);
const soil = new THREE.Color(0x76644c);
const greens = [0x56794d, 0x668a55, 0x4c7049];
const flowers = [0xc88791, 0xe0c077, 0xb4a0c7, 0xe6e0d4];
const FENCE = 1.6;
const RAIL = 0.95;

const mix = (a: Pt, b: Pt, t: number): Pt => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];

export function townhouseGeometry(
  mb: MeshBuilder,
  surface: MeshBuilder,
  lot: Pt[],
  b: Building,
  roads: Clearance,
) {
  const rand = seeded(b.ring, 0x79617264);
  const front = edge(b.ring, b.front);
  const depth = (p: Pt) => depthBehind(front, p);
  const back = Math.max(...b.ring.map(depth));
  const line = behindPavement(lot, roads);
  const door = stoopAt(b);
  // One straight cut, so a slightly concave lot still gives one clean piece.
  const area = clip(line, (p) => -depth(p));
  if (area.length >= 3) surface.poly(area, 0, paving);
  if (surface.far) return;
  const parks = roads.parksNear(lot);
  const occupied: Pt[][] = [b.ring, ...parks];
  occupied.push(rectangle(front, door, STOOP, STOOP_WIDTH + 0.2, STOOP * 2));

  /** Runs `draw` on the stretch of `pq` that is `lo` to `hi` metres behind the front wall. */
  const between = (p: Pt, q: Pt, lo: number, hi: number, draw: (a: Pt, b: Pt) => void) => {
    const [dp, dq] = [depth(p), depth(q)];
    let [t0, t1] = [0, 1];
    if (Math.abs(dq - dp) < 1e-6) {
      if (dp < lo || dp > hi) return;
    } else {
      const [a, c] = [(lo - dp) / (dq - dp), (hi - dp) / (dq - dp)];
      t0 = Math.max(0, Math.min(a, c));
      t1 = Math.min(1, Math.max(a, c));
    }
    if (t1 - t0 <= 1e-3) return;
    const a = mix(p, q, t0),
      b = mix(p, q, t1);
    if (!parks.some((ring) => inside(a, ring) || meetsAny(a, b, sides(ring)))) draw(a, b);
  };
  for (let i = 0; i < line.length; i++) {
    const [p, q] = [line[i], line[(i + 1) % line.length]];
    const e = edge(line, i);
    const toward = e.n[0] * front.n[0] + e.n[1] * front.n[1];
    const street = p !== lot[i] && q !== lot[(i + 1) % lot.length] && moved(lot, line, i);
    // Behind the house a board fence, half of it on each side of the line.
    between(p, q, back + 0.02, 1e4, (a, c) => {
      if (b.care === -1) {
        fence(mb, a, mix(a, c, 0.38), e.n);
        fence(mb, mix(a, c, 0.49), c, e.n);
      } else fence(mb, a, c, e.n);
    });
    if (street && toward < 0.7)
      between(p, q, -1e4, back + 0.02, (a, c) => railing(mb, a, c, e.n, null));
    else if (toward >= 0.7) {
      const gate = along(front, door);
      between(p, q, -1e4, 0, (a, c) => railing(mb, a, c, e.n, gate));
    } else if (toward > -0.7 && e.n[0] * front.u[0] + e.n[1] * front.u[1] > 0)
      between(p, q, -1e4, 0, (a, c) => railing(mb, a, c, e.n, null));
  }

  const place = (shape: Pt[], draw: () => void) => {
    if (!fits(shape, line, occupied, roads)) return false;
    draw();
    occupied.push(shape);
    return true;
  };
  planting(mb, b.care, front, place);
  const green = () => new THREE.Color(greens[Math.floor(rand() * greens.length)]);
  const bloom = new THREE.Color(flowers[Math.floor(rand() * flowers.length)]);
  // The front area: a clipped hedge or a bed under the windows, sometimes pots.
  const room = door - STOOP_WIDTH / 2 - 0.5;
  if (!b.care && room > 1.2) {
    const shape = rectangle(front, 0.3 + room / 2, 1.25, room - 0.2, 0.7);
    const kind = rand();
    place(shape, () => {
      if (kind < 0.45) mb.prism(shape, 0, 0.75, green(), true);
      else {
        mb.prism(shape, 0, 0.14, soil, true);
        const n = Math.max(2, Math.floor(room / 0.7));
        for (let k = 0; k < n; k++) {
          const c = along(front, 0.3 + ((k + 0.5) * room) / n, 1.25);
          mb.cylinder(c, 0.14, 0.24, 0.42, 5, green(), 0.15);
          if (kind < 0.8) mb.cylinder(c, 0.56, 0.16, 0.14, 5, bloom, 0.1);
        }
      }
    });
  }

  // The garden: a terrace by the back wall, then planting, and sometimes a shed at the end.
  const rear = edge(b.ring, rearEdge(b, front.n));
  const mid = rear.L / 2;
  const deep = Math.max(...line.map(depth)) - back;
  const terrace = rectangle(rear, mid, 1.7, Math.max(2, rear.L - 0.7), 3);
  place(terrace, () => {
    surface.poly(terrace, 0, flags);
    if (rand() < 0.6) {
      mb.prism(rectangle(rear, mid, 1.9, 1.3, 0.8), 0.6, 0.7, board, true);
      mb.prism(rectangle(rear, mid, 1.9, 0.2, 0.2), 0, 0.6, iron, true);
      for (const s of [-0.95, 0.95])
        mb.prism(rectangle(rear, mid + s, 1.9, 0.4, 0.4), 0, 0.42, timber, true);
    }
  });
  if (deep > 9) {
    const c = rectangle(rear, rear.L * 0.3, deep - 1.9, 2, 1.7);
    if (rand() < 0.35)
      place(c, () => {
        roofed(mb, c, 0, roofPlanes('gable', obb(c), 1.8, 30), shed, shingles, 0.15);
      });
  }
  for (let out = 6; out < deep - 1.5; out += 4 + 4 * rand()) {
    const s = rear.L * (0.36 + 0.28 * rand());
    if (rand() < 0.5) {
      place(rectangle(rear, s, out, 3.4, 3.4), () => tree(mb, along(rear, s, out), rand));
      continue;
    }
    const edgeAt = rand() < 0.5 ? 0.85 : rear.L - 0.85;
    const bed = rectangle(rear, edgeAt, out, 0.9, 3);
    place(bed, () => {
      surface.poly(bed, 0, soil);
      for (const d of [-1, -0.3, 0.4, 1.1]) {
        const at = along(rear, edgeAt, out + d);
        mb.cylinder(at, 0, 0.32, 0.5, 5, green(), 0.18);
        if (b.care !== -1 && rand() < 0.5) mb.cylinder(at, 0.5, 0.15, 0.13, 5, bloom, 0.1);
      }
    });
  }
}

/** Whether side `i` was pulled back behind a pavement as a whole. */
function moved(lot: Pt[], line: Pt[], i: number) {
  const e = edge(lot, i);
  const mid = mix(line[i], line[(i + 1) % line.length], 0.5);
  return depthBehind(e, mid) > 0.5;
}

/** The footprint edge that looks most directly away from the street. */
function rearEdge(b: Building, n: Pt) {
  let best = b.front;
  let score = Infinity;
  for (let i = 0; i < b.ring.length; i++) {
    const e = edge(b.ring, i);
    const d = (e.n[0] * n[0] + e.n[1] * n[1]) * Math.min(e.L, 4);
    if (d < score) [best, score] = [i, d];
  }
  return best;
}

/** Boards just inside the line. The neighbour's match, so the two read as one fence. */
function fence(mb: MeshBuilder, a: Pt, b: Pt, n: Pt) {
  const at = (p: Pt, d: number): Pt => [p[0] - n[0] * d, p[1] - n[1] * d];
  if (Math.hypot(b[0] - a[0], b[1] - a[1]) < 0.1) return;
  mb.prism([at(a, 0.01), at(a, 0.06), at(b, 0.06), at(b, 0.01)].reverse(), 0, FENCE, board, true);
  const cap = [at(a, 0), at(a, 0.09), at(b, 0.09), at(b, 0)].reverse();
  mb.prism(cap, FENCE, FENCE + 0.07, timber, true);
}

/** Iron bars between two rails, left open in front of the stoop. */
function railing(mb: MeshBuilder, a: Pt, b: Pt, n: Pt, gate: Pt | null) {
  const L = Math.hypot(b[0] - a[0], b[1] - a[1]);
  if (L < 0.3) return;
  const u: Pt = [(b[0] - a[0]) / L, (b[1] - a[1]) / L];
  const at = (s: number, d: number): Pt => [a[0] + u[0] * s - n[0] * d, a[1] + u[1] * s - n[1] * d];
  let runs: [number, number][] = [[0.03, L - 0.03]];
  if (gate) {
    const s = (gate[0] - a[0]) * u[0] + (gate[1] - a[1]) * u[1];
    const half = STOOP_WIDTH / 2;
    runs = [
      [0.03, Math.min(L - 0.03, s - half)],
      [Math.max(0.03, s + half), L - 0.03],
    ];
  }
  for (const [s0, s1] of runs) {
    if (s1 - s0 < 0.25) continue;
    for (const y of [0.16, RAIL - 0.1])
      mb.prism([at(s0, 0.13), at(s1, 0.13), at(s1, 0.08), at(s0, 0.08)], y, y + 0.05, iron, true);
    const bars = Math.max(1, Math.round((s1 - s0) / 0.3));
    for (let k = 0; k <= bars; k++) {
      const post = k === 0 || k === bars;
      const c = at(s0 + ((s1 - s0) * k) / bars, 0.105);
      const r = post ? 0.05 : 0.022;
      const h = post ? RAIL + 0.12 : RAIL;
      if (mb instanceof YardBuilder)
        mb.posts.add([c[0] - r, c[1] - r], [c[0] + r, c[1] + r], c, h, iron);
      else mb.cylinder(c, 0, r, h, 4, iron);
    }
  }
}
