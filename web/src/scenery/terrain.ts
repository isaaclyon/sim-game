// Flat ground meshes: patchy grass, water with sandy banks, and striped fields.
import * as THREE from 'three';
import { MeshBuilder } from '../building-kit/mesh.ts';
import type { Pt } from '../building-kit/polygon.ts';
import { hilly, liftAt, RELIEF } from '../relief.ts';
import { type Biome, biomeOf } from './biome.ts';
import type { Field } from './fields.ts';
import type { Land } from './land.ts';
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
const [over, dark] = [new THREE.Color(), new THREE.Color()];
/** Slopes from which rock begins to show and is all there is, then those where it darkens. */
const ROCK: [number, number] = [0.22, 0.34];
const ROCK_DARK: [number, number] = [0.4, 0.56];
/** Snow lies on slopes this many times as steep before rock shows through. */
const CLINGS = 2.1;
/** How much lighter ground is for the slope it faces the upper left with. */
const SHADE = 1.3;

/** How deep snow lies at a height, 0 to 1. `far` past the countryside, where mountains stand several
 * times as high, it starts higher. */
export function snowAt(biome: Biome, height: number, [x, y]: Pt, far = 0): number {
  if (biome.snowLine === null) return 0;
  const line = biome.snowLine + Math.min(Math.max(far, 0) * 0.035, 230);
  // A level line round every hill would look painted on; far off, triangles are too large for it.
  const ragged = (fbm(x / 420 + 5, y / 420 - 8, 23) - 0.5) * 68 * Math.max(0, 1 - far / 3000);
  return smoothstep(height + ragged, line, line + 40 + Math.max(far, 0) * 0.01);
}

/** Reddens a desert's tables and lays snow on high ground, over the ground's own `color` at a sim
 * point. Answers how deep the snow is. */
export function weather(color: THREE.Color, biome: Biome, height: number, at: Pt, far = 0) {
  const { ground, table } = biome;
  if (table !== null) {
    const ragged = (fbm(at[0] / 420 + 5, at[1] / 420 - 8, 23) - 0.5) * 10;
    color.lerp(over.set(table), 0.5 * smoothstep(height + ragged, 6, 30));
  }
  // Hills are drier towards their tops, which tells them from valleys when seen from above.
  else color.lerp(over.set(ground.meadow), 0.45 * smoothstep(height, 25, 150));
  const snow = snowAt(biome, height, at, far);
  if (snow > 0) color.lerp(over.set(ground.snow), snow);
  return snow;
}

/** Bares the rock of ground so steep, over what lies on it. */
export function bare(color: THREE.Color, { ground }: Biome, steep: number, snow = 0) {
  const slope = steep / (1 + (CLINGS - 1) * snow);
  if (slope < ROCK[0]) return;
  over.set(ground.cliff).lerp(dark.set(ground.cliffDark), smoothstep(slope, ...ROCK_DARK));
  color.lerp(over, smoothstep(slope, ...ROCK));
}

const middle = (a: Pt, b: Pt): Pt => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];

/** Marks the cells with a cliff in them, and those round them, where triangles must be small. */
function steepCells(cols: number, rows: number, at: (i: number, k: number) => Pt): Uint8Array {
  const out = new Uint8Array(cols * rows);
  if (!hilly()) return out;
  const lift = new Float32Array((cols + 1) * (rows + 1));
  for (let i = 0, o = 0; i <= cols; i++)
    for (let k = 0; k <= rows; k++, o++) lift[o] = liftAt(...at(i, k));
  const [a, b] = [at(0, 0), at(1, 0)];
  const most = 0.26 * Math.hypot(a[0] - b[0], a[1] - b[1]);
  for (let i = 0; i < cols; i++)
    for (let k = 0; k < rows; k++) {
      const o = i * (rows + 1) + k;
      const four = [lift[o], lift[o + 1], lift[o + rows + 1], lift[o + rows + 2]];
      if (Math.max(...four) - Math.min(...four) < most) continue;
      for (let u = Math.max(i - 1, 0); u <= Math.min(i + 1, cols - 1); u++)
        for (let v = Math.max(k - 1, 0); v <= Math.min(k + 1, rows - 1); v++) out[u * rows + v] = 1;
    }
  return out;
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
  const [cols, rows] = [i1 - i0, k1 - k0];
  const cliffs = steepCells(cols, rows, (i, k) => vertex(i0 + i, k0 + k));
  // Ground under open water is never seen, but far off it would show through as specks.
  const pieces = new Uint8Array(cols * rows);
  for (let i = 0, o = 0; i < cols; i++)
    for (let k = 0; k < rows; k++, o++) {
      const [x, y] = [(i0 + i + 0.5) * cell, (k0 + k + 0.5) * cell];
      const under = land.waterDistance(x, y) < -1.5 * cell;
      pieces[o] = under ? 0 : cliffs[o] ? 4 : 1;
    }
  // Sides with a halved cell across them, in the order a cell's corners run. A whole cell takes
  // the middle of such a side as a corner too: a straight side past it would leave a crack.
  const across = (i: number, k: number) => {
    const split = (u: number, v: number) =>
      u >= 0 && v >= 0 && u < cols && v < rows && pieces[u * rows + v] === 4;
    return [split(i, k - 1), split(i + 1, k), split(i, k + 1), split(i - 1, k)];
  };
  let count = 0;
  for (let i = 0, o = 0; i < cols; i++)
    for (let k = 0; k < rows; k++, o++)
      count += pieces[o] === 1 ? 1 + Math.ceil(across(i, k).filter(Boolean).length / 2) : pieces[o];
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
      weather(color, land.biome, height, [cx, cy]);
      planes?.set(plane, n * 6 + (attr === first ? 0 : 3));
    }
    // A faint per-triangle shade keeps large patches from looking flat.
    color.multiplyScalar(1 + (hash2(Math.floor(cx), Math.floor(cy)) - 0.5) * 0.035);
    attr.setXYZ(n, color.r, color.g, color.b);
  };
  const quad = (a: Pt, b: Pt, c: Pt, d: Pt, turned: boolean) => {
    // Rotate the template by a corner to take the other diagonal.
    if (turned) {
      ab.setXYZW(n, ...a, ...b);
      cd.setXYZW(n, ...c, ...d);
      paint(first, a, b, c);
      if (c === d) paint(second, a, b, c);
      else paint(second, a, c, d);
    } else {
      ab.setXYZW(n, ...d, ...a);
      cd.setXYZW(n, ...b, ...c);
      paint(first, a, b, d);
      paint(second, b, c, d);
    }
    n++;
  };
  for (let i = i0; i < i1; i++)
    for (let k = k0; k < k1; k++) {
      const parts = pieces[(i - i0) * rows + k - k0];
      if (!parts) continue;
      const [a, b, c, d] = [vertex(i, k), vertex(i + 1, k), vertex(i + 1, k + 1), vertex(i, k + 1)];
      const turned = hash2(i, k) < 0.5;
      if (parts === 1) {
        const corners = [a, b, c, d];
        const middles = across(i - i0, k - k0).map(
          (on, e) => on && middle(corners[e], corners[(e + 1) % 4]),
        );
        const from = middles.findIndex(Boolean);
        if (from < 0) {
          quad(a, b, c, d, turned);
          continue;
        }
        // Once round from a middle, and a fan from it, two triangles at a time.
        const round = [0, 1, 2, 3].flatMap((e) => {
          const side = (from + e) % 4;
          const m = middles[side];
          return m ? [m, corners[(side + 1) % 4]] : [corners[(side + 1) % 4]];
        });
        for (let e = 1; e + 1 < round.length; e += 2)
          quad(round[0], round[e], round[e + 1], round[e + 2] ?? round[e + 1], true);
        continue;
      }
      const [ab, bc, cd, da] = [middle(a, b), middle(b, c), middle(c, d), middle(d, a)];
      const m = middle(ab, cd);
      // The diagonal that lies along the cliff keeps its edge from looking like a saw.
      const along = Math.abs(liftAt(...a) - liftAt(...c)) < Math.abs(liftAt(...b) - liftAt(...d));
      quad(a, ab, m, da, along);
      quad(ab, b, bc, m, along);
      quad(m, bc, c, cd, along);
      quad(da, m, cd, d, along);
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

/** Rock shows where the land itself is steep, not where a triangle happens to be, and light falls on
 * the land's own slope: triangles would give every cliff a row of teeth. */
const BARE = `
  float landWide = max(landBox.z * 0.6, length(fwidth(vLandAt)));
  vec2 landRise = vec2(
    landLift(vLandAt + vec2(landWide, 0.0)) - landLift(vLandAt - vec2(landWide, 0.0)),
    landLift(vLandAt + vec2(0.0, landWide)) - landLift(vLandAt - vec2(0.0, landWide))
  ) / (2.0 * landWide);
  float landSteep = length(landRise);
  float landHeld = landSteep / (1.0 + ${(CLINGS - 1).toFixed(2)} * smoothstep(snowLine, snowLine + 40.0, landLift(vLandAt)));
  diffuseColor.rgb = mix(
    diffuseColor.rgb,
    mix(rock, rockDark, smoothstep(${ROCK_DARK.join(', ')}, landHeld)),
    smoothstep(${ROCK.join(', ')}, landHeld)
  );
  // Slopes this gentle hardly change how light falls on them, and from above that is all there is to see.
  diffuseColor.rgb *= 1.0 + clamp(dot(landRise, vec2(1.0, -1.0)) * ${SHADE.toFixed(1)}, -0.2, 0.13);`;
const SLOPED = `
  normal = normalize((viewMatrix * vec4(
    -landRise.x * ${RELIEF.toFixed(1)}, 1.0, landRise.y * ${RELIEF.toFixed(1)}, 0.0)).xyz);`;

/** Expands the shared ground template before Lambert lighting and shadow lookup. With the `hills` of
 * a biome it hides what is behind it, as flat ground never does, and has `landPlane` for `lift`. */
export function groundMaterial(hills: Biome | null = null) {
  const material = new THREE.MeshLambertMaterial({
    vertexColors: true,
    depthWrite: hills !== null,
  });
  material.customProgramCacheKey = () => `ground-${hills !== null}`;
  material.onBeforeCompile = (shader) => {
    if (hills) {
      shader.uniforms.rock = { value: new THREE.Color(hills.ground.cliff) };
      shader.uniforms.rockDark = { value: new THREE.Color(hills.ground.cliffDark) };
      shader.uniforms.snowLine = { value: hills.snowLine ?? 1e6 };
      shader.fragmentShader =
        `uniform vec3 rock, rockDark;\nuniform float snowLine;\n${shader.fragmentShader}`
          .replace('#include <color_fragment>', `#include <color_fragment>\n${BARE}`)
          .replace(
            '#include <normal_fragment_begin>',
            `#include <normal_fragment_begin>\n${SLOPED}`,
          );
    }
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
