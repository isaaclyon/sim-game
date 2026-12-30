// Townhouses (ADR 0076): narrow row houses with a stoop up to the parlour floor, tall windows
// and a cornice. The sim gives neighbours a shared side line, so side walls stay flush with it
// and only the front and back carry trim; nothing reaches into the next house.
import * as THREE from 'three';
import { pane } from './facade.ts';
import type { MeshBuilder } from './mesh.ts';
import { type Archetype, type Building, type Part, pick, roomFor, seeded, turn } from './parts.ts';
import { along, type Edge, edge, type Pt } from './polygon.ts';
import { skyline } from './skyline.ts';
import type { Style } from './style.ts';
import { PROUD, surround } from './trim.ts';

/** The parlour floor stands this high, and floors are this far apart, as in the sim's row.rs. */
const RAISED = 1.1;
const FLOOR = 3.2;
/** How far a stoop comes out from the front wall, and its width with its side walls. */
export const STOOP = 1.5;
export const STOOP_WIDTH = 1.7;
const STEPS = 5;
export const PARAPET = 0.45;
const RUN_SEED = 0x726f7773;

const floorsOf = (h: number) => Math.max(1, Math.floor((h - RAISED) / FLOOR));
/** Window columns across a front of length `L`; the last one holds the door. */
const columns = (L: number) => Math.max(2, Math.round(L / 1.9));

/** Metres along the front edge to the middle of the stoop: always the same end, so a row repeats. */
export function stoopAt(b: Building): number {
  const { L } = edge(b.ring, b.front);
  const n = columns(L);
  return Math.max(L - STOOP_WIDTH / 2 - 0.1 - Math.max(0, L / n - STOOP_WIDTH) / 2, L / 2);
}

/** Which way an edge looks: along the street's normal, away from it, or at a neighbour. */
export function facing(b: Building, i: number): 'front' | 'back' | 'side' {
  if (i === b.front) return 'front';
  const [f, e] = [edge(b.ring, b.front), edge(b.ring, i)];
  const d = f.n[0] * e.n[0] + f.n[1] * e.n[1];
  return d < -0.7 ? 'back' : 'side';
}

export interface Look {
  walls: (s: Style['townhouse']) => number[];
  /** Hoods, sills, steps and door surround; null takes the wall's own stone. */
  trim: (s: Style['townhouse']) => number | null;
  /** Null leaves the cornice out, for a front that ends in a gable. */
  cornice: ((s: Style['townhouse']) => number[]) | null;
  /** Walls away from the street, if not brick. */
  rear?: number[];
  /** A bay of windows standing out beside the door, up to this floor. */
  bay?: number;
}

/** A shade of the wall, a little lighter or darker than the next house's. */
const shaded = (c: THREE.Color, r: number) => c.multiplyScalar(0.9 + 0.2 * r);

export const house =
  (look: Look): Part =>
  (mb, b, _box, style, rand, glass) => {
    const s = style.townhouse;
    const wall = shaded(pick(look.walls(s), rand()), rand());
    const stone = look.trim(s);
    const trim = stone === null ? wall.clone().multiplyScalar(1.16) : new THREE.Color(stone);
    const brick = shaded(pick(look.rear ?? s.rear, rand()), rand());
    const h = b.height;
    for (let i = 0; i < b.ring.length; i++) {
      const [p, q] = [b.ring[i], b.ring[(i + 1) % b.ring.length]];
      const front = facing(b, i) === 'front';
      mb.wall(p, q, 0, h + PARAPET, front ? wall : brick, edge(b.ring, i).n);
    }
    mb.poly(b.ring, h, pick(s.roofs, rand()));

    const e = edge(b.ring, b.front);
    const floors = floorsOf(h);
    if (e.L >= 3) {
      frontage(mb, b, e, floors, style, look, wall, trim, rand, glass);
      if (look.cornice) cornice(mb, e, h, pick(look.cornice(s), rand()), rand());
    }
    for (let i = 0; i < b.ring.length; i++) {
      const way = facing(b, i);
      if (way !== 'front') rear(mb, edge(b.ring, i), floors, way === 'side', trim, glass);
    }
    if (!mb.far) roofline(mb, b, e, h, style, rand);
  };

/** The street side: raised basement, stoop, door and rows of tall windows. */
function frontage(
  mb: MeshBuilder,
  b: Building,
  e: Edge,
  floors: number,
  style: Style,
  look: Look,
  wall: THREE.Color,
  trim: THREE.Color,
  rand: () => number,
  glass: THREE.Color,
) {
  const n = columns(e.L);
  const rot = turn(e.u);
  const door = stoopAt(b);
  // Columns share what the door's bay leaves, so windows never sit over the stoop.
  const span = door - STOOP_WIDTH / 2 - 0.25;
  const beside = n - 1;
  const wide = Math.min(1.05, (span / beside) * 0.62);
  const at = (k: number) => 0.25 + ((k + 0.5) * span) / beside;
  const bay = look.bay && span > 2.6 && span < 5.5 ? Math.min(look.bay, floors - 1) : 0;

  if (!mb.far) {
    // The basement's rougher stone, and a water table at the parlour floor, clear of the stoop.
    const base = wall.clone().multiplyScalar(0.86);
    mb.wall(along(e, 0.02, 0.05), along(e, e.L - 0.02, 0.05), 0, RAISED - 0.08, base, e.n);
    ledge(mb, e, 0.02, e.L - 0.02, RAISED - 0.08, RAISED + 0.06, 0.1, trim);
  }
  if (bay) bayWindow(mb, e, 0.35, span - 0.05, bay, wall, trim, glass);
  for (let f = 0; f < floors; f++) {
    const y0 = RAISED + f * FLOOR + (f === 0 ? 0.55 : 0.75);
    const y1 = y0 + (f === 0 ? 2.15 : f === floors - 1 ? 1.55 : 1.8);
    const open = (s: number, w: number) => {
      pane(mb, along(e, s - w / 2, PROUD), along(e, s + w / 2, PROUD), y0, y1, glass, e.n, f);
      surround(mb, e, s - w / 2, s + w / 2, y0, y1, trim, true);
      // The hood over each window casts the row's rhythm of shadows.
      if (!mb.far) mb.box(along(e, s, 0.11), y1 + 0.1, w + 0.42, 0.16, 0.22, rot, trim);
    };
    if (f >= bay) for (let k = 0; k < beside; k++) open(at(k), wide);
    if (f > 0) open(door, Math.min(1.05, wide + 0.1));
  }
  // Basement windows under the parlour's.
  if (!mb.far && !bay)
    for (let k = 0; k < beside; k++) {
      const [p, q] = [along(e, at(k) - wide / 2, PROUD), along(e, at(k) + wide / 2, PROUD)];
      pane(mb, p, q, 0.25, 0.85, glass, e.n, 9);
    }

  entrance(mb, e, door, pick(style.townhouse.doors, rand()), trim, rot);
  stoop(mb, e, door, trim, new THREE.Color(style.townhouse.iron), rot);
}

/** The front door at the head of the stoop, its fanlight lit at night, under a hood. */
function entrance(
  mb: MeshBuilder,
  e: Edge,
  s: number,
  paint: THREE.Color,
  trim: THREE.Color,
  rot: number,
) {
  const y = RAISED;
  mb.wall(along(e, s - 0.55, PROUD), along(e, s + 0.55, PROUD), y, y + 2.1, paint, e.n);
  mb.glow.set(0xffdfab);
  const light = new THREE.Color(0xd9cfae);
  mb.wall(along(e, s - 0.55, PROUD), along(e, s + 0.55, PROUD), y + 2.16, y + 2.55, light, e.n);
  mb.glow.set(0x000000);
  if (mb.far) return;
  for (const side of [-0.7, 0.7]) mb.box(along(e, s + side, 0.1), y, 0.22, 2.65, 0.2, rot, trim);
  mb.box(along(e, s, 0.2), y + 2.65, 1.8, 0.24, 0.4, rot, trim);
}

/** Steps up to the door between low side walls with iron handrails. */
function stoop(
  mb: MeshBuilder,
  e: Edge,
  s: number,
  stone: THREE.Color,
  iron: THREE.Color,
  rot: number,
) {
  const inner = STOOP_WIDTH - 0.36;
  const run = STOOP / STEPS;
  const p = (across: number, out: number, y: number): [number, number, number] => {
    const [x, z] = along(e, s + across, out);
    return [x, y, z];
  };
  if (mb.far) {
    // One slope reads the same from afar.
    const half = STOOP_WIDTH / 2;
    mb.quad(p(-half, 0, RAISED), p(half, 0, RAISED), p(half, STOOP, 0), p(-half, STOOP, 0), stone, [
      e.n[0],
      1,
      e.n[1],
    ]);
    for (const side of [-half, half])
      mb.tri(p(side, 0, 0), p(side, STOOP, 0), p(side, 0, RAISED), stone, [
        e.u[0] * side,
        0,
        e.u[1] * side,
      ]);
    return;
  }
  const tread = stone.clone().multiplyScalar(0.94);
  for (let k = 0; k < STEPS; k++) {
    const top = (RAISED * (STEPS - k)) / STEPS;
    const [out0, out1] = [k * run, (k + 1) * run];
    mb.quad(
      p(-inner / 2, out0, top),
      p(inner / 2, out0, top),
      p(inner / 2, out1, top),
      p(-inner / 2, out1, top),
      stone,
      [0, 1, 0],
    );
    const below = top - RAISED / STEPS;
    mb.wall(along(e, s - inner / 2, out1), along(e, s + inner / 2, out1), below, top, tread, e.n);
  }
  for (const side of [-1, 1]) {
    // A sloping cheek wall, then a handrail on two posts above it.
    const [a, c] = [(side * inner) / 2, (side * STOOP_WIDTH) / 2];
    const [hi, lo] = [RAISED + 0.18, 0.32];
    const cheek = stone.clone().multiplyScalar(0.9);
    const out: [number, number, number] = [e.u[0] * side, 0, e.u[1] * side];
    const back: [number, number, number] = [-out[0], 0, -out[2]];
    mb.quad(p(c, 0, 0), p(c, STOOP, 0), p(c, STOOP, lo), p(c, 0, hi), cheek, out);
    mb.quad(p(a, 0, 0), p(a, STOOP, 0), p(a, STOOP, lo), p(a, 0, hi), cheek, back);
    mb.quad(p(a, 0, hi), p(c, 0, hi), p(c, STOOP, lo), p(a, STOOP, lo), stone, [e.n[0], 1, e.n[1]]);
    mb.wall(along(e, s + a, STOOP), along(e, s + c, STOOP), 0, lo, cheek, e.n);
    const m = (a + c) / 2;
    const rail = (dy: number, d: number, dir: [number, number, number]) =>
      mb.quad(
        p(m - d, 0.05, hi + dy),
        p(m + d, 0.05, hi + dy),
        p(m + d, STOOP - 0.05, lo + dy),
        p(m - d, STOOP - 0.05, lo + dy),
        iron,
        dir,
      );
    rail(0.78, 0.035, [e.n[0], 1, e.n[1]]);
    for (const dir of [out, back])
      mb.quad(
        p(m + (dir === out ? side : -side) * 0.035, 0.05, hi + 0.71),
        p(m + (dir === out ? side : -side) * 0.035, STOOP - 0.05, lo + 0.71),
        p(m + (dir === out ? side : -side) * 0.035, STOOP - 0.05, lo + 0.78),
        p(m + (dir === out ? side : -side) * 0.035, 0.05, hi + 0.78),
        iron,
        dir,
      );
    for (const t of [0.05, 0.5, 0.95]) {
      const y = hi + (lo - hi) * t;
      mb.box(along(e, s + m, STOOP * t), y - 0.05, 0.06, 0.82, 0.06, rot, iron);
    }
  }
}

/** Three sides of windows standing 0.75 m out from the wall over `floors` floors. */
function bayWindow(
  mb: MeshBuilder,
  e: Edge,
  s0: number,
  s1: number,
  floors: number,
  wall: THREE.Color,
  trim: THREE.Color,
  glass: THREE.Color,
) {
  const [out, cut] = [0.75, 0.55];
  const top = RAISED + floors * FLOOR + 0.25;
  // Counter-clockwise like the footprint, so each face's outward normal comes from its edge.
  const ring: Pt[] = [along(e, s0), along(e, s0 + cut, out), along(e, s1 - cut, out), along(e, s1)];
  for (let i = 0; i < 3; i++) {
    const [p, q] = [ring[i], ring[i + 1]];
    const L = Math.hypot(q[0] - p[0], q[1] - p[1]);
    const u: Pt = [(q[0] - p[0]) / L, (q[1] - p[1]) / L];
    // Along the front from its start, outward is to the same hand as the front's own normal.
    const n: Pt = [u[1], -u[0]];
    const face: Edge = { a: p, L, u, n };
    mb.wall(p, q, 0, top, wall, n);
    if (!mb.far) ledge(mb, face, 0, L, top - 0.25, top + 0.08, 0.1, trim);
    const count = i === 1 ? Math.max(1, Math.round(L / 1.3)) : 1;
    const w = Math.min(0.95, (L / count) * 0.68);
    for (let f = 0; f < floors; f++) {
      const y0 = RAISED + f * FLOOR + 0.55;
      const y1 = y0 + (f === 0 ? 2.15 : 1.9);
      for (let k = 0; k < count; k++) {
        const m = ((k + 0.5) * L) / count;
        const [a, b] = [m - w / 2, m + w / 2];
        pane(mb, along(face, a, PROUD), along(face, b, PROUD), y0, y1, glass, n, f);
        surround(mb, face, a, b, y0, y1, trim, true);
      }
    }
  }
  mb.poly(ring, top, trim);
}

/** Windows on the back, and on sides that an end house shows. Beside a neighbour these are
 * inside its walls: low enough, and far enough from its front and back, never to show. */
function rear(
  mb: MeshBuilder,
  e: Edge,
  floors: number,
  side: boolean,
  trim: THREE.Color,
  glass: THREE.Color,
) {
  const [margin, pitch, w] = side ? [2.4, 4.2, 0.9] : [0.4, 1.9, 1];
  const room = e.L - 2 * margin;
  if (room < 1.4) return;
  const n = Math.max(1, Math.round(room / pitch));
  for (let f = 0; f < (side ? Math.min(floors, 3) : floors); f++) {
    const y0 = RAISED + f * FLOOR + 0.8;
    const y1 = y0 + (side ? 1.4 : 1.6);
    for (let k = 0; k < n; k++) {
      const s = margin + ((k + 0.5) * room) / n;
      const [p, q] = [along(e, s - w / 2, PROUD), along(e, s + w / 2, PROUD)];
      pane(mb, p, q, y0, y1, glass, e.n, f);
      surround(mb, e, s - w / 2, s + w / 2, y0, y1, trim, true);
    }
  }
}

/** A ledge along part of one wall, with its top, soffit and two ends. */
function ledge(
  mb: MeshBuilder,
  e: Edge,
  s0: number,
  s1: number,
  y0: number,
  y1: number,
  out: number,
  col: THREE.Color,
) {
  mb.box(along(e, (s0 + s1) / 2, out / 2), y0, s1 - s0, y1 - y0, out, turn(e.u), col);
}

/** A deep bracketed cornice along the street, ending just short of the neighbours'. */
function cornice(mb: MeshBuilder, e: Edge, h: number, col: THREE.Color, r: number) {
  // Heights differ by a hair, so equal neighbours never share a plane where a bend overlaps them.
  const top = h + PARAPET + 0.04 + 0.05 * r;
  const [s0, s1] = [0.05, e.L - 0.05];
  ledge(mb, e, s0, s1, top - 0.32, top, 0.5, col);
  soffit(mb, e, s0, s1, top - 0.32, 0.5, col);
  if (mb.far) return;
  ledge(mb, e, s0, s1, top - 0.95, top - 0.32, 0.12, col);
  const n = Math.max(3, Math.round(e.L / 0.95));
  const rot = turn(e.u);
  const dark = col.clone().multiplyScalar(0.86);
  for (let k = 0; k < n; k++) {
    const s = 0.25 + ((e.L - 0.5) * k) / (n - 1);
    mb.box(along(e, s, 0.21), top - 0.78, 0.18, 0.46, 0.42, rot, dark);
  }
}

/** The underside of a ledge, which `box` leaves open. */
function soffit(
  mb: MeshBuilder,
  e: Edge,
  s0: number,
  s1: number,
  y: number,
  out: number,
  col: THREE.Color,
) {
  const p = (s: number, o: number): [number, number, number] => {
    const [x, z] = along(e, s, o);
    return [x, y, z];
  };
  mb.quad(p(s0, 0), p(s1, 0), p(s1, out), p(s0, out), col, [0, -1, 0]);
}

/** Chimney stacks by one party wall and a roof hatch or skylight. */
function roofline(
  mb: MeshBuilder,
  b: Building,
  e: Edge,
  h: number,
  style: Style,
  rand: () => number,
) {
  const rot = turn(e.u);
  const brick = pick(style.townhouse.rear, rand()).multiplyScalar(0.9);
  for (const depth of [3.4, 10.6]) {
    const c = along(e, 0.62, -depth);
    if (rand() > 0.8 || !roomFor(b.ring, c, 0.55)) continue;
    mb.box(c, h, 0.6, 1.5, 1.2, rot, brick);
    for (const d of [-0.3, 0.3]) {
      const pot = along(e, 0.62, -depth + d);
      mb.cylinder(pot, h + 1.5, 0.13, 0.4, 6, new THREE.Color(style.townhouse.pot));
    }
  }
  const c = along(e, e.L * 0.6, -6.5 - 2 * rand());
  if (!roomFor(b.ring, c, 1.1)) return;
  if (rand() < 0.35) mb.box(c, h, 1.2, 1.7, 1.6, rot, brick);
  else {
    mb.box(c, h, 1.2, 0.35, 1.7, rot, new THREE.Color(style.rooftop));
    mb.box(c, h + 0.35, 1, 0.06, 1.5, rot, new THREE.Color(style.glass));
  }
}

type Colours = Style['townhouse'];
const BROWN = {
  walls: (s: Colours) => s.brown,
  trim: () => null,
  cornice: (s: Colours) => s.cornices,
};
const BRICK = {
  walls: (s: Colours) => s.brick,
  trim: (s: Colours) => s.stone,
  cornice: (s: Colours) => s.cornices,
};
const CREAM = { walls: (s: Colours) => s.cream, trim: () => null, cornice: (s: Colours) => s.pale };

const brownstone: Archetype = { name: 'brownstone', draw: house(BROWN) };
const brick: Archetype = { name: 'brick', draw: house(BRICK) };
const cream: Archetype = { name: 'cream', draw: house(CREAM) };
const brownBay: Archetype = { name: 'brownstone-bay', draw: house({ ...BROWN, bay: 2 }) };
const brickBay: Archetype = { name: 'brick-bay', draw: house({ ...BRICK, bay: 2 }) };
const creamBay: Archetype = { name: 'cream-bay', draw: house({ ...CREAM, bay: 3 }) };

function row(
  name: string,
  look: Look & { cornice: NonNullable<Look['cornice']> },
  profile: number[],
): [Archetype, Archetype] {
  const design = (bay?: number): Archetype => {
    const draw = house({ ...look, bay });
    return {
      name: bay ? `${name}-bay` : name,
      draw(mb, b, box, style, rand, glass) {
        draw(mb, b, box, style, rand, glass);
        skyline(
          mb,
          b,
          profile,
          pick(look.walls(style.townhouse), rand()),
          pick(look.cornice(style.townhouse), rand()),
        );
      },
    };
  };
  return [design(), design(2)];
}
const rows = [
  row('brick-dutch', BRICK, [0.65, 1.2, 1.8, 1.2, 0.65]),
  row('cream-towers', CREAM, [1.5, 0.65, 0.65, 1.5]),
  row('brownstone-tablet', BROWN, [0.6, 1.15, 0.6]),
  row('brick-castle', BRICK, [1.2, 0.65, 1.2, 0.65, 1.2]),
  row('brownstone-offset', BROWN, [0.65, 0.9, 1.2, 1.6]),
];

export const TOWNHOUSES: Archetype[] = [
  brownstone,
  brownBay,
  brick,
  brickBay,
  cream,
  creamBay,
  ...rows.flat(),
];

/** What most houses of a stretch share, by a hash of the ground they stand on: rows were built
 * a few houses at a time. The rest are any design. */
const RUNS: [Archetype, Archetype][] = [
  [brownstone, brownBay],
  [brownstone, brownBay],
  [brick, brickBay],
  [cream, creamBay],
  ...rows,
];

export function townhouseDesign(b: Building): Archetype {
  const [x, z] = b.ring[0];
  const run = seeded([[Math.floor(x / 36), Math.floor(z / 36)]], RUN_SEED);
  const [plain, bayed] = RUNS[Math.floor(run() * RUNS.length)];
  const own = seeded(b.ring, RUN_SEED);
  if (own() < 0.3) return TOWNHOUSES[Math.floor(own() * TOWNHOUSES.length)];
  return own() < 0.3 ? bayed : plain;
}
