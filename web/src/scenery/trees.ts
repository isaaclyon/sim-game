// Tree placement and instanced drawing. Wild trees come from the land; street trees line
// roads in residential and commercial zones. All of it is decoration (issue #27).
import * as THREE from 'three';
import { dropArrayOnUpload } from '../building-kit/mesh.ts';
import { drawFirst, ensureInstances } from '../instances.ts';
import { TREES } from '../palette.ts';
import { hilly, liftAt } from '../relief.ts';
import { roadEnds } from '../road-bends.ts';
import { bedTrees } from '../road-dividers.ts';
import { roadHalfWidth } from '../road-widths.ts';
import { CELL, PointTiles, type SceneDetail } from '../scene-detail.ts';
import { Uprights, uprightPoses } from '../upright.ts';
import { type Biome, biomeOf } from './biome.ts';
import { CactusLayer } from './cactus.ts';
import type { Clearance } from './clearance.ts';
import { type Land, MINGLE, THICK } from './land.ts';
import { hash2, rng } from './noise.ts';
import { snowAt } from './terrain.ts';

export type Kind = 'round' | 'conifer' | 'street';

export interface Tree {
  x: number;
  y: number;
  kind: Kind;
  scale: number;
}

/** The share of a wood's trees that stand this far in, 1 being where it is thick and -1 the last of them:
 * its edge is open, not a wall. */
const grows = (depth: number) =>
  depth >= 0 ? 0.55 + 0.45 * Math.min(depth, 1) : 0.22 * (1 + depth) ** 2;

/** Whether a clump stands for this tree: more and more do on the way out. */
const thinned = (land: Land, x: number, y: number) =>
  land.clumped(x, y) > hash2(Math.floor(x * 3), Math.floor(y * 3)) * MINGLE;

/** Woods, meadow scatter and hedgerows before clearance. Keep triples instead of
 * 95,000 objects. Negative scale denotes a conifer. Retain double precision because
 * tree colour and rotation depend on a hash of the unrounded coordinates. */
export function wildTrees(land: Land): Float64Array {
  const [x0, y0, x1, y1] = land.extent;
  const r = rng(4242);
  const out: number[] = [];
  const hasHills = hilly();
  const steep = (x: number, y: number) =>
    hasHills &&
    Math.hypot(liftAt(x + 8, y) - liftAt(x - 8, y), liftAt(x, y + 8) - liftAt(x, y - 8)) / 16 >=
      0.32;
  const add = (x: number, y: number, scale: number, hedge = false) => {
    if (land.waterDistance(x, y) <= 4 || land.streams.distance(x, y) < 1.5) return;
    if (steep(x, y) || land.inField(x, y)) return;
    if (!hedge && land.past.trodden(x, y)) return;
    // Nothing grows on the snow.
    if (hasHills && snowAt(land.biome, liftAt(x, y), [x, y]) > 0.6) return;
    out.push(x, y, scale);
  };
  const { coniferShare, scatterChance } = land.biome;
  for (let y = y0; y < y1; y += 16)
    for (let x = x0; x < x1; x += 16) {
      const [px, py] = [x + (r() - 0.5) * 13, y + (r() - 0.5) * 13];
      const depth = land.depth(px, py) / THICK;
      if (depth > -1 && grows(depth) > r() && !thinned(land, px, py)) {
        const sign = r() < coniferShare ? -1 : 1;
        add(px, py, sign * (0.8 + r() * 0.5));
      }
    }
  if (scatterChance > 0) {
    for (let y = y0; y < y1; y += 45)
      for (let x = x0; x < x1; x += 45) {
        const [px, py] = [x + r() * 40, y + r() * 40];
        if (r() < scatterChance && !land.woods(px, py) && land.waterDistance(px, py) > 8) {
          const sign = r() < coniferShare * 0.5 ? -1 : 1;
          add(px, py, sign * (0.7 + r() * 0.5));
        }
      }
  }
  for (const f of land.fields) for (const [x, y] of f.hedge) add(x, y, 0.6 + r() * 0.35, true);
  return new Float64Array(out);
}

/** Street trees stand this far past the asphalt, on the sidewalk. */
const TREE_INSET = 1.2;
/** Those of a tree-lined street stand closer in, between the asphalt and the walls of dense
 * buildings, which start 0.8 m from it (`footprint.rs`). */
const AVENUE_INSET = 0.5;
/** Metres between the trees of a tree-lined street, the first half as far from its start: no
 * tree lands on a streetlight, which stand at multiples of 30 m. */
const AVENUE_STEP = 10;
/** Trees of streets that meet at a corner keep at least this far apart, metres. */
const AVENUE_GAP = 5;
// `RoadClass` values, inlined so this module loads in Node tests without a bundler.
const ALLEY = 2;
const TREE_LINED = 3;
const PEDESTRIAN = 6;
/** Metres between the trees down the middle of a pedestrian street, and clear of its ends. */
const PROMENADE_STEP = 20;
const PROMENADE_CLEAR = 11;

/** A row of trees down the middle of every pedestrian street (ADR 0068). */
export function promenadeTrees(segments: Float32Array): Tree[] {
  const out: Tree[] = [];
  const ends = roadEnds(segments);
  // Where it stops or meets anything but its own next piece.
  const stops: number[][] = [];
  for (const [key, at] of ends)
    if (at.some((e) => e.cls === PEDESTRIAN) && (at.length !== 2 || at[0].cls !== at[1].cls))
      stops.push(key.split(',').map(Number));
  let chain = 0;
  let last: number[] = [];
  for (let i = 0; i < segments.length; i += 5) {
    const [ax, ay, bx, by, cls] = segments.subarray(i, i + 5);
    const l = Math.hypot(bx - ax, by - ay);
    const start = last[0] === ax && last[1] === ay && last[2] === cls ? chain : 0;
    chain = start + l;
    last = [bx, by, cls];
    if (cls !== PEDESTRIAN || l === 0) continue;
    for (let k = Math.ceil(start / PROMENADE_STEP); k * PROMENADE_STEP < chain; k++) {
      const s = (k * PROMENADE_STEP - start) / l;
      const [x, y] = [ax + (bx - ax) * s, ay + (by - ay) * s];
      if (stops.some(([ex, ey]) => Math.hypot(ex - x, ey - y) < PROMENADE_CLEAR)) continue;
      out.push({ x, y, kind: 'street', scale: 0.9 + hash2(Math.round(y), Math.round(x)) * 0.25 });
    }
  }
  return out;
}

/** Both sides of every tree-lined street, whatever it runs through (ADR 0062). */
export function avenueTrees(segments: Float32Array, clearance: Clearance): Tree[] {
  const out: Tree[] = [];
  // Placed trees by square of AVENUE_GAP, so only the squares around a new one are searched.
  const placed = new Map<string, Tree[]>();
  const square = (v: number) => Math.floor(v / AVENUE_GAP);
  const crowded = (x: number, y: number) => {
    for (let i = square(x) - 1; i <= square(x) + 1; i++)
      for (let j = square(y) - 1; j <= square(y) + 1; j++)
        if (placed.get(`${i},${j}`)?.some((t) => Math.hypot(t.x - x, t.y - y) < AVENUE_GAP))
          return true;
    return false;
  };
  let chain = 0;
  let last: number[] = [];
  for (let i = 0; i < segments.length; i += 5) {
    const [ax, ay, bx, by, cls] = segments.subarray(i, i + 5);
    const l = Math.hypot(bx - ax, by - ay);
    // Curves arrive as consecutive samples; keep the spacing across them.
    const start = last[0] === ax && last[1] === ay && last[2] === cls ? chain : 0;
    chain = start + l;
    last = [bx, by, cls];
    if (cls !== TREE_LINED || l === 0) continue;
    const [ux, uy] = [(bx - ax) / l, (by - ay) / l];
    const half = roadHalfWidth(cls) + AVENUE_INSET;
    for (let k = Math.ceil(start / AVENUE_STEP - 0.5); (k + 0.5) * AVENUE_STEP < chain; k++) {
      const s = (k + 0.5) * AVENUE_STEP - start;
      for (const side of [-1, 1]) {
        const [x, y] = [ax + ux * s - uy * half * side, ay + uy * s + ux * half * side];
        // Lots do not matter: they start at the asphalt, so they hold the sidewalk too.
        if (clearance.roadGap(x, y) < AVENUE_INSET - 0.1 || crowded(x, y)) continue;
        const scale = 1 + hash2(Math.round(y), Math.round(x)) * 0.3;
        const tree: Tree = { x, y, kind: 'street', scale };
        out.push(tree);
        const at = `${square(x)},${square(y)}`;
        placed.set(at, [...(placed.get(at) ?? []), tree]);
      }
    }
  }
  return out;
}

/** In the planted beds of the player's road designs (ADR 0084). */
export const plantedTrees = (segments: Float32Array): Tree[] =>
  bedTrees(segments).map(([x, y]) => {
    const scale = 0.75 + hash2(Math.round(y), Math.round(x)) * 0.25;
    return { x, y, kind: 'street', scale };
  });

/** Chance of a street tree at each place there could be one. */
const STRAY = 0.16;

/** A stray tree here and there along roads that front homes and shops. Rows of them mean a
 * tree-lined street or planted beds, which the player chose; gardens have most of the rest. */
export function streetTrees(segments: Float32Array, clearance: Clearance): Tree[] {
  const out: Tree[] = [];
  for (let i = 0; i < segments.length; i += 5) {
    const [ax, ay, bx, by, cls] = segments.subarray(i, i + 5);
    if (cls === ALLEY || cls === TREE_LINED || cls === PEDESTRIAN) continue;
    const l = Math.hypot(bx - ax, by - ay);
    if (l < 8) continue;
    const [ux, uy] = [(bx - ax) / l, (by - ay) / l];
    const half = roadHalfWidth(cls) + TREE_INSET;
    for (let at = 7; at < l - 4; at += 15)
      for (const side of [-1, 1]) {
        const slot = hash2(Math.round(ax + ux * at) + side, Math.round(ay + uy * at));
        if (slot >= STRAY) continue;
        // Up to 3 m either way, so that no two streets have them in step.
        const s = Math.min(at + (slot / STRAY - 0.5) * 6, l - 4);
        const [x, y] = [ax + ux * s - uy * half * side, ay + uy * s + ux * half * side];
        const behind: [number, number] = [x - uy * 8 * side, y + ux * 8 * side];
        if (!clearance.residentialOrCommercial(...behind) || clearance.roadGap(x, y) < 1) continue;
        if (clearance.inLot(x, y)) continue;
        out.push({ x, y, kind: 'street', scale: 0.85 + hash2(Math.round(y), Math.round(x)) * 0.3 });
      }
  }
  return out;
}

const CANOPY = () => new THREE.IcosahedronGeometry(1, 0);
// An octahedron fills less of its bounding sphere than the close-up crown.
const DISTANT = () => new THREE.OctahedronGeometry(1.18, 0);

/** Three instanced meshes: the trunks, round canopies and conifer tiers. Only the
 * round canopies tilt in all directions and vary in colour. */
export class TreeLayer {
  readonly group = new THREE.Group();
  private readonly cones: Uprights;
  private readonly trunks = new Uprights(
    new THREE.CylinderGeometry(0.22, 0.22, 1, 5).translate(0, 0.5, 0),
    new THREE.MeshLambertMaterial({ flatShading: true, color: TREES.trunk }),
  );
  private readonly material = new THREE.MeshLambertMaterial({
    flatShading: true,
    userData: { season: 'canopy' },
  });
  private readonly canopyPalette: [number, number, number];
  private canopies?: THREE.InstancedMesh;

  private readonly far: boolean;
  constructor(far = false, biome: Biome = biomeOf()) {
    this.far = far;
    this.canopyPalette = biome.canopy;
    this.cones = new Uprights(
      new THREE.ConeGeometry(1, 1, 6).translate(0, 0.5, 0),
      new THREE.MeshLambertMaterial({ flatShading: true, color: biome.conifer }),
    );
    for (const { mesh } of [this.trunks, this.cones]) {
      mesh.castShadow = mesh.receiveShadow = true;
      this.group.add(mesh);
    }
  }

  set(
    trees: Tree[],
    wild: Float64Array = new Float64Array(),
    open = (_x: number, _y: number) => true,
  ) {
    let conifers = trees.filter((t) => t.kind === 'conifer').length;
    const kept = new Uint32Array(wild.length / 3);
    let count = 0;
    for (let i = 0; i < wild.length; i += 3) {
      if (!open(wild[i], wild[i + 1])) continue;
      kept[count++] = i;
      if (wild[i + 2] < 0) conifers++;
    }
    const total = count + trees.length;
    const trunks = uprightPoses(this.far ? 0 : total);
    const cones = uprightPoses(conifers * (this.far ? 1 : 2));
    this.canopies = ensureInstances(
      this.group,
      this.canopies,
      total - conifers,
      this.far ? DISTANT : CANOPY,
      this.material,
    );
    const canopies = this.canopies;
    canopies.castShadow = canopies.receiveShadow = true;
    // The previous upload released its staging arrays. Refill the same GPU buffers.
    for (const a of [canopies.instanceMatrix, canopies.instanceColor]) {
      if (a && !a.array) a.array = new Float32Array(a.count * a.itemSize);
    }
    const [m, q, p, s, c] = [
      new THREE.Matrix4(),
      new THREE.Quaternion(),
      new THREE.Vector3(),
      new THREE.Vector3(),
      new THREE.Color(),
    ];
    let crown = 0;
    let cone = 0;
    const t: Tree = { x: 0, y: 0, kind: 'round', scale: 1 };
    const angles = new THREE.Euler();
    for (let i = 0; i < total; i++) {
      if (i < count) {
        const j = kept[i];
        t.x = wild[j];
        t.y = wild[j + 1];
        t.kind = wild[j + 2] < 0 ? 'conifer' : 'round';
        t.scale = Math.abs(wild[j + 2]);
      } else Object.assign(t, trees[i - count]);
      const r = hash2(Math.floor(t.x * 13.1), Math.floor(t.y * 7.7));
      if (t.kind === 'conifer') {
        const [h, rad] = [9 * t.scale, 2.4 * t.scale];
        if (!this.far) trunks.set([t.x, 0, t.y, 1.6 * t.scale, 1, 0], i * 6);
        const x = Math.cos(r * 3) * rad;
        const z = -Math.sin(r * 3) * rad;
        if (this.far) {
          cones.set([t.x, 1.2 * t.scale, t.y, h * 0.93, x, z], cone++ * 6);
          continue;
        }
        cones.set([t.x, 1.2 * t.scale, t.y, h * 0.62, x, z], cone++ * 6);
        cones.set([t.x, 1.2 * t.scale + h * 0.38, t.y, h * 0.55, x * 0.72, z * 0.72], cone++ * 6);
        continue;
      }
      const street = t.kind === 'street';
      const trunkH = (street ? 2.4 : 2) * t.scale;
      const rad = (street ? 2 : 2.7) * t.scale * (0.85 + r * 0.3);
      if (!this.far) trunks.set([t.x, 0, t.y, trunkH + rad * 0.5, 1, 0], i * 6);
      q.setFromEuler(angles.set(r * 2, r * 5, r * 3));
      p.set(t.x, trunkH + rad * 0.85, t.y);
      s.set(rad, rad * (0.85 + r * 0.15), rad);
      canopies.setMatrixAt(crown, m.compose(p, q, s));
      canopies.setColorAt(
        crown++,
        c.set(street ? TREES.street : this.canopyPalette[Math.floor(r * 3)]),
      );
    }
    if (!this.far) this.trunks.set(trunks);
    else this.trunks.mesh.visible = false;
    this.cones.set(cones);
    dropArrayOnUpload(trunks);
    dropArrayOnUpload(cones);
    drawFirst(canopies, crown);
    // Even uncullable meshes need a centre for Three's draw order, after upload.
    if (!canopies.boundingSphere) canopies.computeBoundingSphere();
    dropArrayOnUpload(canopies.instanceMatrix);
    if (canopies.instanceColor) dropArrayOnUpload(canopies.instanceColor);
  }
}

// Repacking all 90k trees when one cell changes can take longer than a frame.
// Share a batch between neighbouring cells to bound that work and draw count.
const REGION = 4 * CELL;
class Grove {
  readonly cells = new PointTiles();
  private near?: TreeLayer | CactusLayer;
  private far?: TreeLayer | CactusLayer;

  update(group: THREE.Group, roads: Tree[], wild: Float64Array, biome: Biome, view?: SceneDetail) {
    this.cells.update(view, (indices, far) => {
      const key = far ? 'far' : 'near';
      let layer = this[key];
      if (!layer) {
        if (!indices.length) return;
        layer = biome.desert ? new CactusLayer(far) : new TreeLayer(far, biome);
        this[key] = layer;
        group.add(layer.group);
      }
      const street: Tree[] = [];
      const selected = new Float64Array(indices.length * 3);
      let n = 0;
      for (const i of indices) {
        if (i < 0) street.push(roads[-1 - i]);
        else {
          selected[n++] = wild[i];
          selected[n++] = wild[i + 1];
          selected[n++] = wild[i + 2];
        }
      }
      layer.set(street, selected.subarray(0, n));
      layer.group.visible = indices.length > 0;
    });
  }
}

export class Forest {
  readonly group = new THREE.Group();
  private readonly groves = new Map<string, Grove>();
  private readonly biome: Biome;
  private street: Tree[] = [];

  constructor(biome: Biome = biomeOf()) {
    this.biome = biome;
  }

  index(street: Tree[], wild: Float64Array, open: (x: number, y: number) => boolean) {
    this.street = street;
    for (const grove of this.groves.values()) grove.cells.clear();
    const add = (i: number, x: number, z: number) => {
      const key = `${Math.floor(x / REGION)},${Math.floor(z / REGION)}`;
      let grove = this.groves.get(key);
      if (!grove) {
        grove = new Grove();
        this.groves.set(key, grove);
      }
      grove.cells.add(i, x, z);
    };
    for (let i = 0; i < wild.length; i += 3)
      if (open(wild[i], wild[i + 1])) add(i, wild[i], wild[i + 1]);
    for (const [i, { x, y }] of street.entries()) add(-1 - i, x, y);
  }

  update(wild: Float64Array, view?: SceneDetail) {
    for (const grove of this.groves.values())
      grove.update(this.group, this.street, wild, this.biome, view);
  }
}
