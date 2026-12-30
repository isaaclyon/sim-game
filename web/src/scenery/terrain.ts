// Flat ground meshes: patchy grass, water with sandy banks, and striped fields.
import * as THREE from 'three';
import { MeshBuilder } from '../building-kit/mesh.ts';
import type { Pt } from '../building-kit/polygon.ts';
import { WATER } from '../palette.ts';
import { hilly, liftAt } from '../relief.ts';
import { type Biome, biomeOf } from './biome.ts';
import type { Field } from './fields.ts';
import { type Land, RIVER_HALF } from './land.ts';
import { fbm, hash2 } from './noise.ts';

/** How finely `groundPlane` looks under a triangle: this many steps along each side. */
const PLANE_STEPS = 4;
/** What lies on the ground is drawn in pieces too, which cut a little below the land's bumps, metres. */
const PLANE_MARGIN = 0.5;

/**
 * The plane of a ground triangle whose corners stand on the land: its slope along x and y, and how
 * far below it, in metres, a road may lie because the triangle bridges a dip.
 */
export function groundPlane(a: Pt, b: Pt, c: Pt): [number, number, number] {
  const [ha, hb, hc] = [liftAt(...a), liftAt(...b), liftAt(...c)];
  const [ux, uy, uh] = [b[0] - a[0], b[1] - a[1], hb - ha];
  const [vx, vy, vh] = [c[0] - a[0], c[1] - a[1], hc - ha];
  const area = ux * vy - uy * vx;
  let over = 0;
  for (let i = 0; i <= PLANE_STEPS; i++)
    for (let k = 0; k <= PLANE_STEPS - i; k++) {
      const [u, v] = [i / PLANE_STEPS, k / PLANE_STEPS];
      const land = liftAt(a[0] + ux * u + vx * v, a[1] + uy * u + vy * v);
      over = Math.max(over, ha + uh * u + vh * v - land);
    }
  return [(uh * vy - vh * uy) / area, (vh * ux - uh * vx) / area, over + PLANE_MARGIN];
}

const { smoothstep } = THREE.MathUtils;
const over = new THREE.Color();

/** Bares the rock of steep ground, reddens a desert's tables and lays snow on high ground, over the
 * ground's own `color` at a sim point. */
export function weather(color: THREE.Color, biome: Biome, slope: number, height: number, at: Pt) {
  const { ground, snowLine, table } = biome;
  // Level lines round every hill would look painted on.
  const ragged = (fbm(at[0] / 420 + 5, at[1] / 420 - 8, 23) - 0.5) * 2;
  if (table !== null) color.lerp(over.set(table), 0.5 * smoothstep(height + ragged * 5, 6, 30));
  if (slope >= 0.24) {
    over.set(slope >= 0.48 ? ground.cliffDark : ground.cliff);
    color.lerp(over, Math.min(1, (slope - 0.24) / 0.11));
  } else if (snowLine !== null)
    color.lerp(over.set(ground.snow), smoothstep(height + ragged * 34, snowLine, snowLine + 40));
}

/** Jittered triangles `cell` metres wide, each coloured by the patch under its centre. */
export function groundGeometry(land: Land, cell: number): THREE.BufferGeometry {
  const [x0, y0, x1, y1] = land.extent;
  const [i0, k0] = [Math.floor(x0 / cell), Math.floor(y0 / cell)];
  const [i1, k1] = [Math.ceil(x1 / cell), Math.ceil(y1 / cell)];
  // Inner vertices move up to a third of a cell; border vertices stay on the extent.
  const vertex = (i: number, k: number): Pt => {
    const edge = i === i0 || i === i1 || k === k0 || k === k1;
    const j = edge ? 0 : cell * 0.35;
    return [i * cell + (hash2(i * 3 + 1, k) - 0.5) * j, k * cell + (hash2(i, k * 3 + 2) - 0.5) * j];
  };
  // One instance per patch: four ground points and two paints, rather than six
  // independent vertices with repeated height, normal, colour and index.
  const count = (i1 - i0) * (k1 - k0);
  const ab = new THREE.InstancedBufferAttribute(new Float32Array(count * 4), 4);
  const cd = new THREE.InstancedBufferAttribute(new Float32Array(count * 4), 4);
  const paints = new THREE.InstancedInterleavedBuffer(new Uint16Array(count * 8), 8);
  const first = new THREE.InterleavedBufferAttribute(paints, 3, 0, true);
  const second = new THREE.InterleavedBufferAttribute(paints, 3, 4, true);
  const planes = hilly()
    ? new THREE.InstancedInterleavedBuffer(new Float32Array(count * 6), 6)
    : null;
  const color = new THREE.Color();
  const { ground } = land.biome;
  let n = 0;
  const paint = (attr: THREE.InterleavedBufferAttribute, a: Pt, b: Pt, c: Pt) => {
    const [cx, cy] = [(a[0] + b[0] + c[0]) / 3, (a[1] + b[1] + c[1]) / 3];
    color.set(ground[land.patch(cx, cy)]);
    const plane = planes ? groundPlane(a, b, c) : null;
    if (plane) {
      const height = (liftAt(...a) + liftAt(...b) + liftAt(...c)) / 3;
      weather(color, land.biome, Math.hypot(plane[0], plane[1]), height, [cx, cy]);
      planes?.set(plane, n * 6 + (attr === first ? 0 : 3));
    }
    // A faint per-triangle shade keeps large patches from looking flat.
    color.multiplyScalar(1 + (hash2(Math.floor(cx), Math.floor(cy)) - 0.5) * 0.035);
    attr.setXYZ(n, color.r, color.g, color.b);
  };
  for (let i = i0; i < i1; i++)
    for (let k = k0; k < k1; k++) {
      const [a, b, c, d] = [vertex(i, k), vertex(i + 1, k), vertex(i + 1, k + 1), vertex(i, k + 1)];
      // Rotate the template by a corner to take the other diagonal.
      if (hash2(i, k) < 0.5) {
        ab.setXYZW(n, ...a, ...b);
        cd.setXYZW(n, ...c, ...d);
        paint(first, a, b, c);
        paint(second, a, c, d);
      } else {
        ab.setXYZW(n, ...d, ...a);
        cd.setXYZW(n, ...b, ...c);
        paint(first, a, b, d);
        paint(second, b, c, d);
      }
      n++;
    }
  const g = new THREE.InstancedBufferGeometry();
  g.instanceCount = count;
  // Template x selects a corner, y the paint. Wound up as ACB, ADC.
  g.setAttribute(
    'position',
    new THREE.Float32BufferAttribute([0, 0, 0, 2, 0, 0, 1, 0, 0, 0, 1, 0, 3, 1, 0, 2, 1, 0], 3),
  );
  g.setAttribute('normal', new THREE.Float32BufferAttribute(Array(6).fill([0, 1, 0]).flat(), 3));
  g.setAttribute('ab', ab);
  g.setAttribute('cd', cd);
  g.setAttribute('color', first);
  g.setAttribute('second', second);
  if (planes) {
    g.setAttribute('plane', new THREE.InterleavedBufferAttribute(planes, 3, 0));
    g.setAttribute('secondPlane', new THREE.InterleavedBufferAttribute(planes, 3, 3));
  }
  g.boundingSphere = new THREE.Sphere(
    new THREE.Vector3(((i0 + i1) * cell) / 2, 0, ((k0 + k1) * cell) / 2),
    (Math.hypot(i1 - i0, k1 - k0) * cell) / 2,
  );
  return g;
}

/** Expand the shared ground template before Lambert lighting and shadow lookup. */
/** With `hills` it hides what is behind it, as flat ground never does, and has `landPlane` for `lift`. */
export function groundMaterial(hills = false) {
  const material = new THREE.MeshLambertMaterial({ vertexColors: true, depthWrite: hills });
  material.customProgramCacheKey = () => `ground-${hills}`;
  material.onBeforeCompile = (shader) => {
    shader.vertexShader = `attribute vec4 ab, cd;
      attribute vec3 second;
      ${hills ? 'attribute vec3 plane, secondPlane;\nvec3 landPlane;' : ''}
      ${shader.vertexShader}`.replace(
      '#include <begin_vertex>',
      `vec2 point = position.x < 1.5
        ? (position.x < 0.5 ? ab.xy : ab.zw)
        : (position.x < 2.5 ? cd.xy : cd.zw);
      vec3 transformed = vec3(point.x, 0.0, point.y);
      if (position.y > 0.5) vColor.rgb = second;
      ${hills ? 'landPlane = position.y > 0.5 ? secondPlane : plane;' : ''}`,
    );
  };
  return material;
}

/** Shore, bank, then three depths, each drawn over the last. */
const RINGS: [number, number][] = [
  [9, WATER.shore],
  [3, WATER.bank],
  [0, WATER.shallow],
  [-6, WATER.mid],
  [-16, WATER.deep],
];

/** The lake, and the river running on for `reach` metres past the countryside at both ends. */
export function waterGeometry(land: Land, reach = 0): THREE.BufferGeometry {
  const mb = new MeshBuilder();
  const [, y0, , y1] = land.extent;
  const river: Pt[] = [];
  for (let y = y0 - Math.ceil(reach / 25) * 25; y <= y1 + reach + 25; y += 25)
    river.push([land.riverX(y), y]);
  for (const [d, hex] of RINGS) {
    const color = new THREE.Color(hex);
    mb.poly(land.lakeRing(d), 0, color);
    // The river is narrower than the lake, so its deepest band is thinner.
    const half = RIVER_HALF + Math.max(d, -10);
    for (let i = 0; i + 1 < river.length; i++) ribbon(mb, river[i], river[i + 1], half, color);
  }
  return mb.geometry();
}

function ribbon(mb: MeshBuilder, a: Pt, b: Pt, half: number, color: THREE.Color) {
  const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
  const [nx, ny] = [(-(b[1] - a[1]) / l) * half, ((b[0] - a[0]) / l) * half];
  // Extend each piece by a little so bends leave no gaps.
  const [ex, ey] = [((b[0] - a[0]) / l) * half * 0.3, ((b[1] - a[1]) / l) * half * 0.3];
  const [p, q] = [
    [a[0] - ex, a[1] - ey],
    [b[0] + ex, b[1] + ey],
  ];
  mb.quad(
    [p[0] + nx, 0, p[1] + ny],
    [q[0] + nx, 0, q[1] + ny],
    [q[0] - nx, 0, q[1] - ny],
    [p[0] - nx, 0, p[1] - ny],
    color,
    [0, 1, 0],
  );
}

/** Crop rows 7 m apart, alternating slightly in shade. */
export function fieldsGeometry(fields: Field[], biome: Biome = biomeOf()): THREE.BufferGeometry {
  const mb = new MeshBuilder();
  const color = new THREE.Color();
  for (const { corners, crop } of fields) {
    const [a, b, , d] = corners;
    const depth = Math.hypot(d[0] - a[0], d[1] - a[1]);
    const [vx, vy] = [(d[0] - a[0]) / depth, (d[1] - a[1]) / depth];
    for (let s = 0, row = 0; s < depth - 0.5; s += 7, row++) {
      const t = Math.min(depth, s + 6.4);
      color.set(biome.ground[crop]).multiplyScalar(row % 2 ? 0.94 : 1);
      const at = (p: Pt, m: number): Pt => [p[0] + vx * m, p[1] + vy * m];
      mb.poly([at(a, s), at(b, s), at(b, t), at(a, t)], 0, color);
    }
  }
  return mb.geometry();
}
