// Houses that join the mix on hot, arid maps (ADR 0102): thick earth walls, flat roofs behind
// parapets, shaded porches and courts. They stand as well on concave footprints as on others,
// except where one falls back to plain adobe.
import * as THREE from 'three';
import { arcade, beamEnds, fins, mudBlock, on, postsAt, setBack, slab } from './details.ts';
import { door, windows } from './facade.ts';
import { garageEnd, home, houseDoorAt } from './houses.ts';
import type { MeshBuilder } from './mesh.ts';
import {
  type Archetype,
  type Building,
  frontBox,
  type Part,
  pick,
  roomFor,
  turn,
} from './parts.ts';
import { along, area, clip, convex, type Edge, edge, offset, type Pt } from './polygon.ts';
import type { Roof } from './roof.ts';
import type { Style } from './style.ts';
import { PLINTH, plinth } from './trim.ts';

const STOREY = 3;

interface Rows {
  w?: number;
  h?: number;
  gap?: number;
  sill?: number;
}

/** Ground-level windows in deep, dark reveals and a painted front door. */
function openings(
  mb: MeshBuilder,
  b: Building,
  top: Roof,
  floors: number,
  style: Style,
  paint: THREE.Color,
  glass: THREE.Color,
  rows: Rows = {},
) {
  const d = style.desert;
  const at = houseDoorAt(b);
  const all = { storey: STOREY, floors, w: 0.9, h: 1.05, gap: 2, sill: 1, ...rows };
  windows(mb, b.ring, top, { ...all, door: { edge: b.front, at } }, glass, paint);
  door(mb, b.ring, b.front, at, paint, new THREE.Color(d.beam), new THREE.Color(style.plinth));
}

/** The stretch of the front beside any garage, wide enough for a porch, or null. */
function porchSpan(b: Building, e: Edge): [number, number] | null {
  const [s0, s1] = [garageEnd(e.L) + 0.1, e.L - 0.15];
  return convex(b.ring) && s1 - s0 > 3 && e.L >= 5 ? [s0, s1] : null;
}

/** A flat porch of round posts and beams, open to the front. */
function portal(
  mb: MeshBuilder,
  e: Edge,
  [s0, s1]: number[],
  out: number,
  y: number,
  wood: THREE.Color,
  roof: THREE.Color,
  door: number,
) {
  slab(mb, e, [s0, s1], [0, out], [y, y + 0.26], roof);
  slab(mb, e, [s0 - 0.12, s1 + 0.12], [out - 0.3, out - 0.05], [y - 0.24, y], wood);
  for (const s of postsAt(s0 + 0.15, s1 - 0.15, 2.7, door)) {
    mb.cylinder(along(e, s, out - 0.18), 0, 0.13, y - 0.24, mb.far ? 4 : 6, wood);
    if (!mb.far) mb.box(along(e, s, out - 0.18), y - 0.42, 0.75, 0.18, 0.2, turn(e.u), wood);
  }
}

/** Earth walls under a stepped parapet, with roof beams showing and a porch of posts. */
const adobe: Part = (mb, b, _box, style, rand, glass) => {
  const d = style.desert;
  const wall = pick(d.adobe, rand());
  const beam = new THREE.Color(d.beam);
  const top = mudBlock(mb, b.ring, 0, b.height, wall, new THREE.Color(d.roof));
  plinth(mb, b.ring, 0.45, wall.clone().multiplyScalar(0.86));
  openings(mb, b, top, Math.round(b.height / STOREY), style, pick(d.doors, rand()), glass);
  beamEnds(mb, b.ring, b.height - 0.42, beam, b.front);
  const e = edge(b.ring, b.front);
  // The front steps up in the middle, as on a mission.
  const w = e.L * 0.42;
  mb.box(along(e, e.L / 2, -0.2), b.height + 0.4, w, 0.75, 0.42, turn(e.u), wall);
  const span = porchSpan(b, e);
  if (span) portal(mb, e, span, 1.7, 2.62, beam, wall.clone().multiplyScalar(0.94), houseDoorAt(b));
};

/** Flat-roofed rooms stepping back and up, with a ladder to the terrace. */
const pueblo: Part = (mb, b, box, style, rand, glass) => {
  const d = style.desert;
  const wall = pick(d.adobe, rand());
  const [roof, beam] = [new THREE.Color(d.roof), new THREE.Color(d.beam)];
  const paint = pick(d.doors, rand());
  const low = mudBlock(mb, b.ring, 0, STOREY, wall, roof, 0.45);
  plinth(mb, b.ring, 0.45, wall.clone().multiplyScalar(0.86));
  openings(mb, b, low, 1, style, paint, glass, { w: 0.75, h: 0.85, gap: 2.3, sill: 1.1 });
  beamEnds(mb, b.ring, STOREY - 0.42, beam, b.front);
  const left = rand() < 0.5;
  const half = (w: number): [number, number] => (left ? [0, w] : [1 - w, 1]);
  const upper = convex(b.ring) ? setBack(b, box, half(0.72), 0.36) : [];
  if (upper.length) {
    const tall = b.height > STOREY ? STOREY : 2.3;
    const light = wall.clone().multiplyScalar(1.06);
    const y = mudBlock(mb, upper, STOREY, STOREY + tall, light, roof, 0.45);
    const rows = { storey: 3, first: STOREY, floors: 1, w: 0.75, h: 0.8, gap: 1.9, sill: 0.8 };
    windows(mb, upper, y, rows, glass, paint);
    beamEnds(mb, upper, STOREY + tall - 0.42, beam);
    const third = b.height > STOREY ? setBack(b, box, half(0.4), 0.6) : [];
    if (third.length) mudBlock(mb, third, b.height, b.height + 2, wall, roof, 0.4);
  } else if (b.height > STOREY) {
    const y = mudBlock(mb, b.ring, STOREY, b.height, wall, roof, 0.45);
    windows(mb, b.ring, y, { storey: 3, first: 3, floors: 1, w: 0.75, h: 0.8 }, glass, paint);
  }
  const e = edge(b.ring, b.front);
  if (e.L < 6 || mb.far) return;
  // Leaning on the wall beside the door, past the garage.
  const s = Math.min(houseDoorAt(b) + 1.9, e.L - 0.8);
  const rail = (at: number) =>
    mb.quad(
      on(e, at - 0.05, 1.15, 0),
      on(e, at + 0.05, 1.15, 0),
      on(e, at + 0.05, 0.02, 4.3),
      on(e, at - 0.05, 0.02, 4.3),
      beam,
      [e.n[0], 1, e.n[1]],
    );
  rail(s - 0.28);
  rail(s + 0.28);
  for (let y = 0.5; y < 4.2; y += 0.5)
    mb.box(along(e, s, 1.15 - (1.13 * y) / 4.3), y, 0.6, 0.07, 0.07, turn(e.u), beam);
};

/** Tiled rooms round an open court, with a tree in it. */
const patio: Part = (mb, b, box, style, rand, glass) => {
  const f = frontBox(b, box);
  const court = convex(b.ring) && box.W >= 4.2 ? offset(b.ring, -Math.min(box.W * 0.55, 3.4)) : [];
  if (court.length < 3 || area(court) < 5) return adobe(mb, b, box, style, rand, glass);
  const d = style.desert;
  const wall = pick(d.stucco, rand());
  const tile = pick(d.tiles, rand());
  const n = b.ring.length;
  const eaves = offset(b.ring, 0.4);
  const rise = 1.15;
  mb.prism(b.ring, 0, b.height, wall, false);
  for (let i = 0; i < n; i++) {
    const j = (i + 1) % n;
    const [a, q, r, s] = [eaves[i], eaves[j], court[j], court[i]];
    // A single slope all round, from a high wall on the street down into the court.
    const [hi, lo] = [b.height + rise, b.height];
    const mid = (p: Pt, o: Pt): Pt => [p[0] + (o[0] - p[0]) * 0.42, p[1] + (o[1] - p[1]) * 0.42];
    const [m, k] = [mid(q, r), mid(a, s)];
    mb.quad(
      [a[0], lo - 0.12, a[1]],
      [q[0], lo - 0.12, q[1]],
      [m[0], hi, m[1]],
      [k[0], hi, k[1]],
      tile,
      [0, 1, 0],
    );
    mb.quad(
      [k[0], hi, k[1]],
      [m[0], hi, m[1]],
      [r[0], lo, r[1]],
      [s[0], lo, s[1]],
      tile,
      [0, 1, 0],
    );
    mb.wall(a, q, lo - 0.34, lo - 0.12, new THREE.Color(d.beam), edge(b.ring, i).n);
    const u = edge(court, i);
    mb.wall(court[i], court[j], 0.1, lo, wall, [-u.n[0], -u.n[1]]);
  }
  mb.poly(court, 0.1, tile.clone().lerp(new THREE.Color(d.roof), 0.5));
  plinth(mb, b.ring, 0.45, pick(d.adobe, rand()));
  mb.cylinder(f.c, 0.1, 0.12, b.height - 0.6, 4, new THREE.Color(d.beam));
  const leaves = new THREE.Color(0x7f9a5a);
  mb.cylinder(f.c, b.height - 0.9, 0.7, 1, mb.far ? 4 : 6, leaves, 1.15);
  mb.cylinder(f.c, b.height + 0.1, 1.15, 0.9, mb.far ? 4 : 6, leaves, 0.4);
  const rows = { w: 0.9, h: 1.3, gap: 2, sill: 0.8 };
  openings(
    mb,
    b,
    () => b.height,
    Math.round(b.height / STOREY),
    style,
    pick(d.doors, rand()),
    glass,
    rows,
  );
};

/** Limewash under a low tiled roof, behind a shady walk of round arches. */
const arcaded: Part = (mb, b, box, style, rand, glass) => {
  const d = style.desert;
  const h = home(mb, b, box, style, rand, glass, {
    form: 'hip',
    pitch: [17, 21],
    overhang: 0.5,
    walls: d.stucco,
    roofs: d.tiles,
    boards: d.beam,
    door: pick(d.doors, rand()).getHex(),
    chimney: 0.7,
    stack: d.stucco[0],
    window: { w: 0.9, gap: 1.9, h: 1.4, sill: 0.8 },
  });
  const e = edge(b.ring, b.front);
  const span = porchSpan(b, e);
  if (!span) return;
  const [out, y] = [1.75, 2.75];
  const wall = pick(d.stucco, 0);
  arcade(mb, e, span, out, [0, y], wall, h.doorAt);
  // Low houses run their own roof on over the walk; tall ones have a terrace on top of it.
  if (b.height > STOREY) {
    slab(mb, e, span, [0, out], [y, y + 0.2], h.roof);
    slab(mb, e, span, [out - 0.18, out], [y + 0.2, y + 0.95], wall);
  } else {
    const [p, q, r, s] = [
      on(e, span[0], 0, y + 0.22),
      on(e, span[1], 0, y + 0.22),
      on(e, span[1], out + 0.2, y - 0.02),
      on(e, span[0], out + 0.2, y - 0.02),
    ];
    mb.quad(p, q, r, s, h.roof, [e.n[0], 2, e.n[1]]);
  }
};

/** A plain limewashed block with a tall wind-catcher, louvred on every side. */
const windTower: Part = (mb, b, box, style, rand, glass) => {
  const d = style.desert;
  const wall = pick(d.stucco, rand());
  const beam = new THREE.Color(d.beam);
  const top = mudBlock(mb, b.ring, 0, b.height, wall, new THREE.Color(d.roof), 0.8);
  plinth(mb, b.ring, 0.45, wall.clone().multiplyScalar(0.84));
  const floors = Math.round(b.height / STOREY);
  openings(mb, b, top, floors, style, pick(d.doors, rand()), glass, {
    w: 0.7,
    h: 1.4,
    gap: 1.6,
    sill: 0.8,
  });
  const f = frontBox(b, box);
  const side = rand() < 0.5 ? -1 : 1;
  const r = Math.min(1.25, box.W * 0.4);
  const [x, z] = [side * (f.L - r - 0.6), -(f.W - r - 0.6) * 0.6];
  const c: Pt = [f.c[0] + f.u[0] * x + f.v[0] * z, f.c[1] + f.u[1] * x + f.v[1] * z];
  if (!roomFor(b.ring, c, r)) return;
  const rot = turn(f.u);
  const y = b.height;
  mb.box(c, y, 2 * r, 5, 2 * r, rot, wall);
  mb.box(c, y + 5, 2 * r + 0.3, 0.3, 2 * r + 0.3, rot, wall.clone().multiplyScalar(0.92));
  const dark = wall.clone().multiplyScalar(0.36);
  const tower = [
    [-1, -1],
    [1, -1],
    [1, 1],
    [-1, 1],
  ].map(
    ([i, j]): Pt => [c[0] + (f.u[0] * i + f.v[0] * j) * r, c[1] + (f.u[1] * i + f.v[1] * j) * r],
  );
  const ring = area(tower) > 0 ? tower : tower.reverse();
  for (let i = 0; i < 4; i++) {
    const e = edge(ring, i);
    for (const s of [0.24, 0.5, 0.76])
      mb.wall(
        along(e, e.L * s - 0.17, 0.03),
        along(e, e.L * s + 0.17, 0.03),
        y + 2.4,
        y + 4.6,
        dark,
        e.n,
      );
    if (!mb.far) mb.box(along(e, e.L / 2, 0.1), y + 2, 0.14, 0.14, 0.9, turn(e.u), beam);
  }
};

/** Low slabs floating over glass, with a screen of fins and a rusted steel box. */
const slabHouse: Part = (mb, b, box, style, rand, glass) => {
  if (!convex(b.ring)) return adobe(mb, b, box, style, rand, glass);
  const d = style.desert;
  const wall = pick(rand() < 0.5 ? d.adobe : d.stucco, rand());
  const [pale, rust] = [new THREE.Color(d.concrete), new THREE.Color(d.rust)];
  const e = edge(b.ring, b.front);
  const floors = Math.round(b.height / STOREY);
  mb.prism(b.ring, 0, b.height, wall, false);
  roofSlab(mb, b.ring, 1, b.height, 0.32, pale);
  plinth(mb, b.ring, PLINTH, new THREE.Color(style.plinth));
  const wide = { w: 2.3, gap: 0.9, h: 1.7, sill: 0.6 };
  openings(mb, b, () => b.height + 1, floors, style, rust, glass, wide);
  // The front eave comes further out, on thin posts.
  const y = floors > 1 ? STOREY : b.height + 0.06;
  const span: [number, number] = [garageEnd(e.L) + 0.1, e.L + 0.4];
  slab(mb, e, span, [0, 1.8], [y - 0.24, y], pale);
  for (const s of [span[0] + 0.3, span[1] - 0.6])
    mb.box(along(e, s, 1.6), 0, 0.12, y - 0.24, 0.12, turn(e.u), rust);
  const at = houseDoorAt(b);
  if (e.L - at > 3) fins(mb, e, [at + 1.1, e.L - 0.3], [0.3, y - 0.24], rust);
  // A taller room lets light in under its own slab.
  const room = setBack(b, box, rand() < 0.5 ? [0.08, 0.52] : [0.48, 0.92], 0.42);
  if (!room.length) return;
  const base = b.height + 0.32;
  mb.prism(room, base, base + 1.1, glass, false);
  roofSlab(mb, room, 0.55, base + 1.1, 0.26, pale);
};

/** A flat slab over `ring`, `over` metres past it on every side. */
function roofSlab(
  mb: MeshBuilder,
  ring: Pt[],
  over: number,
  y: number,
  thick: number,
  col: THREE.Color,
) {
  const out = offset(ring, over);
  mb.prism(out, y, y + thick, col, true);
  if (mb.far) return;
  for (let i = 0; i < ring.length; i++) {
    const j = (i + 1) % ring.length;
    const [a, b, c, d] = [ring[i], ring[j], out[j], out[i]];
    mb.quad([a[0], y, a[1]], [b[0], y, b[1]], [c[0], y, c[1]], [d[0], y, d[1]], col, [0, -1, 0]);
  }
}

/** Two roof planes tipped up like wings from a valley down the middle. */
const butterfly: Part = (mb, b, box, style, rand, glass) => {
  const e = edge(b.ring, b.front);
  if (!convex(b.ring) || e.L < 6) return adobe(mb, b, box, style, rand, glass);
  const d = style.desert;
  const wall = pick(d.stucco, rand());
  const [pale, accent] = [new THREE.Color(d.concrete), pick(d.doors, rand())];
  const slope = 0.19;
  const off = (p: Pt) => (p[0] - e.a[0]) * e.u[0] + (p[1] - e.a[1]) * e.u[1] - e.L / 2;
  const top = (p: Pt) => b.height + slope * Math.abs(off(p));
  const over = 0.85;
  const eaves = offset(b.ring, over);
  for (const side of [-1, 1]) {
    const half = (ring: Pt[]) => clip(ring, (p) => side * off(p));
    const valley = (p: Pt, q: Pt) => Math.abs(off(p)) + Math.abs(off(q)) < 1e-3;
    const body = half(b.ring);
    body.forEach((p, i) => {
      const q = body[(i + 1) % body.length];
      if (valley(p, q)) return;
      mb.quad([p[0], 0, p[1]], [q[0], 0, q[1]], [q[0], top(q), q[1]], [p[0], top(p), p[1]], wall, [
        q[1] - p[1],
        0,
        p[0] - q[0],
      ]);
    });
    const wing = half(eaves);
    mb.poly(wing, (p) => top(p) + 0.25, pale);
    wing.forEach((p, i) => {
      const q = wing[(i + 1) % wing.length];
      if (valley(p, q)) return;
      mb.quad(
        [p[0], top(p), p[1]],
        [q[0], top(q), q[1]],
        [q[0], top(q) + 0.25, q[1]],
        [p[0], top(p) + 0.25, p[1]],
        pale,
        [q[1] - p[1], 0, p[0] - q[0]],
      );
    });
    for (let i = 1; i + 1 < wing.length && !mb.far; i++) {
      const at = (p: Pt): [number, number, number] => [p[0], top(p), p[1]];
      mb.tri(at(wing[0]), at(wing[i]), at(wing[i + 1]), pale, [0, -1, 0]);
    }
  }
  plinth(mb, b.ring, PLINTH, new THREE.Color(style.plinth));
  const wide = { w: 2, gap: 0.9, h: 1.75, sill: 0.55 };
  openings(mb, b, (p) => top(p) + 0.4, Math.round(b.height / STOREY), style, accent, glass, wide);
  const at = houseDoorAt(b);
  // A wall of pierced blocks shades the end past the door.
  if (e.L - at < 2.6 || mb.far) return;
  const [s0, s1] = [at + 1.2, e.L - 0.1];
  for (let y = 0.1; y < 2.3; y += 0.55)
    mb.box(along(e, (s0 + s1) / 2, 0.55), y, s1 - s0, 0.16, 0.2, turn(e.u), pale);
  fins(mb, { ...e, a: along(e, 0, 0.25) }, [s0, s1], [0, 2.46], pale, 0.55);
};

const designs = (list: Record<string, Part>): Archetype[] =>
  Object.entries(list).map(([name, draw]) => ({ name, draw }));

const old = { adobe, pueblo, patio, arcaded, 'wind-tower': windTower };
/** Town and village lists: slabs and wings are new, the rest as old as the desert. */
export const DESERT_HOUSES = designs({ ...old, 'slab-house': slabHouse, butterfly });
export const DESERT_VILLAGE_HOUSES = designs(old);
