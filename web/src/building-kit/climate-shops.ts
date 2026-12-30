// Small shops for cold and for arid maps (ADR 0102), above and around the street level every
// small shop shares.
import * as THREE from 'three';
import { arcade, balcony, beamEnds, mudBlock, on, postsAt, slab, under } from './details.ts';
import type { MeshBuilder } from './mesh.ts';
import { type Archetype, type Building, frontBox, type Part, pick, turn, turned } from './parts.ts';
import { along, convex, type Edge, edge, type Pt } from './polygon.ts';
import { eaveBoards, flatRoofed, lowRoof, type RoofForm, roofed } from './roof.ts';
import { trading } from './shops.ts';
import type { Style } from './style.ts';

/** A shop roof, low enough to read as a shop, over `low` walls with `high` ones in its gable. */
function lodgeRoof(
  mb: MeshBuilder,
  b: Building,
  form: RoofForm,
  axis: Parameters<typeof lowRoof>[1],
  low: THREE.Color,
  high: THREE.Color,
  roof: THREE.Color,
  style: Style,
) {
  const split = Math.min(b.height, 4);
  mb.prism(b.ring, 0, split, low, false);
  if (!convex(b.ring)) return flatRoofed(mb, b.ring, split, b.height, high, roof, 0.4, high);
  const planes = lowRoof(form, axis, b.height, 34, 2.7);
  const top = roofed(mb, b.ring, split, planes, high, roof, 0.5);
  eaveBoards(mb, b.ring, planes, 0.5, 0.3, new THREE.Color(style.alpine.beam));
  return top;
}

/** A sloped canopy over the shop windows, tiled or shingled, on brackets. */
function hood(mb: MeshBuilder, e: Edge, col: THREE.Color, wood: THREE.Color) {
  const [s0, s1] = [0.35, e.L - 0.35];
  mb.quad(on(e, s0, 0, 3.5), on(e, s1, 0, 3.5), on(e, s1, 1.5, 2.95), on(e, s0, 1.5, 2.95), col, [
    e.n[0],
    2,
    e.n[1],
  ]);
  mb.wall(along(e, s0, 1.5), along(e, s1, 1.5), 2.75, 2.95, wood, e.n);
  if (mb.far) return;
  const n = Math.max(1, Math.round((s1 - s0) / 3));
  for (let k = 0; k <= n; k++)
    mb.box(
      along(e, s0 + 0.1 + ((s1 - s0 - 0.2) * k) / n, 0.7),
      2.75,
      0.14,
      0.16,
      1.4,
      turn(e.u),
      wood,
    );
}

/** A timber-gabled shop with a shingled hood, and a balcony when there is a floor above. */
const chaletShop: Part = (mb, b, box, style, rand, glass) => {
  const a = style.alpine;
  const wall = pick(a.render, rand());
  const [roof, wood] = [pick(a.roofs, rand()), new THREE.Color(a.beam)];
  const axis = turned(frontBox(b, box));
  const top = lodgeRoof(mb, b, 'gable', axis, wall, pick(a.timber, rand()), roof, style);
  trading(mb, b, style, wall, glass, { awning: null, fascia: pick(a.shutters, rand()) });
  const e = edge(b.ring, b.front);
  if (e.L < 4) return;
  hood(mb, e, roof, wood);
  const span = b.height > 4 && under(e, top, 6.2, 0.4);
  if (span) balcony(mb, e, span, 4.3, 1.1, new THREE.Color(a.rail), wood);
};

/** A stone and timber inn-like shop under a clipped roof along the street. */
const stube: Part = (mb, b, box, style, rand, glass) => {
  const a = style.alpine;
  const [stone, wood] = [pick(a.stone, rand()), new THREE.Color(a.beam)];
  const roof = pick(a.roofs, rand());
  const axis = frontBox(b, box);
  const top = lodgeRoof(mb, b, 'jerkinhead', axis, stone, pick(a.timber, rand()), roof, style);
  const cloth = pick(style.awnings, rand());
  trading(mb, b, style, stone, glass, { awning: null, fascia: cloth });
  const e = edge(b.ring, b.front);
  if (e.L < 4) return;
  // Timber posts frame the shop windows, under a hood of the same shingles.
  hood(mb, e, roof, wood);
  for (const s of [0.4, e.L - 0.4]) mb.box(along(e, s, 1.35), 0, 0.22, 2.85, 0.22, turn(e.u), wood);
  const c: Pt = [axis.c[0] + axis.u[0] * axis.L * 0.5, axis.c[1] + axis.u[1] * axis.L * 0.5];
  if (convex(b.ring)) mb.box(c, top(c) - 1, 1, 1.25, 0.9, turn(axis.u), stone);
};

/** An earth-walled trading post: a stepped front, roof beams and a porch of rough posts. */
const tradingPost: Part = (mb, b, _box, style, rand, glass) => {
  const d = style.desert;
  const wall = pick(d.adobe, rand());
  const wood = new THREE.Color(d.beam);
  mudBlock(mb, b.ring, 0, b.height, wall, new THREE.Color(d.roof), 0.5);
  beamEnds(mb, b.ring, b.height + 0.05, wood, b.front);
  trading(mb, b, style, wall, glass, { awning: null, fascia: pick(d.doors, rand()) });
  const e = edge(b.ring, b.front);
  if (e.L < 4) return;
  for (const [w, h] of [
    [0.62, 0.5],
    [0.34, 1],
  ])
    mb.box(along(e, e.L / 2, -0.22), b.height + 0.45, e.L * w, h, 0.46, turn(e.u), wall);
  slab(mb, e, [0.3, e.L - 0.3], [0, 1.7], [3.05, 3.25], wood);
  for (const s of postsAt(0.5, e.L - 0.5, 3.6, e.L * 0.3))
    mb.cylinder(along(e, s, 1.5), 0, 0.13, 3.05, mb.far ? 4 : 6, wood);
};

/** A limewashed cantina: a curved mission gable with a bell arch, and a tiled hood. */
const cantina: Part = (mb, b, _box, style, rand, glass) => {
  const d = style.desert;
  const wall = pick(d.stucco, rand());
  const [tile, wood] = [pick(d.tiles, rand()), new THREE.Color(d.beam)];
  mudBlock(mb, b.ring, 0, b.height, wall, new THREE.Color(d.roof), 0.5);
  trading(mb, b, style, wall, glass, { awning: null, fascia: pick(d.doors, rand()) });
  const e = edge(b.ring, b.front);
  if (e.L < 4) return;
  hood(mb, e, tile, wood);
  // Half a rounded gable each side of the middle, in slices that get shorter outward.
  const half = Math.min(e.L * 0.36, 4.2);
  const slices = mb.far ? 3 : 7;
  for (let k = 0; k < slices; k++) {
    const x = ((k + 0.5) / slices) * 2 - 1;
    const up = 0.6 + 1.75 * Math.sqrt(1 - x * x * 0.9);
    const w = (2 * half) / slices;
    mb.box(along(e, e.L / 2 + x * half, -0.2), b.height, w + 0.01, up, 0.44, turn(e.u), wall);
    mb.box(along(e, e.L / 2 + x * half, -0.2), b.height + up, w + 0.05, 0.12, 0.6, turn(e.u), tile);
  }
  const dark = wall.clone().multiplyScalar(0.4);
  mb.wall(
    along(e, e.L / 2 - 0.32, 0.05),
    along(e, e.L / 2 + 0.32, 0.05),
    b.height + 0.85,
    b.height + 1.8,
    dark,
    e.n,
  );
};

/** A shop behind a walk of white arches, with a terrace on top of it. */
const bazaar: Part = (mb, b, _box, style, rand, glass) => {
  const d = style.desert;
  const wall = pick(d.stucco, rand());
  mudBlock(mb, b.ring, 0, b.height, wall, new THREE.Color(d.roof), 0.7);
  trading(mb, b, style, wall, glass, { awning: null, fascia: pick(d.doors, rand()) });
  const e = edge(b.ring, b.front);
  if (e.L < 5) return;
  arcade(mb, e, [0.1, e.L - 0.1], 1.8, [0, 3.3], wall, e.L * 0.3);
  slab(mb, e, [0.1, e.L - 0.1], [0, 1.8], [3.3, 3.5], wall);
  slab(mb, e, [0.1, e.L - 0.1], [1.62, 1.8], [3.5, 3.95], wall);
  // Cloth stretched over the terrace on the roof, on four poles.
  const cloth = pick(style.awnings, rand());
  const [s0, s1] = [e.L * 0.2, e.L * 0.8];
  if (!convex(b.ring) || mb.far) return;
  for (const s of [s0, s1])
    for (const out of [-1, -4])
      mb.box(along(e, s, out), b.height, 0.09, 2.1, 0.09, turn(e.u), new THREE.Color(d.beam));
  slab(mb, e, [s0 - 0.2, s1 + 0.2], [-4.2, -0.8], [b.height + 2.1, b.height + 2.16], cloth);
};

const designs = (list: Record<string, Part>): Archetype[] =>
  Object.entries(list).map(([name, draw]) => ({ name, draw }));

export const ALPINE_SHOPS = designs({ 'chalet-shop': chaletShop, stube });
export const DESERT_SHOPS = designs({ 'trading-post': tradingPost, cantina, bazaar });
