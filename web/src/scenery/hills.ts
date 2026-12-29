// Land beyond the laid-out countryside: flat where they meet, then rolling hills out past where
// the fog is solid, so the world has no visible edge. Decoration only; nothing can be built here.
import * as THREE from 'three';
import { MeshBuilder, type V3 } from '../building-kit/mesh.ts';
import type { Pt } from '../building-kit/polygon.ts';
import { hilly, wildLift } from '../relief.ts';
import type { Land } from './land.ts';
import { fbm, hash2, rng } from './noise.ts';
import { weather } from './terrain.ts';

/** Triangles along each side of every ring; they widen with distance. On a hilly map they are
 * finer, for the cliffs that carry on from it. */
const SIDE = 80;
const HILLY_SIDE = 140;
const FIRST_RING = 140;
const HILLY_FIRST_RING = 80;
const RING_GROWTH = 1.15;
const HILLY_RING_GROWTH = 1.09;
/** The first ring starts this far under the countryside, whose border is up to a cell uneven. */
const TUCK = 60;
/** Under hilly countryside also this far down, or a coarse triangle would stick out of it. */
const TUCK_DEPTH = 14;

const { smoothstep } = THREE.MathUtils;

/** Metres outside the countryside; 0 within it. */
function outside(land: Land, x: number, y: number): number {
  const [x0, y0, x1, y1] = land.extent;
  return Math.hypot(Math.max(x0 - x, 0, x - x1), Math.max(y0 - y, 0, y - y1));
}

/** Metres above the plain past the countryside: the land's own height, plus mountains that rise
 * with distance except along the river, whose valley opens. */
function height(land: Land, x: number, y: number): number {
  const d = outside(land, x, y);
  if (d === 0) return wildLift(x, y);
  const size = land.extent[2] - land.extent[0];
  const river = land.riverDistance(x, y);
  // The flat valley floor stays wider than the triangles there, so none bridges the river.
  const floor = 160 + d * 0.3;
  const valley = smoothstep(river, floor, floor + 1500);
  // On a hilly map they start sooner here and later there, or snow would lie in a square.
  const late = hilly() ? fbm(x / 2600 - 3, y / 2600 + 9, 67) * size * 0.3 : 0;
  const rise = smoothstep(d - late, 0, size * 0.55);
  const shape = Math.max(0, fbm(x / 3400 + 7, y / 3400 - 5, 31) - 0.22) / 0.5;
  return wildLift(x, y) + size * 0.05 * rise * valley * shape;
}

/** Ground height: 0 on flat countryside and along the river. `blur` evens it out over that many
 * metres: triangles wider than a cliff would make spikes of it. */
export function hillHeight(land: Land, x: number, y: number, blur = 0): number {
  if (!hilly() || blur <= 0) return height(land, x, y);
  let sum = height(land, x, y);
  for (let k = 0; k < 8; k++) {
    const [a, r] = [(k * Math.PI) / 4, k % 2 ? blur : blur / 2];
    sum += height(land, x + Math.cos(a) * r, y + Math.sin(a) * r);
  }
  // Evened out, a bank would rise over the river.
  const bank = land.riverDistance(x, y) - 40 - outside(land, x, y) * 0.15;
  return Math.min(sum / 9, Math.max(bank, 0) * 0.3);
}

/** A clump of canopy where the countryside's woods carry on. */
export interface Grove {
  x: number;
  y: number;
  height: number;
  radius: number;
}

/** One place for a grove per this many square metres of woods. */
const GROVE_AREA = 85 * 85;

/**
 * Rings of triangles from the countryside's border out to `reach` metres beyond it, with groves
 * out to `wooded` metres. Groves stand on the triangles, which cut corners off `hillHeight`.
 */
export function hillsGeometry(
  land: Land,
  reach: number,
  wooded: number,
): { geometry: THREE.BufferGeometry; groves: Grove[] } {
  const [x0, y0, x1, y1] = land.extent;
  const [cx, cy, hx, hy] = [(x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2, (y1 - y0) / 2];
  const side = hilly() ? HILLY_SIDE : SIDE;
  const tuck = hilly() ? TUCK_DEPTH : 0;
  const growth = hilly() ? HILLY_RING_GROWTH : RING_GROWTH;
  const around = side * 4;
  const unit = Array.from({ length: around }, (_, i): Pt => {
    const t = ((i % side) / side) * 2 - 1;
    return [[t, -1] as Pt, [1, t] as Pt, [-t, 1] as Pt, [-1, -t] as Pt][Math.floor(i / side)];
  });
  const ring = (d: number, step: number, n: number): V3[] =>
    unit.map(([ux, uy], i) => {
      const out = d + (n > 1 ? (hash2(i, n) - 0.5) * step * 0.5 : 0);
      const slide = n > 1 ? (hash2(n, i) - 0.5) * 0.7 * (2 / side) : 0;
      const [sx, sy] = Math.abs(uy) === 1 && Math.abs(ux) < 1 ? [slide, 0] : [0, slide];
      const corner = Math.abs(ux) === 1 && Math.abs(uy) === 1;
      const x = cx + (ux + (corner ? 0 : sx)) * (hx + out);
      const y = cy + (uy + (corner ? 0 : sy)) * (hy + out);
      // The first rings are fine enough to meet the countryside as it is.
      const blur = Math.max(0, step - HILLY_FIRST_RING) * 1.3;
      return [x, hillHeight(land, x, y, blur) - (n ? 0 : tuck), y];
    });
  const groves: Grove[] = [];
  const random = rng(6161);
  const mb = new MeshBuilder();
  const color = new THREE.Color();
  const [ab, ac, normal] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
  const tri = (a: V3, b: V3, c: V3) => {
    const [mx, my] = [(a[0] + b[0] + c[0]) / 3, (a[2] + b[2] + c[2]) / 3];
    const patch = land.patch(mx, my);
    // Bare earth reads as a scar on triangles this large.
    color.set(land.biome.ground[patch === 'dirt' ? 'meadow' : patch]);
    ab.set(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    ac.set(c[0] - a[0], c[1] - a[1], c[2] - a[2]);
    normal.crossVectors(ab, ac);
    const places = Math.abs(normal.y) / 2 / GROVE_AREA;
    normal.normalize();
    if (normal.y < 0) normal.negate();
    const slope = Math.hypot(normal.x, normal.z) / normal.y;
    weather(color, land.biome, slope, (a[1] + b[1] + c[1]) / 3);
    color.multiplyScalar(1 + (hash2(Math.floor(mx), Math.floor(my)) - 0.5) * 0.05);
    mb.tri(a, b, c, color, normal.toArray());
    if (outside(land, mx, my) > wooded || slope > 0.32) return;
    for (let k = Math.floor(places + random()); k > 0; k--) {
      let [u, v] = [random(), random()];
      if (u + v > 1) [u, v] = [1 - u, 1 - v];
      const [x, height, y] = a.map((p, i) => p + (b[i] - p) * u + (c[i] - p) * v);
      const radius = 24 + random() * 26;
      if (outside(land, x, y) < radius || land.waterDistance(x, y) < radius) continue;
      if (land.woods(x, y)) groves.push({ x, y, height, radius });
    }
  };
  let inner = ring(-TUCK, 0, 0);
  for (
    let d = 0, step = hilly() ? HILLY_FIRST_RING : FIRST_RING, n = 1;
    d < reach;
    n++, step *= growth
  ) {
    const outer = ring(d, step, n);
    for (let i = 0; i < around; i++) {
      const j = (i + 1) % around;
      if (hash2(i, n * 5) < 0.5) {
        tri(inner[i], outer[i], outer[j]);
        tri(inner[i], outer[j], inner[j]);
      } else {
        tri(inner[i], outer[i], inner[j]);
        tri(outer[i], outer[j], inner[j]);
      }
    }
    inner = outer;
    d += step;
  }
  return { geometry: mb.geometry(), groves };
}

/** The hills and their groves. Draw before the flat countryside. */
export function hills(land: Land, reach: number, order: number): THREE.Group {
  const group = new THREE.Group();
  const wooded = (land.extent[2] - land.extent[0]) * 0.45;
  const { geometry, groves } = hillsGeometry(land, reach, wooded);
  const ground = new THREE.Mesh(
    geometry,
    new THREE.MeshLambertMaterial({
      vertexColors: true,
      // Hills hide what is behind them, so unlike the flat layers they write depth. The offset
      // lets those layers, and the river, draw over the parts that lie level with them.
      polygonOffset: true,
      polygonOffsetFactor: 2,
      polygonOffsetUnits: 16,
    }),
  );
  ground.renderOrder = order;
  ground.frustumCulled = false;
  const canopy = new THREE.InstancedMesh(
    new THREE.IcosahedronGeometry(1, 0),
    new THREE.MeshLambertMaterial({ flatShading: true }),
    groves.length,
  );
  canopy.frustumCulled = false;
  const [m, q, p, s, c] = [
    new THREE.Matrix4(),
    new THREE.Quaternion(),
    new THREE.Vector3(),
    new THREE.Vector3(),
    new THREE.Color(),
  ];
  const { snowLine } = land.biome;
  const snow = new THREE.Color(land.biome.ground.snow);
  for (const [i, g] of groves.entries()) {
    const pick = hash2(Math.floor(g.x), Math.floor(g.y));
    q.setFromAxisAngle(THREE.Object3D.DEFAULT_UP, pick * 6);
    m.compose(p.set(g.x, g.height, g.y), q, s.set(g.radius, 9 + g.radius * 0.18, g.radius));
    canopy.setMatrixAt(i, m);
    c.set(land.biome.canopy[Math.floor(pick * land.biome.canopy.length)]);
    if (snowLine !== null && g.height > snowLine) c.lerp(snow, 0.4);
    canopy.setColorAt(i, c);
  }
  group.add(ground, canopy);
  return group;
}
