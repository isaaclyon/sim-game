// Land beyond the laid-out countryside, out past where the fog is solid, so the world has no
// visible edge. The sim made it with the map (ADR 0103); nothing can be built here.
import * as THREE from 'three';
import type { V3 } from '../building-kit/mesh.ts';
import type { Pt } from '../building-kit/polygon.ts';
import { hilly, liftAt, RELIEF_LIGHT, wildLift } from '../relief.ts';
import type { Biome } from './biome.ts';
import { groundLook } from './ground-look.ts';
import { type Land, MINGLE } from './land.ts';
import { hash2, rng } from './noise.ts';
import { snowAt, soil, weather } from './terrain.ts';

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

interface Corner {
  at: V3;
  soil: THREE.Color;
  /** The land's own slope there, east and north. */
  rise: Pt;
  wet: boolean;
}

/** Slopes are kept as bytes of this many each way. */
const STEEPEST = 2;

const packed = (share: number) => Math.max(-1, Math.min(1, share)) * 32767;

/** Triangles of one colour each, with the slope of the land at their corners and their own. */
class Sheet {
  private readonly positions: Float32Array;
  private readonly colors: Int16Array;
  private readonly slopes: Int16Array;
  private corners = 0;

  /** Room for `most` triangles. */
  constructor(most: number) {
    this.positions = new Float32Array(most * 9);
    this.colors = new Int16Array(most * 9);
    this.slopes = new Int16Array(most * 12);
  }

  tri([a, b, c]: Corner[], [east, north]: Pt, { r, g, b: blue }: THREE.Color) {
    // Seen from above, whichever way round they came.
    const area =
      (b.at[2] - a.at[2]) * (c.at[0] - a.at[0]) - (b.at[0] - a.at[0]) * (c.at[2] - a.at[2]);
    for (const { at, rise } of area > 0 ? [a, b, c] : [a, c, b]) {
      const o = this.corners++;
      for (let k = 0; k < 3; k++) this.positions[o * 3 + k] = at[k];
      this.colors[o * 3] = packed(r);
      this.colors[o * 3 + 1] = packed(g);
      this.colors[o * 3 + 2] = packed(blue);
      this.slopes[o * 4] = packed(rise[0] / STEEPEST);
      this.slopes[o * 4 + 1] = packed(rise[1] / STEEPEST);
      this.slopes[o * 4 + 2] = packed(east / STEEPEST);
      this.slopes[o * 4 + 3] = packed(north / STEEPEST);
    }
  }

  geometry(): THREE.BufferGeometry {
    const g = new THREE.BufferGeometry();
    const n = this.corners;
    g.setAttribute('position', new THREE.BufferAttribute(this.positions.slice(0, n * 3), 3));
    g.setAttribute('color', new THREE.BufferAttribute(this.colors.slice(0, n * 3), 3, true));
    g.setAttribute('slopes', new THREE.BufferAttribute(this.slopes.slice(0, n * 4), 4, true));
    g.computeBoundingSphere();
    return g;
  }
}

/** The look of the countryside's ground, from slopes at the corners: its map of heights ends here. */
function hillsMaterial(biome: Biome): THREE.Material {
  const material = new THREE.MeshLambertMaterial({
    vertexColors: true,
    // Hills hide what is behind them, so unlike the flat layers they write depth. The offset
    // lets those layers, and the river, draw over the parts that lie level with them.
    polygonOffset: true,
    polygonOffsetFactor: 2,
    polygonOffsetUnits: 16,
  });
  material.userData.season = 'ground';
  material.customProgramCacheKey = () => 'hills';
  material.onBeforeCompile = (shader) => {
    const varying = 'varying vec3 vLandPoint;\nvarying vec2 vRise;\nflat varying vec2 vFacet;';
    shader.vertexShader = `attribute vec4 slopes;\n${varying}\n${shader.vertexShader}`.replace(
      '#include <begin_vertex>',
      `#include <begin_vertex>
        vLandPoint = position;
        vRise = slopes.xy * ${STEEPEST.toFixed(1)};
        vFacet = slopes.zw * ${STEEPEST.toFixed(1)};`,
    );
    groundLook(
      shader,
      biome,
      `vec2 landAt = vLandPoint.xz;
      vec2 landRise = vRise;
      vec2 landFacet = vFacet;
      float landHigh = vLandPoint.y;
      float landPixel = length(fwidth(landAt));`,
      `${varying}\n${RELIEF_LIGHT}`,
    );
  };
  return material;
}

/** Square metres of woods for each clump in them, as a multiple of its radius squared. */
const ROOM = 7;
/** Clumps are this wide where the first stand, where trees stop, and this many metres on, where they are
 * as wide as they get. */
const CLUMP = [5, 13, 44];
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
  const size =
    CLUMP[0] +
    (CLUMP[1] - CLUMP[0]) * Math.min(Math.max(past / MINGLE, 0), 1) +
    (CLUMP[2] - CLUMP[1]) * smoothstep(past, 0, CLUMP_REACH);
  for (let k = Math.floor(area / (ROOM * size * size) + random()); k > 0; k--) {
    const [x, y, height] = pick();
    const radius = size * (0.7 + random() * 0.6);
    // Few at first, among the last trees.
    if (land.clumped(x, y) < random() * MINGLE * 0.7 || land.waterDistance(x, y) < radius) continue;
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
  const corner = (at: V3, step: number): Corner => {
    const [x, , y] = at;
    const reach = Math.max(16, step * 0.4);
    const wet = land.waterDistance(x, y) < 0;
    return {
      at,
      // Bare earth reads as a scar on triangles this large.
      soil: soil(land, x, y, false),
      rise: wet
        ? [0, 0]
        : [
            (wildLift(x + reach, y) - wildLift(x - reach, y)) / (2 * reach),
            (wildLift(x, y + reach) - wildLift(x, y - reach)) / (2 * reach),
          ],
      wet,
    };
  };
  const ring = (d: number, step: number, n: number): Corner[] =>
    unit.map(([ux, uy], i) => {
      const out = d + (n > 1 ? (hash2(i, n) - 0.5) * step * 0.5 : 0);
      const slide = n > 1 ? (hash2(n, i) - 0.5) * 0.7 * (2 / SIDE) : 0;
      const [sx, sy] = Math.abs(uy) === 1 && Math.abs(ux) < 1 ? [slide, 0] : [0, slide];
      const turn = Math.abs(ux) === 1 && Math.abs(uy) === 1;
      const x = cx + (ux + (turn ? 0 : sx)) * (hx + out);
      const y = cy + (uy + (turn ? 0 : sy)) * (hy + out);
      if (n) return corner([x, hillHeight(land, x, y, step), y], step);
      // Below the lowest ground its triangles pass over, or they would come up through it.
      let low = hillHeight(land, x, y, step);
      for (const dx of [-TUCK, 0, TUCK])
        for (const dy of [-TUCK, 0, TUCK])
          low = Math.min(low, hillHeight(land, x + dx, y + dy, step));
      return corner([x, low - tuck, y], step);
    });
  const groves: Grove[] = [];
  const random = rng(6161);
  const color = new THREE.Color();
  const [ab, ac, normal] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
  let rings = 0;
  for (let d = 0, step = FIRST_RING; d < reach; d += step, step *= RING_GROWTH) rings++;
  const sheet = new Sheet(rings * around * 2);
  const sea = !!land.river?.seasBeyond().length;
  const tri = (...three: Corner[]) => {
    const [a, b, c] = three.map((p) => p.at);
    const [mx, my] = [(a[0] + b[0] + c[0]) / 3, (a[2] + b[2] + c[2]) / 3];
    ab.set(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    ac.set(c[0] - a[0], c[1] - a[1], c[2] - a[2]);
    normal.crossVectors(ab, ac);
    const area = Math.abs(normal.y) / 2;
    const [east, north] = [-normal.x / normal.y, -normal.z / normal.y];
    const slope = Math.hypot(east, north);
    const far = land.outside(mx, my);
    color.setRGB(0, 0, 0);
    for (const p of three) color.add(p.soil);
    color.multiplyScalar(1 / 3);
    weather(color, land.biome, (a[1] + b[1] + c[1]) / 3, [mx, my], far);
    color.multiplyScalar(1 + (hash2(Math.floor(mx), Math.floor(my)) - 0.5) * 0.05);
    // The bed of the sea lies so deep far off that it is lost in fog, and showed as white specks where
    // the sea's surface has seams. `seaFloor` is under those instead.
    const wet = three.every((p) => p.wet);
    if (wet && sea) return;
    sheet.tri(three, wet ? [0, 0] : [east, north], color);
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
  return { geometry: sheet.geometry(), groves };
}

/** Groves stand this far past the countryside, as a share of its size. */
const WOODED = 0.45;

/** The hills and their groves. Draw before the flat countryside. */
export function hills(land: Land, reach: number, order: number): THREE.Group {
  const group = new THREE.Group();
  const wooded = (land.extent[2] - land.extent[0]) * WOODED;
  const { geometry, groves } = hillsGeometry(land, reach, wooded);
  const ground = new THREE.Mesh(geometry, hillsMaterial(land.biome));
  ground.renderOrder = order;
  ground.frustumCulled = false;
  const evergreen = (g: Grove) => hash2(Math.floor(g.y), Math.floor(g.x)) < land.biome.coniferShare;
  group.add(
    ground,
    // Only leaves turn with the seasons, needles do not.
    clumps(
      land,
      groves.filter((g) => !evergreen(g)),
      false,
    ),
    clumps(land, groves.filter(evergreen), true),
  );
  return group;
}

function clumps(land: Land, groves: Grove[], conifers: boolean): THREE.InstancedMesh {
  const canopy = new THREE.InstancedMesh(
    new THREE.IcosahedronGeometry(1, 0),
    new THREE.MeshLambertMaterial({
      flatShading: true,
      userData: { season: conifers ? 'built' : 'canopy' },
    }),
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
    const { canopy: crowns, conifer } = land.biome;
    // The ground between its trees shows through a wood, and none does through a clump.
    c.set(conifers ? conifer : crowns[Math.floor(pick * crowns.length)]).lerp(floor, 0.4);
    canopy.setColorAt(i, c);
  }
  return canopy;
}
