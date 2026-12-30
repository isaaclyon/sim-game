// Houses that join the mix on cold maps (ADR 0102): broad eaves, timber over stone or render,
// balconies and big chimneys. Concave footprints keep a flat roof, as every house does.
import * as THREE from 'three';
import { balcony, chimneyBreast, dormer, gableGlass, logCourses, under } from './details.ts';
import { door, pane, windows } from './facade.ts';
import { garageEnd, type Home, home, houseDoorAt, type Look, veranda } from './houses.ts';
import type { MeshBuilder } from './mesh.ts';
import { type Archetype, type Building, frontBox, type Part, pick, turn, turned } from './parts.ts';
import { along, convex, type Edge, edge, offset } from './polygon.ts';
import { eaveBoards, roofed, roofPlanes } from './roof.ts';
import { PLINTH, PROUD, plinth } from './trim.ts';

const STOREY = 3;

/** The steepest pitch up to `most` degrees that keeps a roof under `rise` metres tall. */
const capped = (halfSpan: number, most: number, rise: number): [number, number] => {
  const p = Math.min(most, (Math.atan(rise / halfSpan) * 180) / Math.PI);
  return [p - 2, p];
};

/** Half the span of a roof whose gable faces the street. */
const acrossSpan = (b: Building) => edge(b.ring, b.front).L / 2;

/** Shutters either side of every window and a box of geraniums under it, but no box where a
 * garage door may go. */
function dressed(mb: MeshBuilder, b: Building, shutter: THREE.Color, flowers: THREE.Color) {
  const [x, z] = b.ring[b.front];
  return (e: Edge, s0: number, s1: number, y0: number, y1: number) => {
    if (mb.far) return;
    const rot = turn(e.u);
    for (const s of [s0 - 0.3, s1 + 0.3])
      mb.wall(
        along(e, s - 0.2, PROUD + 0.02),
        along(e, s + 0.2, PROUD + 0.02),
        y0 - 0.05,
        y1 + 0.05,
        shutter,
        e.n,
      );
    const front = e.a[0] === x && e.a[1] === z;
    if (front && y0 < STOREY && s0 < garageEnd(e.L)) return;
    mb.box(along(e, (s0 + s1) / 2, 0.2), y0 - 0.2, s1 - s0, 0.3, 0.26, rot, flowers);
  };
}

/** A door to a balcony or loft in the middle of a gable, with its floor at `y`. */
function gableDoor(mb: MeshBuilder, e: Edge, h: Home, y: number, glass: THREE.Color) {
  const m = e.L / 2;
  if (h.top(along(e, m)) < y + 2.4) return;
  pane(mb, along(e, m - 0.75, PROUD), along(e, m + 0.75, PROUD), y + 0.05, y + 2, glass, e.n, 1);
}

/** White render below, timber above, and a balcony across the gable under very deep eaves. */
const chalet: Part = (mb, b, box, style, rand, glass) => {
  const a = style.alpine;
  const [shutter, flowers] = [pick(a.shutters, rand()), new THREE.Color(a.flowers)];
  const h = home(mb, b, box, style, rand, glass, {
    form: 'gable',
    ridge: 'across',
    pitch: [23, 27],
    overhang: 1.1,
    walls: a.timber,
    lower: a.render,
    roofs: a.roofs,
    boards: a.beam,
    door: a.beam,
    chimney: 0.9,
    stack: a.stone[0],
    window: { w: 1.1, gap: 1.5, dress: dressed(mb, b, shutter, flowers) },
  });
  const e = edge(b.ring, b.front);
  const span = under(e, h.top, STOREY + 2, 0.35);
  if (!h.pitched || e.L < 6 || !span) return;
  if (b.height === STOREY) gableDoor(mb, e, h, STOREY, glass);
  balcony(mb, e, span, STOREY, 1.2, new THREE.Color(a.rail), new THREE.Color(a.beam));
};

/** One steep roof nearly to the ground, its street gable all glass over the door. */
const aFrame: Part = (mb, b, box, style, rand, glass) => {
  if (!convex(b.ring)) return chalet(mb, b, box, style, rand, glass);
  const a = style.alpine;
  const wall = pick(a.timber, rand());
  const roof = pick(a.roofs, rand());
  const base = new THREE.Color(style.plinth);
  const beam = new THREE.Color(a.beam);
  const e = edge(b.ring, b.front);
  // The eaves clear a garage door, and the roof carries on down past them.
  const eave = 2.3;
  const [, pitch] = capped(acrossSpan(b), 60, b.height + 5.2 - eave);
  const planes = roofPlanes('gable', turned(frontBox(b, box)), eave, pitch);
  const over = Math.min(0.95, (1.9 * acrossSpan(b)) / (b.height + 5.2 - eave));
  const top = roofed(mb, b.ring, 0, planes, wall, roof, over);
  eaveBoards(mb, b.ring, planes, over, 0.34, beam);
  plinth(mb, b.ring, PLINTH, base);
  const at = houseDoorAt(b);
  windows(
    mb,
    b.ring,
    top,
    { storey: 3, floors: 1, h: 1.2, w: 1, door: { edge: b.front, at } },
    glass,
    new THREE.Color(style.trim.light),
  );
  door(mb, b.ring, b.front, at, pick(a.shutters, rand()), beam, base);
  gableGlass(mb, e, top, 3.1, 0.55, glass, beam);
  const span = under(e, top, 4.6, 0.3);
  if (span && e.L >= 6) balcony(mb, e, span, 2.95, 1.15, new THREE.Color(a.rail), beam);
  if (rand() < 0.7) {
    const c = along(e, e.L * 0.62, -box.W);
    mb.box(c, top(c) - 1, 0.7, 2.6, 0.7, turn(e.u), pick(a.stone, rand()));
  }
};

/** Whether an end wall is wide enough for a chimney breast. */
const broad = (L: number) => L >= 5;

/** Log walls with crossed corners, a stone chimney up one end and a deep porch. */
const cabin: Part = (mb, b, box, style, rand, glass) => {
  const a = style.alpine;
  const e = edge(b.ring, b.front);
  const side = (b.front + 1) % b.ring.length;
  const end = edge(b.ring, side);
  const stone = pick(a.stone, rand());
  const logs = pick(a.timber, rand());
  const h = home(mb, b, box, style, rand, glass, {
    form: 'gable',
    ridge: 'front',
    pitch: capped(end.L / 2, 34, 4.4),
    overhang: 0.7,
    walls: [logs.getHex()],
    roofs: a.roofs,
    boards: a.beam,
    door: a.shutters[1],
    chimney: 0,
    window: { w: 1, gap: 1.7, h: 1.1, skip: broad(end.L) ? side : -1 },
  });
  logCourses(mb, b.ring, PLINTH, b.height, logs);
  if (!h.pitched) return;
  if (broad(end.L)) {
    const top = h.top(along(end, end.L / 2)) + 0.9;
    chimneyBreast(mb, end, end.L / 2, b.height * 0.6, top, stone);
  }
  if (e.L < 6) return;
  const floor = pick(a.timber, 0);
  veranda(mb, e, garageEnd(e.L), e.L - 0.2, h.roof, new THREE.Color(a.beam), floor);
};
/** Fieldstone under a steep roof along the street, with dormers and a chimney at each end. */
const lodge: Part = (mb, b, box, style, rand, glass) => {
  const a = style.alpine;
  const rb = frontBox(b, box);
  const stone = pick(a.stone, rand());
  const h = home(mb, b, box, style, rand, glass, {
    form: 'gable',
    ridge: 'front',
    pitch: capped(rb.W, 52, 6.6),
    overhang: 0.35,
    walls: [stone.getHex()],
    roofs: a.roofs,
    boards: a.beam,
    door: pick(a.shutters, rand()).getHex(),
    chimney: 0,
    window: { w: 1, gap: 1.6, h: 1.4 },
  });
  if (!h.pitched) return;
  const e = edge(b.ring, b.front);
  const timber = pick(a.timber, rand());
  const n = Math.min(3, Math.floor((e.L - 1.2) / 3.1));
  const slope = (h.top(along(e, e.L / 2, -1)) - b.height) / 1;
  for (let k = 0; k < n; k++) {
    const s = (e.L * (k + 0.5)) / n;
    dormer(mb, e, s, 0.5, b.height + 0.5 * slope - 0.1, 1.7, timber, h.roof, glass);
  }
  for (const end of [-1, 1]) {
    const c = [h.box.c[0], h.box.c[1]] as [number, number];
    const d = end * (h.box.L - 0.75);
    const p: [number, number] = [c[0] + h.box.u[0] * d, c[1] + h.box.u[1] * d];
    mb.box(p, h.top(p) - 1.2, 1, 2.2, 1.5, turn(h.box.u), stone);
  }
};

/** A white farmhouse with coloured shutters, flower boxes and a clipped timber gable. */
const farmhouse: Part = (mb, b, box, style, rand, glass) => {
  const a = style.alpine;
  const shutter = pick(a.shutters, rand());
  const h = home(mb, b, box, style, rand, glass, {
    form: 'jerkinhead',
    ridge: 'across',
    pitch: capped(acrossSpan(b), 42, 5.6),
    overhang: 0.85,
    walls: a.timber,
    lower: a.render,
    split: b.height,
    roofs: a.roofs,
    boards: a.beam,
    door: shutter.getHex(),
    chimney: 1,
    stack: a.render[0],
    window: {
      w: 0.9,
      gap: 1.9,
      h: 1.25,
      dress: dressed(mb, b, shutter, new THREE.Color(a.flowers)),
    },
  });
  const e = edge(b.ring, b.front);
  if (!h.pitched || e.L < 5) return;
  // The loft's small windows, in the timber under the clipped ridge.
  const span = under(e, h.top, b.height + 2.1, 0.8);
  if (!span) return;
  const m = (span[0] + span[1]) / 2;
  for (const s of span[1] - span[0] > 3 ? [m - 0.9, m + 0.9] : [m])
    pane(
      mb,
      along(e, s - 0.4, PROUD),
      along(e, s + 0.4, PROUD),
      b.height + 0.7,
      b.height + 1.6,
      glass,
      e.n,
      5,
    );
};

/** A long dark house under a crisp metal roof, its street gable glazed from floor to ridge. */
const longhouse: Part = (mb, b, box, style, rand, glass) => {
  const a = style.alpine;
  const look: Look = {
    form: 'gable',
    ridge: 'across',
    pitch: capped(acrossSpan(b), 46, 5.8),
    overhang: 0.18,
    walls: a.dark,
    roofs: [a.roofs[2]],
    boards: a.dark[0],
    door: a.timber[2],
    chimney: 0,
    window: { w: 0.8, gap: 2, h: 1.8, sill: 0.5 },
  };
  const h = home(mb, b, box, style, rand, glass, look);
  const e = edge(b.ring, b.front);
  if (!h.pitched) return;
  gableGlass(mb, e, h.top, b.height + 0.1, 0.5, glass, new THREE.Color(a.timber[2]));
  // A thin steel flue, off the ridge.
  const c = along(e, e.L * 0.68, -box.W * 1.1);
  mb.cylinder(c, h.top(c) - 0.5, 0.2, 2, mb.far ? 4 : 6, new THREE.Color(style.industry.steel));
};

/** A granary: a timber loft standing out over a small stone storey. */
const granary: Part = (mb, b, box, style, rand, glass) => {
  if (!convex(b.ring)) return cabin(mb, b, box, style, rand, glass);
  const a = style.alpine;
  const [stone, timber, roof] = [
    pick(a.stone, rand()),
    pick(a.timber, rand()),
    pick(a.roofs, rand()),
  ];
  const [split, jetty] = [b.height > STOREY ? STOREY : 2.65, 0.45];
  const loft = offset(b.ring, jetty);
  const beam = new THREE.Color(a.beam);
  const base = new THREE.Color(style.plinth);
  const rb = turned(frontBox(b, box));
  const [, pitch] = capped(acrossSpan(b), 40, 5);
  const planes = roofPlanes('gable', { ...rb, L: rb.L + jetty, W: rb.W + jetty }, b.height, pitch);
  mb.prism(b.ring, 0, split, stone, false);
  const top = roofed(mb, loft, split, planes, timber, roof, 0.6);
  eaveBoards(mb, loft, planes, 0.6, 0.28, beam);
  plinth(mb, b.ring, PLINTH, base);
  const at = houseDoorAt(b);
  const light = new THREE.Color(style.trim.light);
  const rows = { storey: 3, floors: 1, h: 0.95, w: 0.8, gap: 1.8, sill: 1.1 };
  windows(mb, b.ring, () => 3, { ...rows, door: { edge: b.front, at } }, glass, light);
  if (b.height > STOREY) windows(mb, loft, top, { ...rows, first: STOREY, h: 1.1 }, glass, beam);
  door(mb, b.ring, b.front, at, beam, light, base);
  // Beam ends carry the jetty, and a hoist hangs over the loft door.
  for (let i = 0; i < b.ring.length && !mb.far; i++) {
    const w = edge(b.ring, i);
    const n = Math.max(1, Math.round(w.L / 1.8));
    for (let k = 0; k <= n; k++)
      mb.box(
        along(w, (w.L * k) / n, jetty / 2),
        split - 0.24,
        0.22,
        0.24,
        jetty + 0.3,
        turn(w.u),
        beam,
      );
    mb.wall(
      along(w, -jetty, jetty + 0.02),
      along(w, w.L + jetty, jetty + 0.02),
      split,
      split + 0.22,
      beam,
      w.n,
    );
  }
  const e = edge(loft, b.front);
  if (top(along(e, e.L / 2)) < b.height + 2.5) return;
  mb.wall(
    along(e, e.L / 2 - 0.7, PROUD),
    along(e, e.L / 2 + 0.7, PROUD),
    b.height + 0.1,
    b.height + 1.8,
    beam,
    e.n,
  );
};

const designs = (list: Record<string, Part>): Archetype[] =>
  Object.entries(list).map(([name, draw]) => ({ name, draw }));

/** Town and village lists: the longhouse is new, the granary old. */
export const ALPINE_HOUSES = designs({
  'alpine-chalet': chalet,
  'a-frame': aFrame,
  'log-cabin': cabin,
  'stone-lodge': lodge,
  farmhouse,
  longhouse,
});
export const ALPINE_VILLAGE_HOUSES = designs({
  'alpine-chalet': chalet,
  'a-frame': aFrame,
  'log-cabin': cabin,
  'stone-lodge': lodge,
  farmhouse,
  granary,
});
