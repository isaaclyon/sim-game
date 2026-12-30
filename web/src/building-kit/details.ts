// Woodwork, masonry and shade shared by the alpine and desert designs (ADR 0102): balconies,
// dormers, glazed gables, projecting beams, thick parapets and arcades.
import type * as THREE from 'three';
import { pane } from './facade.ts';
import type { MeshBuilder, V3 } from './mesh.ts';
import { type Building, frontBox, turn } from './parts.ts';
import {
  along,
  area,
  type Box,
  clip,
  convex,
  type Edge,
  edge,
  offset,
  type Pt,
} from './polygon.ts';
import type { Roof } from './roof.ts';
import { PROUD } from './trim.ts';

/** The point `s` along `e`, `out` in front of it and `y` up. */
export const on = (e: Edge, s: number, out: number, y: number): V3 => {
  const [x, z] = along(e, s, out);
  return [x, y, z];
};

/** A box against a wall from `s0` to `s1` and `out0` to `out1`, with the underside `box` lacks. */
export function slab(
  mb: MeshBuilder,
  e: Edge,
  [s0, s1]: number[],
  [out0, out1]: number[],
  [y0, y1]: number[],
  col: THREE.Color,
) {
  const c = along(e, (s0 + s1) / 2, (out0 + out1) / 2);
  mb.box(c, y0, s1 - s0, y1 - y0, out1 - out0, turn(e.u), col);
  if (mb.far) return;
  mb.quad(
    on(e, s0, out0, y0),
    on(e, s1, out0, y0),
    on(e, s1, out1, y0),
    on(e, s0, out1, y0),
    col,
    [0, -1, 0],
  );
}

/** The widest stretch of `e`, `margin` from its ends, over which the roof stands above `y`. */
export function under(e: Edge, top: Roof, y: number, margin: number): [number, number] | null {
  let [s0, s1] = [Infinity, -Infinity];
  for (let s = margin; s <= e.L - margin; s += 0.1)
    if (top(along(e, s)) >= y) [s0, s1] = [Math.min(s0, s), Math.max(s1, s)];
  return s1 > s0 ? [s0, s1] : null;
}

/** A wooden balcony with a boarded rail, its deck at `y`. */
export function balcony(
  mb: MeshBuilder,
  e: Edge,
  [s0, s1]: number[],
  y: number,
  out: number,
  wood: THREE.Color,
  rail: THREE.Color,
) {
  slab(mb, e, [s0, s1], [0, out], [y - 0.16, y], wood);
  const boards = (a: number[], b: number[]) => slab(mb, e, a, b, [y + 0.14, y + 0.84], wood);
  boards([s0, s1], [out - 0.08, out]);
  if (mb.far) return;
  boards([s0, s0 + 0.08], [0, out - 0.08]);
  boards([s1 - 0.08, s1], [0, out - 0.08]);
  slab(mb, e, [s0 - 0.04, s1 + 0.04], [out - 0.14, out + 0.06], [y + 0.9, y + 1], rail);
  const n = Math.max(1, Math.round((s1 - s0) / 2.4));
  for (let k = 0; k <= n; k++) {
    const s = s0 + 0.06 + ((s1 - s0 - 0.12) * k) / n;
    mb.box(along(e, s, out - 0.04), y - 0.3, 0.13, 1.25, 0.13, turn(e.u), rail);
  }
}

/** Glass from `y0` up into a gable, in columns either side of the ridge. */
export function gableGlass(
  mb: MeshBuilder,
  e: Edge,
  top: Roof,
  y0: number,
  margin: number,
  glass: THREE.Color,
  frame: THREE.Color,
) {
  const span = under(e, top, y0 + margin + 0.5, 0.5);
  if (!span) return;
  const [s0, s1] = span;
  const n = Math.max(2, 2 * Math.round((s1 - s0) / 3.2));
  const w = (s1 - s0) / n;
  const height = (s: number) => top(along(e, s)) - margin;
  mb.quad(
    on(e, s0 - 0.12, PROUD / 2, y0 - 0.12),
    on(e, s1 + 0.12, PROUD / 2, y0 - 0.12),
    on(e, s1 + 0.12, PROUD / 2, y0),
    on(e, s0 - 0.12, PROUD / 2, y0),
    frame,
    [e.n[0], 0, e.n[1]],
  );
  for (let k = 0; k < n; k++) {
    const [a, b] = [s0 + k * w + 0.07, s0 + (k + 1) * w - 0.07];
    if (Math.sin(along(e, a)[0] * 12.9 + along(e, a)[1] * 78.2) > -0.4) mb.glow.set(0xffcf83);
    const corners = (out: number, m: number): V3[] => [
      on(e, a - m, out, y0),
      on(e, b + m, out, y0),
      on(e, b + m, out, height(b) + m),
      on(e, a - m, out, height(a) + m),
    ];
    const n3: V3 = [e.n[0], 0, e.n[1]];
    const [p, q, r, s] = corners(PROUD, 0);
    mb.quad(p, q, r, s, glass, n3);
    mb.glow.set(0x000000);
    if (mb.far) continue;
    const [f, g, h, i] = corners(PROUD / 2, 0.09);
    mb.quad(f, g, h, i, frame, n3);
  }
}

/** A gabled dormer `w` wide, its face `back` metres behind the wall and its sill at `y`. */
export function dormer(
  mb: MeshBuilder,
  e: Edge,
  s: number,
  back: number,
  y: number,
  w: number,
  wall: THREE.Color,
  roof: THREE.Color,
  glass: THREE.Color,
) {
  const [h, deep, eave] = [1.45, 2.6, 0.22];
  mb.box(along(e, s, -back - deep / 2), y, w, h, deep, turn(e.u), wall);
  const ridge = y + h + w * 0.5;
  const at = (side: number, out: number, up: number) => on(e, s + side, out - back, up);
  const n3: V3 = [e.n[0], 0, e.n[1]];
  mb.tri(at(-w / 2, 0, y + h), at(w / 2, 0, y + h), at(0, 0, ridge), wall, n3);
  for (const side of [-1, 1])
    mb.quad(
      at(0, eave, ridge),
      at(side * (w / 2 + eave), eave, y + h - eave),
      at(side * (w / 2 + eave), -deep, y + h - eave),
      at(0, -deep, ridge),
      roof,
      [e.u[0] * side, 1, e.u[1] * side],
    );
  const [p, q] = [along(e, s - w * 0.3, -back + 0.05), along(e, s + w * 0.3, -back + 0.05)];
  pane(mb, p, q, y + 0.2, y + h - 0.05, glass, e.n, Math.round(s * 7));
}

/** The round ends of roof beams, sticking out of a wall in a row at height `y`. */
export function beamEnds(
  mb: MeshBuilder,
  ring: Pt[],
  y: number,
  col: THREE.Color,
  front = -1,
  only = false,
) {
  if (mb.far) return;
  for (let i = 0; i < ring.length; i++) {
    if (only && i !== front) continue;
    const e = edge(ring, i);
    // Only the street gets every beam; the other walls suggest them.
    const n = Math.floor((e.L - 0.8) / (i === front ? 1.15 : 2.3));
    if (e.L < 3) continue;
    for (let k = 0; k <= n; k++) {
      const s = e.L / 2 + (k - n / 2) * (i === front ? 1.15 : 2.3);
      mb.box(along(e, s, 0.2), y, 0.2, 0.2, i === front ? 0.7 : 0.5, turn(e.u), col);
    }
  }
}

/** A thick mud or stucco parapet on `ring`, drawn on both sides; concave roofs get a thin one. */
export function thickParapet(
  mb: MeshBuilder,
  ring: Pt[],
  y0: number,
  h: number,
  thick: number,
  col: THREE.Color,
) {
  mb.prism(ring, y0, y0 + h, col, false);
  const inner = convex(ring) ? offset(ring, -thick) : ring;
  if (inner === ring || area(inner) < 1) return;
  const lip = col.clone().multiplyScalar(1.04);
  for (let i = 0; i < ring.length; i++) {
    const j = (i + 1) % ring.length;
    const [a, b, c, d] = [ring[i], ring[j], inner[j], inner[i]];
    const y = y0 + h;
    mb.quad([a[0], y, a[1]], [b[0], y, b[1]], [c[0], y, c[1]], [d[0], y, d[1]], lip, [0, 1, 0]);
    mb.wall(d, c, y0, y, col, [a[1] - b[1], b[0] - a[0]]);
  }
}

/** A flat-roofed mass with a thick parapet from `y0`, its roof at `y1`. */
export function mudBlock(
  mb: MeshBuilder,
  ring: Pt[],
  y0: number,
  y1: number,
  wall: THREE.Color,
  roof: THREE.Color,
  parapet = 0.55,
): Roof {
  mb.prism(ring, y0, y1, wall, false);
  mb.poly(ring, y1, roof);
  thickParapet(mb, ring, y1, parapet, 0.35, wall);
  return () => y1;
}

/** The part of the footprint from `s0` to `s1` (shares along the front) and more than `behind`
 * of the way back from it, for a storey set back on the one below. */
export function setBack(b: Building, box: Box, [s0, s1]: [number, number], behind: number): Pt[] {
  const f = frontBox(b, box);
  const e = edge(b.ring, b.front);
  const flip = f.u[0] * e.u[0] + f.u[1] * e.u[1] < 0 ? -1 : 1;
  const s = (p: Pt) =>
    0.5 + (flip * ((p[0] - f.c[0]) * f.u[0] + (p[1] - f.c[1]) * f.u[1])) / (2 * f.L);
  const back = (p: Pt) => 0.5 - ((p[0] - f.c[0]) * f.v[0] + (p[1] - f.c[1]) * f.v[1]) / (2 * f.W);
  let out = clip(b.ring, (p) => s(p) - s0);
  out = clip(out, (p) => s1 - s(p));
  out = clip(out, (p) => back(p) - behind);
  return out.length >= 3 && area(out) > 4 ? out : [];
}

/** Where posts stand from `s0` to `s1`, about `pitch` apart, clear of a door centred at `door`. */
export function postsAt(s0: number, s1: number, pitch: number, door: number | null): number[] {
  const run = (a: number, b: number) => {
    const n = Math.max(1, Math.round((b - a) / pitch));
    return Array.from({ length: n + 1 }, (_, k) => a + ((b - a) * k) / n);
  };
  const half = Math.min(pitch, 2.3) / 2;
  if (door === null || door < s0 || door > s1) return run(s0, s1);
  const [a, b] = [door - half, door + half];
  const left = a - s0 > 0.9 ? run(s0, a) : [s0];
  const right = s1 - b > 0.9 ? run(b, s1) : [s1];
  return [...left, ...right];
}

/** Round arches between piers along the front, one of them centred on any `door`. */
export function arcade(
  mb: MeshBuilder,
  e: Edge,
  [s0, s1]: number[],
  out: number,
  [y0, y1]: number[],
  wall: THREE.Color,
  door: number | null = null,
) {
  const pier = 0.36;
  const posts = postsAt(s0 + pier / 2, s1 - pier / 2, 2.2, door);
  const n3: V3 = [e.n[0], 0, e.n[1]];
  for (const s of posts) mb.box(along(e, s, out - 0.18), y0, pier, y1 - y0, 0.36, turn(e.u), wall);
  const steps = mb.far ? 2 : 6;
  for (let k = 0; k + 1 < posts.length; k++) {
    const [a, b] = [posts[k] + pier / 2, posts[k + 1] - pier / 2];
    const rise = Math.min(0.85, (b - a) / 2);
    const curve = (t: number) =>
      y1 - 0.25 - rise + rise * Math.sqrt(Math.max(0, 1 - (2 * t - 1) ** 2));
    for (let i = 0; i < steps; i++) {
      const [t0, t1] = [i / steps, (i + 1) / steps];
      const [p, q] = [a + (b - a) * t0, a + (b - a) * t1];
      mb.quad(
        on(e, p, out, curve(t0)),
        on(e, q, out, curve(t1)),
        on(e, q, out, y1),
        on(e, p, out, y1),
        wall,
        n3,
      );
    }
  }
}

/** Bars of shade standing out from a wall between `s0` and `s1`. */
export function fins(
  mb: MeshBuilder,
  e: Edge,
  [s0, s1]: number[],
  [y0, y1]: number[],
  col: THREE.Color,
  step = 0.42,
) {
  if (mb.far) return;
  const n = Math.max(1, Math.floor((s1 - s0) / step));
  for (let k = 0; k <= n; k++)
    mb.box(along(e, s0 + ((s1 - s0) * k) / n, 0.3), y0, 0.09, y1 - y0, 0.3, turn(e.u), col);
}

/** Logs laid along every wall up to `h`: the shadow between them, and crossed ends at corners. */
export function logCourses(mb: MeshBuilder, ring: Pt[], y0: number, h: number, wall: THREE.Color) {
  if (mb.far) return;
  const gap = wall.clone().multiplyScalar(0.72);
  for (let i = 0; i < ring.length; i++) {
    const e = edge(ring, i);
    for (let y = y0 + 0.5; y < h - 0.2; y += 0.5)
      mb.wall(along(e, 0, 0.02), along(e, e.L, 0.02), y, y + 0.09, gap, e.n);
    const rot = turn(e.u);
    for (let y = y0; y < h - 0.5; y += 1)
      mb.box(along(e, -0.12, -0.16), y, 0.5, 0.42, 0.3, rot, wall);
  }
}

/** A stone chimney standing against a wall from the ground to `top`, narrower above `waist`. */
export function chimneyBreast(
  mb: MeshBuilder,
  e: Edge,
  s: number,
  waist: number,
  top: number,
  stone: THREE.Color,
) {
  const rot = turn(e.u);
  mb.box(along(e, s, 0.3), 0, 1.9, waist, 0.7, rot, stone);
  mb.box(along(e, s, 0.3), waist, 1.05, top - waist, 0.7, rot, stone);
  if (!mb.far)
    mb.box(along(e, s, 0.3), top, 1.25, 0.16, 0.9, rot, stone.clone().multiplyScalar(0.8));
}
