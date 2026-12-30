// Land beyond the laid-out countryside, out past where the fog is solid, so the world has no
// visible edge. The sim made it with the map (ADR 0103); nothing can be built here.
import * as THREE from 'three';
import { MeshBuilder, type V3 } from '../building-kit/mesh.ts';
import type { Pt } from '../building-kit/polygon.ts';
import { hilly, liftAt, wildLift } from '../relief.ts';
import type { Land } from './land.ts';
import { hash2, rng } from './noise.ts';
import { bare, snowAt, weather } from './terrain.ts';

/** Triangles along each side of every ring; they widen with distance. */
const SIDE = 280;
const FIRST_RING = 45;
const RING_GROWTH = 1.05;
/** The first ring starts this far under the countryside, whose border is up to a cell uneven. */
const TUCK = 60;
/** Under hilly countryside also this far down, or a coarse triangle would stick out of it. */
const TUCK_DEPTH = 14;

const { smoothstep } = THREE.MathUtils;

/** Ground height at a corner of triangles `step` metres wide: evened out a little where they are
 * too wide for a cliff, low beside water, so that none bridges a river, and under it below it. */
export function hillHeight(land: Land, x: number, y: number, step = 0): number {
  const shore = land.waterDistance(x, y);
  // Deeper far off, where depths are too coarse to tell a shallow bed from the water over it.
  if (shore < 0) return Math.max(shore * 0.2, -25 - Math.max(land.outside(x, y), 0) * 0.02);
  let height = wildLift(x, y);
  const blur = Math.max(0, step - FIRST_RING) * 0.45;
  if (blur > 0) {
    for (const [dx, dy] of [
      [1, 0],
      [0, 1],
      [-1, 0],
      [0, -1],
    ])
      height += wildLift(x + dx * blur, y + dy * blur);
    height /= 5;
  }
  const wide = Math.max(0, step - FIRST_RING);
  return wide ? height * smoothstep(shore, wide * 0.7, wide * 2.5) : height;
}

/** A clump of canopy where the countryside's woods carry on. */
export interface Grove {
  x: number;
  y: number;
  height: number;
  radius: number;
}

/** Square metres of woods for each clump in them, as a multiple of its radius squared. */
const ROOM = 7;
/** Clumps are this wide where trees stop, and this many metres on they are as wide as they get. */
const CLUMP: [number, number] = [12, 44];
const CLUMP_REACH = 4500;

/** Clumps for a piece of ground of `area` square metres, whose places `pick` chooses. */
function plant(
  land: Land,
  groves: Grove[],
  random: () => number,
  area: number,
  past: number,
  pick: () => [number, number, number],
) {
  const size = CLUMP[0] + (CLUMP[1] - CLUMP[0]) * smoothstep(past, 0, CLUMP_REACH);
  for (let k = Math.floor(area / (ROOM * size * size) + random()); k > 0; k--) {
    const [x, y, height] = pick();
    const radius = size * (0.7 + random() * 0.6);
    if (land.clumped(x, y) < 0 || land.waterDistance(x, y) < radius) continue;
    if (land.streams.distance(x, y) < radius * 0.7 || !land.woods(x, y)) continue;
    if (snowAt(land.biome, height, [x, y], land.outside(x, y)) < 0.5)
      groves.push({ x, y, height, radius });
  }
}

/** Side of the squares clumps inside the countryside are placed by, metres. */
const SQUARE = 120;

/**
 * Rings of triangles from the countryside's border out to `reach` metres beyond it, with groves
 * from where its trees end out to `wooded` metres. Groves stand on the triangles, which cut corners
 * off `hillHeight`.
 */
export function hillsGeometry(
  land: Land,
  reach: number,
  wooded: number,
): { geometry: THREE.BufferGeometry; groves: Grove[] } {
  const [x0, y0, x1, y1] = land.extent;
  const [cx, cy, hx, hy] = [(x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2, (y1 - y0) / 2];
  const tuck = hilly() ? TUCK_DEPTH : 0;
  const around = SIDE * 4;
  const unit = Array.from({ length: around }, (_, i): Pt => {
    const t = ((i % SIDE) / SIDE) * 2 - 1;
    return [[t, -1] as Pt, [1, t] as Pt, [-t, 1] as Pt, [-1, -t] as Pt][Math.floor(i / SIDE)];
  });
  const ring = (d: number, step: number, n: number): V3[] =>
    unit.map(([ux, uy], i) => {
      const out = d + (n > 1 ? (hash2(i, n) - 0.5) * step * 0.5 : 0);
      const slide = n > 1 ? (hash2(n, i) - 0.5) * 0.7 * (2 / SIDE) : 0;
      const [sx, sy] = Math.abs(uy) === 1 && Math.abs(ux) < 1 ? [slide, 0] : [0, slide];
      const corner = Math.abs(ux) === 1 && Math.abs(uy) === 1;
      const x = cx + (ux + (corner ? 0 : sx)) * (hx + out);
      const y = cy + (uy + (corner ? 0 : sy)) * (hy + out);
      if (n) return [x, hillHeight(land, x, y, step), y];
      // Below the lowest ground its triangles pass over, or they would come up through it.
      let low = hillHeight(land, x, y, step);
      for (const dx of [-TUCK, 0, TUCK])
        for (const dy of [-TUCK, 0, TUCK])
          low = Math.min(low, hillHeight(land, x + dx, y + dy, step));
      return [x, low - tuck, y];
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
    const area = Math.abs(normal.y) / 2;
    normal.normalize();
    if (normal.y < 0) normal.negate();
    const slope = Math.hypot(normal.x, normal.z) / normal.y;
    const far = land.outside(mx, my);
    const snow = weather(color, land.biome, (a[1] + b[1] + c[1]) / 3, [mx, my], far);
    // A wide triangle lies less steep than the mountain it stands for.
    bare(color, land.biome, slope * (1 + Math.max(far, 0) / 9000), snow);
    color.multiplyScalar(1 + (hash2(Math.floor(mx), Math.floor(my)) - 0.5) * 0.05);
    mb.tri(a, b, c, color, normal.toArray());
    if (far > wooded || slope > 0.32) return;
    plant(land, groves, random, area, land.clumped(mx, my), () => {
      let [u, v] = [random(), random()];
      if (u + v > 1) [u, v] = [1 - u, 1 - v];
      const at = a.map((p, i) => p + (b[i] - p) * u + (c[i] - p) * v);
      return [at[0], at[2], at[1]];
    });
  };
  for (let y = y0; y < y1; y += SQUARE)
    for (let x = x0; x < x1; x += SQUARE) {
      const past = land.clumped(x + SQUARE / 2, y + SQUARE / 2);
      if (past < -SQUARE) continue;
      const area = Math.min(SQUARE, x1 - x) * Math.min(SQUARE, y1 - y);
      plant(land, groves, random, area, past, () => {
        const [u, v] = [Math.min(x + random() * SQUARE, x1), Math.min(y + random() * SQUARE, y1)];
        return [u, v, liftAt(u, v)];
      });
    }
  let inner = ring(-TUCK, 0, 0);
  for (let d = 0, step = FIRST_RING, n = 1; d < reach; n++, step *= RING_GROWTH) {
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

/** Groves stand this far past the countryside, as a share of its size. */
const WOODED = 0.45;

/** The hills and their groves. Draw before the flat countryside. */
export function hills(land: Land, reach: number, order: number): THREE.Group {
  const group = new THREE.Group();
  const wooded = (land.extent[2] - land.extent[0]) * WOODED;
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
  const floor = new THREE.Color(land.biome.ground.woodsFloor);
  for (const [i, g] of groves.entries()) {
    const pick = hash2(Math.floor(g.x), Math.floor(g.y));
    q.setFromAxisAngle(THREE.Object3D.DEFAULT_UP, pick * 6);
    m.compose(p.set(g.x, g.height, g.y), q, s.set(g.radius, 9 + g.radius * 0.18, g.radius));
    canopy.setMatrixAt(i, m);
    const { canopy: crowns, conifer, coniferShare } = land.biome;
    const other = hash2(Math.floor(g.y), Math.floor(g.x)) < coniferShare;
    // The ground between its trees shows through a wood, and none does through a clump.
    c.set(other ? conifer : crowns[Math.floor(pick * crowns.length)]).lerp(floor, 0.4);
    canopy.setColorAt(i, c);
  }
  group.add(ground, canopy);
  return group;
}
