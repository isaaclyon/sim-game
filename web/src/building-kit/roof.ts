// A roof is the lowest of a few planes over the footprint; walls rise to meet it.
import type * as THREE from 'three';
import type { MeshBuilder, V3 } from './mesh.ts';
import { type Box, clip, offset, type Pt } from './polygon.ts';
import { cornice } from './trim.ts';

/** Height `base + slope * (reach - distance along n from c)`. */
export interface Plane {
  n: Pt;
  c: Pt;
  reach: number;
  slope: number;
  base: number;
}

export type RoofForm =
  | 'flat'
  | 'gable'
  | 'hip'
  | 'barrel'
  | 'shed'
  | 'saltbox'
  | 'gambrel'
  | 'mansard'
  | 'jerkinhead'
  | 'arch';

const tan = (deg: number) => Math.tan((deg * Math.PI) / 180);

const height = (pl: Plane, p: Pt) =>
  pl.base + pl.slope * (pl.reach - ((p[0] - pl.c[0]) * pl.n[0] + (p[1] - pl.c[1]) * pl.n[1]));

export type Roof = (p: Pt) => number;

export function roofPlanes(form: RoofForm, box: Box, eave: number, pitchDeg = 0): Plane[] {
  const s = tan(pitchDeg);
  const { u, v, L, W, c } = box;
  const plane = (n: Pt, reach: number, slope = s, base = eave): Plane => ({
    n,
    c,
    reach,
    slope,
    base,
  });
  const back: Pt = [-v[0], -v[1]];
  const end: Pt = [-u[0], -u[1]];
  switch (form) {
    case 'flat':
      return [plane(u, 0, 0)];
    case 'shed':
      return [plane(v, W)];
    case 'gable':
      return [plane(v, W), plane(back, W)];
    case 'hip':
      return [plane(v, W), plane(back, W), plane(u, L), plane(end, L)];
    case 'saltbox':
      // A short steep slope toward +v and a long shallow one behind; the ridge sits 40% of
      // the half depth toward +v.
      return [plane(v, W), plane(back, W, (s * 0.6) / 1.4)];
    case 'gambrel':
    case 'mansard': {
      // Each side: a steep lower plane, then the shallow `pitchDeg` one from where it stops.
      const [steep, m] =
        form === 'gambrel' ? [tan(62), W * 0.42] : [tan(72), Math.min(1.6, W * 0.35)];
      const sides: [Pt, number][] = [
        [v, W],
        [back, W],
      ];
      if (form === 'mansard') sides.push([u, L], [end, L]);
      return sides.flatMap(([n, r]) => [plane(n, r, steep), plane(n, r - m, s, eave + steep * m)]);
    }
    case 'jerkinhead': {
      // A gable whose ends are clipped near the ridge by small steep hips.
      const clipped = eave + s * W * 0.6;
      return [
        plane(v, W),
        plane(back, W),
        plane(u, L, tan(60), clipped),
        plane(end, L, tan(60), clipped),
      ];
    }
    case 'barrel':
    case 'arch': {
      // Tangent planes per side approximate a curve: a shallow barrel or a tall arched hut.
      const rise = form === 'barrel' ? Math.min(3.2, W * 0.22) : Math.min(W * 0.8, 8);
      const k = rise / (W * W);
      const at = form === 'barrel' ? [0.18, 0.5, 0.82] : [0.12, 0.35, 0.58, 0.8, 0.95];
      return [v, back].flatMap((n) =>
        at.map((f) => {
          const d = f * W;
          return { n, c, reach: d, slope: 2 * k * d, base: eave + k * (W * W - d * d) };
        }),
      );
    }
  }
}

/** Fit a roof under a height budget without flattening its ridge. All symmetric
 * forms peak over the centre; a shed peaks at the back and a saltbox off-centre. */
export function lowRoof(
  form: RoofForm,
  box: Box,
  eave: number,
  pitch: number,
  limit: number,
): Plane[] {
  const planes = roofPlanes(form, box, eave, pitch);
  const rise =
    form === 'shed'
      ? 2 * box.W * tan(pitch)
      : form === 'saltbox'
        ? 0.6 * box.W * tan(pitch)
        : roofAt(planes, box.c) - eave;
  if (rise > limit) {
    const scale = limit / rise;
    for (const plane of planes) {
      plane.slope *= scale;
      plane.base = eave + (plane.base - eave) * scale;
    }
  }
  return planes;
}

export const roofAt = (planes: Plane[], p: Pt) =>
  planes.reduce((m, pl) => Math.min(m, height(pl, p)), Infinity);

/**
 * Walls from `base` up to the roof, then the roof faces. Pitched roofs overhang by `overhang`
 * metres; they are only used on convex footprints. Returns the roof height function.
 */
export function roofed(
  mb: MeshBuilder,
  ring: Pt[],
  base: number,
  planes: Plane[],
  wall: THREE.Color,
  roof: THREE.Color,
  overhang = 0,
): Roof {
  const top = (p: Pt) => roofAt(planes, p);
  for (let i = 0; i < ring.length; i++) {
    const [a, b] = [ring[i], ring[(i + 1) % ring.length]];
    const ts = kinks(planes, a, b);
    const n: Pt = [b[1] - a[1], -(b[0] - a[0])];
    const lerp = (t: number): Pt => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    for (let q = 0; q < ts.length - 1; q++) {
      const [p0, p1] = [lerp(ts[q]), lerp(ts[q + 1])];
      mb.quad(
        [p0[0], base, p0[1]],
        [p1[0], base, p1[1]],
        [p1[0], top(p1), p1[1]],
        [p0[0], top(p0), p0[1]],
        wall,
        [n[0], 0, n[1]],
      );
    }
  }
  const eaves = overhang ? offset(ring, overhang) : ring;
  for (const { face, plane } of faces(planes, eaves)) mb.poly(face, (p) => height(plane, p), roof);
  return top;
}

/** Shares of the way from `a` to `b` where the roof changes plane, 0 and 1 included, so gables
 * get their triangle. */
function kinks(planes: Plane[], a: Pt, b: Pt): number[] {
  const ts = [0, 1];
  for (let j = 0; j < planes.length; j++)
    for (let k = j + 1; k < planes.length; k++) {
      const [j0, j1] = [height(planes[j], a), height(planes[j], b)];
      const [k0, k1] = [height(planes[k], a), height(planes[k], b)];
      const den = j1 - j0 - (k1 - k0);
      if (Math.abs(den) < 1e-9) continue;
      const t = (k0 - j0) / den;
      if (t > 0.001 && t < 0.999) ts.push(t);
    }
  return ts.sort((x, y) => x - y);
}

/** The part of `eaves` that each plane roofs. */
function faces(planes: Plane[], eaves: Pt[]): { face: Pt[]; plane: Plane }[] {
  return planes.flatMap((plane, k) => {
    let face = eaves;
    for (let j = 0; j < planes.length && face.length >= 3; j++)
      if (j !== k) face = clip(face, (p) => height(planes[j], p) - height(plane, p));
    return face.length >= 3 ? [{ face, plane }] : [];
  });
}

/** Boards `depth` deep along every edge of a roof with a deep `overhang`, and its boarded
 * underside: such eaves are seen from the street. */
export function eaveBoards(
  mb: MeshBuilder,
  ring: Pt[],
  planes: Plane[],
  overhang: number,
  depth: number,
  col: THREE.Color,
) {
  const eaves = offset(ring, overhang);
  for (let i = 0; i < eaves.length; i++) {
    const [a, b] = [eaves[i], eaves[(i + 1) % eaves.length]];
    const ts = kinks(planes, a, b);
    for (let q = 0; q < ts.length - 1; q++) {
      const [p0, p1] = [ts[q], ts[q + 1]].map(
        (t): Pt => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
      );
      const [h0, h1] = [roofAt(planes, p0), roofAt(planes, p1)];
      mb.quad(
        [p0[0], h0 - depth, p0[1]],
        [p1[0], h1 - depth, p1[1]],
        [p1[0], h1, p1[1]],
        [p0[0], h0, p0[1]],
        col,
        [b[1] - a[1], 0, a[0] - b[0]],
      );
    }
  }
  if (mb.far) return;
  for (const { face, plane } of faces(planes, eaves)) {
    const at = (p: Pt): V3 => [p[0], height(plane, p) - depth / 2, p[1]];
    for (let i = 1; i + 1 < face.length; i++)
      mb.tri(at(face[0]), at(face[i]), at(face[i + 1]), col, [0, -1, 0]);
  }
}

/** A flat roof at `h` behind a parapet band of `parapet` metres. Safe on concave rings. */
export function flatRoofed(
  mb: MeshBuilder,
  ring: Pt[],
  base: number,
  h: number,
  wall: THREE.Color,
  roof: THREE.Color,
  parapet: number,
  cap: THREE.Color,
): Roof {
  for (let i = 0; i < ring.length; i++) {
    const [p, q] = [ring[i], ring[(i + 1) % ring.length]];
    const n: Pt = [q[1] - p[1], -(q[0] - p[0])];
    mb.wall(p, q, base, h, wall, n);
    if (parapet > 0) mb.wall(p, q, h, h + parapet, cap, n);
  }
  if (parapet > 0) cornice(mb, ring, h, cap);
  mb.poly(ring, h, roof);
  return () => h;
}
