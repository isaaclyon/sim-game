// Houses: low-density homes. Each design is a roof over one or two storeys with a front door
// where the garden path meets it. Concave footprints keep a flat roof whatever the design.
import * as THREE from 'three';
import { door, type WindowRows, windows } from './facade.ts';
import type { MeshBuilder } from './mesh.ts';
import {
  type Archetype,
  type Building,
  frontBox,
  type Part,
  pick,
  seeded,
  trimFor,
  turn,
  turned,
} from './parts.ts';
import { along, at, type Box, convex, type Edge, edge } from './polygon.ts';
import { eaveBoards, flatRoofed, type Roof, type RoofForm, roofed, roofPlanes } from './roof.ts';
import type { Style } from './style.ts';
import { PLINTH, plinth } from './trim.ts';

/** Shared by the house facade and its garden path; independent of other visual choices. */
export function houseDoorAt(b: Building): number {
  return edge(b.ring, b.front).L * (0.35 + seeded(b.ring)() * 0.3);
}

/** Metres along a front `L` wide to where a garage door ends: always the same end of the house,
 * clear of the front door. A house too narrow for both has its driveway beside it. */
export const garageEnd = (L: number) => (L >= 9 ? 0.25 * L + 0.1 : 0.3);

export interface Look {
  form: RoofForm;
  /** Roof pitch range in degrees; the style's for plain gables and hips. */
  pitch?: [number, number];
  /** `long`: ridge along the long side; `front`: along the street, for one-sided roofs;
   * `across`: from the street back, so the gable end faces the road. */
  ridge?: 'long' | 'front' | 'across';
  walls?: number[];
  /** A slate roof instead of the style's tiles. */
  slate?: boolean;
  overhang?: number;
  /** Share of houses with a chimney. */
  chimney?: number;
  window?: Partial<WindowRows>;
  /** Roof colours instead of the style's. */
  roofs?: number[];
  /** Colours of the wall up to `split` metres; `walls` then starts above it. */
  lower?: number[];
  split?: number;
  /** Colour of boards along deep eaves; none by default. */
  boards?: number;
  door?: number;
  stack?: number;
}

export interface Home {
  top: Roof;
  roof: THREE.Color;
  frame: THREE.Color;
  doorAt: number;
  /** Turned with the ridge along `u`. */
  box: Box;
  pitched: boolean;
}

export function home(
  mb: MeshBuilder,
  b: Building,
  box: Box,
  style: Style,
  rand: () => number,
  glass: THREE.Color,
  look: Look,
): Home {
  const s = style.resLow;
  const wall = pick(look.walls ?? s.walls, rand());
  const roof = look.slate ? new THREE.Color(s.slate) : pick(look.roofs ?? s.roofs, rand());
  const [lo, hi] = look.pitch ?? s.pitch;
  const pitch = lo + rand() * (hi - lo);
  const pitched = convex(b.ring);
  const base = new THREE.Color(style.plinth);
  plinth(mb, b.ring, PLINTH, base);
  const frame = trimFor(wall, style);
  // The storey below the split has a wall of its own, and the rest starts on top of it.
  const from = look.lower ? Math.min(look.split ?? 3, b.height) : 0;
  if (look.lower) mb.prism(b.ring, 0, from, pick(look.lower, rand()), false);
  const ridge = look.ridge ?? 'long';
  const rb =
    ridge === 'long' ? box : ridge === 'front' ? frontBox(b, box) : turned(frontBox(b, box));
  const planes = roofPlanes(look.form, rb, b.height, pitch);
  const overhang = look.overhang ?? 0.45;
  const top = pitched
    ? roofed(mb, b.ring, from, planes, wall, roof, overhang)
    : flatRoofed(mb, b.ring, from, b.height, wall, roof, 0.4, wall);
  if (pitched && look.boards !== undefined)
    eaveBoards(mb, b.ring, planes, overhang, 0.3, new THREE.Color(look.boards));
  const doorAt = houseDoorAt(b);
  const floors = Math.max(1, Math.round(b.height / 3));
  const rows = { storey: 3, floors, h: 1.25, ...look.window, door: { edge: b.front, at: doorAt } };
  windows(mb, b.ring, top, rows, glass, frame);
  door(mb, b.ring, b.front, doorAt, new THREE.Color(look.door ?? style.door), frame, base);
  if (pitched && rand() < (look.chimney ?? 0.65)) {
    const c = at(rb, rb.L * (rand() - 0.5) * 0.8, 0);
    mb.box(
      c,
      top(c) - 1.2,
      0.8,
      2.3,
      0.8,
      turn(rb.u),
      new THREE.Color(look.stack ?? style.chimney),
    );
  }
  return { top, roof, frame, doorAt, box: rb, pitched };
}

const plain =
  (look: Look): Part =>
  (mb, b, box, style, rand, glass) => {
    home(mb, b, box, style, rand, glass, look);
  };

/** A covered porch along the front from `s0` to `s1`, beside any garage. */
export function veranda(
  mb: MeshBuilder,
  e: Edge,
  s0: number,
  s1: number,
  roof: THREE.Color,
  frame: THREE.Color,
  floor: THREE.Color,
) {
  const y = 2.7;
  const [a, q] = [along(e, s0), along(e, s1)];
  const [c, d] = [along(e, s1, 1.9), along(e, s0, 1.9)];
  mb.quad([a[0], y + 0.4, a[1]], [q[0], y + 0.4, q[1]], [c[0], y, c[1]], [d[0], y, d[1]], roof, [
    e.n[0],
    1,
    e.n[1],
  ]);
  mb.wall(d, c, y - 0.25, y, frame, e.n);
  const rot = turn(e.u);
  for (const s of [s0 + 0.15, s1 - 0.15]) mb.box(along(e, s, 1.75), 0, 0.18, y, 0.18, rot, frame);
  mb.box(along(e, (s0 + s1) / 2, 0.95), 0, s1 - s0, 0.22, 1.9, rot, floor);
}

/** A front-gabled cottage with a covered porch along its front. */
const porch: Part = (mb, b, box, style, rand, glass) => {
  const look: Look = { form: 'gable', pitch: [38, 45], ridge: 'across', chimney: 0.4 };
  const h = home(mb, b, box, style, rand, glass, look);
  const e = edge(b.ring, b.front);
  if (e.L < 6 || !convex(b.ring)) return;
  // Beside the garage, whether or not this house has one.
  const [s0, s1] = [Math.max(garageEnd(e.L), h.doorAt - 3), Math.min(e.L - 0.3, h.doorAt + 3)];
  veranda(mb, e, s0, s1, h.roof, h.frame, new THREE.Color(style.plinth));
};

/** Dark timber or white render under a shallow single-pitch roof, with wide windows. */
const modern: Part = (mb, b, box, style, rand, glass) => {
  const look: Look = {
    form: 'shed',
    pitch: [6, 10],
    ridge: 'front',
    walls: style.resLow.modern,
    slate: true,
    overhang: 0.6,
    chimney: 0,
    window: { w: 2.2, gap: 1, h: 1.6, sill: 0.6 },
  };
  const h = home(mb, b, box, style, rand, glass, look);
  const e = edge(b.ring, b.front);
  if (e.L >= 4) mb.box(along(e, h.doorAt, 0.6), 2.5, 2.2, 0.15, 1.2, turn(e.u), h.roof);
};

const gable: Archetype = { name: 'gable', draw: plain({ form: 'gable' }) };
const saltbox: Archetype = {
  name: 'saltbox',
  draw: plain({ form: 'saltbox', pitch: [40, 46], ridge: 'front' }),
};
const jerkinhead: Archetype = {
  name: 'jerkinhead',
  draw: plain({ form: 'jerkinhead', pitch: [34, 42] }),
};
const porched: Archetype = { name: 'porch', draw: porch };

// Country houses share the village palette and avoid modern cladding.
const country: Archetype[] = [
  {
    name: 'chalet',
    draw: plain({
      form: 'gable',
      ridge: 'across',
      pitch: [24, 28],
      overhang: 0.9,
      window: { w: 1.7, h: 1.5 },
    }),
  },
  {
    name: 'croft',
    draw: plain({
      form: 'saltbox',
      ridge: 'across',
      pitch: [47, 52],
      chimney: 1,
      window: { w: 0.8, gap: 1.1 },
    }),
  },
  {
    name: 'dutch',
    draw: plain({
      form: 'gambrel',
      ridge: 'across',
      pitch: [9, 14],
      overhang: 0.12,
      window: { w: 1, h: 1.6 },
    }),
  },
  {
    name: 'lodge',
    draw: plain({
      form: 'jerkinhead',
      ridge: 'across',
      pitch: [44, 48],
      overhang: 0.65,
      chimney: 1,
    }),
  },
  {
    name: 'pavilion',
    draw: plain({ form: 'hip', pitch: [17, 21], overhang: 0.85, window: { w: 2, gap: 0.9 } }),
  },
];

export const HOUSES: Archetype[] = [
  ...country,
  {
    name: 'studio',
    draw: plain({
      form: 'barrel',
      ridge: 'across',
      slate: true,
      chimney: 0,
      window: { w: 2, h: 1.6 },
    }),
  },
  {
    name: 'vault',
    draw: plain({ form: 'arch', ridge: 'front', overhang: 0.08, window: { w: 1, gap: 0.7 } }),
  },
  {
    name: 'ranch',
    draw: plain({
      form: 'gable',
      pitch: [12, 15],
      overhang: 0.75,
      slate: true,
      window: { w: 2.2, gap: 0.8, h: 1 },
    }),
  },
  {
    name: 'courtyard',
    draw: plain({
      form: 'flat',
      overhang: 0.6,
      slate: true,
      chimney: 0,
      window: { w: 1.6, gap: 0.6, h: 1.8, sill: 0.5 },
    }),
  },
  {
    name: 'loft',
    draw: plain({
      form: 'shed',
      ridge: 'across',
      pitch: [15, 18],
      window: { w: 1, gap: 0.8, h: 1.7 },
    }),
  },
  gable,
  { name: 'hip', draw: plain({ form: 'hip' }) },
  saltbox,
  {
    name: 'gambrel',
    draw: plain({ form: 'gambrel', pitch: [16, 22], overhang: 0.15, chimney: 0.3 }),
  },
  {
    name: 'mansard',
    draw: plain({ form: 'mansard', pitch: [10, 16], slate: true, overhang: 0.15, chimney: 0.8 }),
  },
  jerkinhead,
  porched,
  { name: 'modern', draw: modern },
];

/** Village homes (ADR 0059): steep roofs with deep eaves and a chimney, small windows. */
export const VILLAGE_HOUSES: Archetype[] = [
  ...country,
  {
    name: 'cottage',
    draw: plain({
      form: 'gable',
      pitch: [46, 52],
      overhang: 0.6,
      chimney: 0.95,
      window: { w: 0.9, h: 1 },
    }),
  },
  {
    name: 'thatched',
    draw: plain({ form: 'hip', pitch: [44, 50], overhang: 0.8, chimney: 0.8, window: { w: 0.9 } }),
  },
  gable,
  saltbox,
  jerkinhead,
  porched,
];
