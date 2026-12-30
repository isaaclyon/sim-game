// Low apartment blocks for cold and for arid maps (ADR 0102). As with every block of flats, the
// sides may be party walls, so only the front grows balconies and shade. All of it starts above
// a garage door in the middle of the front.
import * as THREE from 'three';
import { arcade, balcony, beamEnds, dormer, fins, mudBlock, on, slab } from './details.ts';
import { windows } from './facade.ts';
import type { MeshBuilder, V3 } from './mesh.ts';
import {
  type Archetype,
  type Building,
  frontBox,
  type Part,
  pick,
  trimFor,
  turn,
  turned,
} from './parts.ts';
import { along, area, at, clip, convex, edge, type Pt } from './polygon.ts';
import { eaveBoards, flatRoofed, roofed, roofPlanes } from './roof.ts';
import type { Style } from './style.ts';
import { band, plinth } from './trim.ts';

const floorsOf = (h: number) => Math.floor(h / 3);
const ROWS = { storey: 3, h: 1.4, w: 1.3, gap: 1.3 };
const angle = (rise: number, span: number, most: number) =>
  Math.min(most, (Math.atan(rise / span) * 180) / Math.PI);

/** Alpine walls: `low` up to `split`, `high` above it, under a boarded roof or a flat one. */
function lodgeBlock(
  mb: MeshBuilder,
  b: Building,
  planes: ReturnType<typeof roofPlanes>,
  split: number,
  low: THREE.Color,
  high: THREE.Color,
  roof: THREE.Color,
  style: Style,
  glass: THREE.Color,
) {
  const beam = new THREE.Color(style.alpine.beam);
  mb.prism(b.ring, 0, split, low, false);
  const pitched = convex(b.ring);
  const top = pitched
    ? roofed(mb, b.ring, split, planes, high, roof, 0.5)
    : flatRoofed(mb, b.ring, split, b.height, high, roof, 0.6, beam);
  if (pitched) eaveBoards(mb, b.ring, planes, 0.5, 0.4, beam);
  plinth(mb, b.ring, 0.6, new THREE.Color(style.plinth));
  if (!mb.far) band(mb, b.ring, split - 0.12, split + 0.12, 0.06, beam);
  windows(mb, b.ring, top, { ...ROWS, floors: floorsOf(b.height) }, glass, trimFor(high, style));
  return top;
}

/** A big chalet: render below, timber above, and a wooden balcony across every floor. */
const chaletFlats: Part = (mb, b, box, style, rand, glass) => {
  const a = style.alpine;
  const rb = turned(frontBox(b, box));
  const planes = roofPlanes('gable', rb, b.height, angle(5, rb.W, 25));
  const split = 3 * Math.max(1, Math.floor(floorsOf(b.height) / 2));
  const [low, high] = [pick(a.render, rand()), pick(a.timber, rand())];
  lodgeBlock(mb, b, planes, split, low, high, pick(a.roofs, rand()), style, glass);
  const e = edge(b.ring, b.front);
  if (e.L < 7) return;
  const [wood, rail] = [new THREE.Color(a.rail), new THREE.Color(a.beam)];
  for (let f = 1; f < floorsOf(b.height); f++)
    balcony(mb, e, [0.5, e.L - 0.5], 3 * f + 0.15, 1.15, wood, rail);
};

/** A mountain hotel: a stone storey under render, with dormers in a steep roof. */
const hotel: Part = (mb, b, box, style, rand, glass) => {
  const a = style.alpine;
  const rb = frontBox(b, box);
  const planes = roofPlanes('gable', rb, b.height, angle(7.5, rb.W, 48));
  const roof = pick(a.roofs, rand());
  const [stone, wall] = [pick(a.stone, rand()), pick(a.render, rand())];
  const top = lodgeBlock(mb, b, planes, 3, stone, wall, roof, style, glass);
  if (!convex(b.ring)) return;
  const e = edge(b.ring, b.front);
  const slope = top(along(e, e.L / 2, -1)) - b.height;
  const n = Math.max(1, Math.floor((e.L - 1) / 3.4));
  const timber = pick(a.timber, rand());
  for (let k = 0; k < n; k++)
    dormer(
      mb,
      e,
      (e.L * (k + 0.5)) / n,
      0.5,
      b.height + 0.5 * slope - 0.1,
      1.9,
      timber,
      roof,
      glass,
    );
  for (const end of [-1, 1]) {
    const c = at(rb, end * (rb.L - 1), 0);
    mb.box(c, top(c) - 1.4, 1, 2.6, 1.7, turn(rb.u), stone);
  }
  const wood = new THREE.Color(a.rail);
  for (let f = 1; f < floorsOf(b.height) && e.L >= 7; f += 2)
    balcony(mb, e, [e.L * 0.28, e.L * 0.72], 3 * f + 0.15, 1.1, wood, new THREE.Color(a.beam));
};

/** Two timber gables side by side over one front. */
const twinGables: Part = (mb, b, box, style, rand, glass) => {
  const e = edge(b.ring, b.front);
  if (!convex(b.ring) || e.L < 13) return chaletFlats(mb, b, box, style, rand, glass);
  const a = style.alpine;
  const [low, high] = [pick(a.timber, rand()), pick(a.render, rand())];
  const roof = pick(a.roofs, rand());
  const beam = new THREE.Color(a.beam);
  const rb = turned(frontBox(b, box));
  const body = b.height - 3;
  mb.prism(b.ring, 0, 3, pick(a.stone, rand()), false);
  mb.prism(b.ring, 3, body, high, false);
  const off = (p: Pt) => (p[0] - e.a[0]) * e.u[0] + (p[1] - e.a[1]) * e.u[1] - e.L / 2;
  const frame = trimFor(high, style);
  for (const side of [-1, 1]) {
    const half = clip(b.ring, (p) => side * off(p));
    if (half.length < 3) continue;
    const quarter = side * (e.L / 4);
    const c: Pt = [rb.c[0] + e.u[0] * quarter, rb.c[1] + e.u[1] * quarter];
    const planes = roofPlanes('gable', { ...rb, c, W: e.L / 4 }, b.height, angle(4.5, e.L / 4, 44));
    const top = roofed(mb, half, body, planes, low, roof, 0.3);
    eaveBoards(mb, half, planes, 0.3, 0.35, beam);
    windows(mb, half, top, { ...ROWS, first: body, floors: 2 }, glass, frame);
  }
  plinth(mb, b.ring, 0.6, new THREE.Color(style.plinth));
  windows(mb, b.ring, () => b.height, { ...ROWS, floors: floorsOf(body) }, glass, frame);
  const wood = new THREE.Color(a.rail);
  for (let f = 1; f < floorsOf(b.height); f++)
    for (const s of [0.25, 0.75])
      balcony(mb, e, [e.L * s - 1.9, e.L * s + 1.9], 3 * f + 0.15, 1.1, wood, beam);
};

/** Earth-walled flats that step back floor by floor, each with a terrace on the one below. */
const terraces: Part = (mb, b, box, style, rand, glass) => {
  const d = style.desert;
  const wall = pick(d.adobe, rand());
  const [roof, beam] = [new THREE.Color(d.roof), new THREE.Color(d.beam)];
  const paint = pick(d.doors, rand());
  const e = edge(b.ring, b.front);
  const deep = 2 * frontBox(b, box).W;
  // The top two floors step back, where the block is deep enough to lose them.
  const step = convex(b.ring) && deep > 11 ? Math.min(3.2, deep * 0.2) : 0;
  const whole = step ? b.height - 6 : b.height;
  const back = (n: number) =>
    clip(b.ring, (p) => -((p[0] - e.a[0]) * e.n[0] + (p[1] - e.a[1]) * e.n[1]) - n * step);
  const rows = { ...ROWS, w: 1, h: 1.2, gap: 1.6 };
  const masses: [Pt[], number, number][] = [[b.ring, 0, whole]];
  if (step) masses.push([back(1), whole, whole + 3], [back(2), whole + 3, b.height]);
  for (const [k, [ring, y0, y1]] of masses.entries()) {
    if (ring.length < 3 || area(ring) < 8) continue;
    const top = mudBlock(mb, ring, y0, y1, wall.clone().multiplyScalar(1 + 0.05 * k), roof, 0.8);
    windows(mb, ring, top, { ...rows, first: y0, floors: floorsOf(y1 - y0) }, glass, paint);
    // Beams show on the street, not in a neighbour's wall.
    const front = ring.findIndex((_, i) => {
      const n = edge(ring, i).n;
      return n[0] * e.n[0] + n[1] * e.n[1] > 0.99;
    });
    beamEnds(mb, ring, y1 - 0.45, beam, front, true);
  }
  plinth(mb, b.ring, 0.7, wall.clone().multiplyScalar(0.84));
};

/** Limewashed flats with a tiled roof over a loggia of arches on the top floor. */
const loggia: Part = (mb, b, box, style, rand, glass) => {
  const d = style.desert;
  const wall = pick(d.stucco, rand());
  const [tile, beam] = [pick(d.tiles, rand()), new THREE.Color(d.beam)];
  const rows = { ...ROWS, w: 0.95, h: 1.7, gap: 1.7, sill: 0.6 };
  const floors = floorsOf(b.height);
  mb.prism(b.ring, 0, 3, pick(d.adobe, rand()), false);
  const planes = roofPlanes('hip', box, b.height, angle(3, box.W, 19));
  const pitched = convex(b.ring);
  const top = pitched
    ? roofed(mb, b.ring, 3, planes, wall, tile, 0.5)
    : mudBlock(mb, b.ring, 3, b.height, wall, new THREE.Color(d.roof));
  if (pitched) eaveBoards(mb, b.ring, planes, 0.5, 0.25, beam);
  windows(mb, b.ring, () => b.height + 0.4, { ...rows, floors }, glass, beam);
  plinth(mb, b.ring, 0.6, new THREE.Color(style.plinth));
  const e = edge(b.ring, b.front);
  if (e.L < 7) return;
  const y = b.height - 3;
  const [s0, s1, out] = [0.4, e.L - 0.4, 1];
  slab(mb, e, [s0, s1], [0, out], [y - 0.2, y], wall);
  // The roof runs on over the arches, at the slope it has.
  const eave = (o: number) => top(along(e, e.L / 2, o)) + 0.01;
  arcade(mb, e, [s0, s1], out, [y, eave(out) - 0.02], wall);
  const n3: V3 = [e.n[0], 2, e.n[1]];
  const low = out + 0.2;
  mb.quad(
    on(e, s0 - 0.1, 0, eave(0)),
    on(e, s1 + 0.1, 0, eave(0)),
    on(e, s1 + 0.1, low, eave(low)),
    on(e, s0 - 0.1, low, eave(low)),
    tile,
    n3,
  );
  slab(mb, e, [s0 + 0.35, s1 - 0.35], [0.8, 0.9], [y, y + 0.9], beam);
  for (let f = 1; f < floors - 1; f += 2)
    for (let s = 1.6; s + 2 < e.L; s += 5.3)
      balcony(mb, e, [s, s + 2.2], 3 * f + 0.15, 0.9, wall, beam);
};

/** New flats shaded by deep slabs on every floor, with screens of rusted steel between. */
const shades: Part = (mb, b, _box, style, rand, glass) => {
  const d = style.desert;
  const wall = pick(rand() < 0.6 ? d.stucco : d.adobe, rand());
  const [pale, rust] = [new THREE.Color(d.concrete), new THREE.Color(d.rust)];
  const top = mudBlock(mb, b.ring, 0, b.height, wall, new THREE.Color(d.roof), 0.7);
  plinth(mb, b.ring, 0.6, new THREE.Color(style.plinth));
  const floors = floorsOf(b.height);
  windows(mb, b.ring, top, { ...ROWS, floors, w: 1.9, gap: 0.9, h: 1.8, sill: 0.5 }, glass, null);
  const e = edge(b.ring, b.front);
  if (e.L < 6) return;
  const n = Math.max(2, Math.round(e.L / 4));
  for (let f = 1; f <= floors; f++) {
    slab(mb, e, [0.15, e.L - 0.15], [0, 1.2], [3 * f - 0.22, 3 * f], pale);
    if (f === floors) break;
    if (!mb.far) slab(mb, e, [0.15, e.L - 0.15], [1.09, 1.15], [3 * f + 0.85, 3 * f + 0.93], rust);
    // Screens sit in different bays from floor to floor.
    const bay = e.L / n;
    for (let k = f % 2; k < n; k += 2)
      fins(
        mb,
        { ...e, a: along(e, 0, 0.9) },
        [k * bay + 0.3, (k + 1) * bay - 0.3],
        [3 * f, 3 * f + 2.78],
        rust,
        0.36,
      );
  }
};

/** Taller blocks look the same everywhere. */
export const LOW_RISE = 18;

const designs = (list: Record<string, Part>): Archetype[] =>
  Object.entries(list).map(([name, draw]) => ({ name, draw }));

export const ALPINE_FLATS = designs({
  'chalet-flats': chaletFlats,
  'mountain-hotel': hotel,
  'twin-gables': twinGables,
});
export const DESERT_FLATS = designs({
  'mud-terraces': terraces,
  'arched-loggia': loggia,
  'shade-slabs': shades,
});
