// Tree placement and instanced drawing. Wild trees come from the land; street trees line
// roads in residential and commercial zones. All of it is decoration (issue #27).
import * as THREE from 'three';
import { drawFirst, ensureInstances } from '../instances.ts';
import { TREES } from '../palette.ts';
import { roadHalfWidth } from '../road-widths.ts';
import type { Clearance } from './clearance.ts';
import type { Land } from './land.ts';
import { hash2, rng } from './noise.ts';

export type Kind = 'round' | 'conifer' | 'street';

export interface Tree {
  x: number;
  y: number;
  kind: Kind;
  scale: number;
}

/** Woods, meadow scatter and hedgerows, before anything clears them. */
export function wildTrees(land: Land): Tree[] {
  const [x0, y0, x1, y1] = land.extent;
  const r = rng(4242);
  const out: Tree[] = [];
  for (let y = y0; y < y1; y += 16)
    for (let x = x0; x < x1; x += 16) {
      const [px, py] = [x + (r() - 0.5) * 13, y + (r() - 0.5) * 13];
      if (land.woods(px, py)) {
        const kind = r() < 0.3 ? 'conifer' : 'round';
        out.push({ x: px, y: py, kind, scale: 0.8 + r() * 0.5 });
      }
    }
  for (let y = y0; y < y1; y += 45)
    for (let x = x0; x < x1; x += 45) {
      const [px, py] = [x + r() * 40, y + r() * 40];
      if (r() < 0.14 && !land.woods(px, py) && land.waterDistance(px, py) > 8)
        out.push({ x: px, y: py, kind: 'round', scale: 0.7 + r() * 0.5 });
    }
  for (const f of land.fields)
    for (const [x, y] of f.hedge) out.push({ x, y, kind: 'round', scale: 0.6 + r() * 0.35 });
  return out.filter((t) => land.waterDistance(t.x, t.y) > 4);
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

/** One tree every 15 m along streets and main roads that front residential or commercial zones. */
export function streetTrees(segments: Float32Array, clearance: Clearance): Tree[] {
  const out: Tree[] = [];
  for (let i = 0; i < segments.length; i += 5) {
    const [ax, ay, bx, by, cls] = segments.subarray(i, i + 5);
    if (cls === ALLEY || cls === TREE_LINED) continue;
    const l = Math.hypot(bx - ax, by - ay);
    if (l < 8) continue;
    const [ux, uy] = [(bx - ax) / l, (by - ay) / l];
    const half = roadHalfWidth(cls) + TREE_INSET;
    for (let s = 7; s < l - 4; s += 15)
      for (const side of [-1, 1]) {
        const [x, y] = [ax + ux * s - uy * half * side, ay + uy * s + ux * half * side];
        const behind: [number, number] = [x - uy * 8 * side, y + ux * 8 * side];
        if (!clearance.residentialOrCommercial(...behind) || clearance.roadGap(x, y) < 1) continue;
        if (clearance.inLot(x, y) || hash2(Math.round(x), Math.round(y)) < 0.15) continue;
        out.push({ x, y, kind: 'street', scale: 0.85 + hash2(Math.round(y), Math.round(x)) * 0.3 });
      }
  }
  return out;
}

const UP = new THREE.Vector3(0, 1, 0);

const TRUNK = () => new THREE.CylinderGeometry(0.22, 0.22, 1, 5).translate(0, 0.5, 0);
const CANOPY = () => new THREE.IcosahedronGeometry(1, 0);
const CONE = () => new THREE.ConeGeometry(1, 1, 6).translate(0, 0.5, 0);

/** Three instanced meshes (trunks, round canopies, conifers) rebuilt as one batch, growing
 * with the number of trees. */
export class TreeLayer {
  readonly group = new THREE.Group();
  private readonly material = new THREE.MeshLambertMaterial({ flatShading: true });
  private trunks?: THREE.InstancedMesh;
  private canopies?: THREE.InstancedMesh;
  private cones?: THREE.InstancedMesh;

  /** `mesh` with room for `count` instances. */
  private room(
    mesh: THREE.InstancedMesh | undefined,
    count: number,
    shape: () => THREE.BufferGeometry,
  ) {
    const roomy = ensureInstances(this.group, mesh, count, shape, this.material);
    roomy.castShadow = true;
    roomy.receiveShadow = true;
    return roomy;
  }

  set(trees: Tree[]) {
    const conifers = trees.filter((t) => t.kind === 'conifer').length;
    this.trunks = this.room(this.trunks, trees.length, TRUNK);
    this.canopies = this.room(this.canopies, trees.length - conifers, CANOPY);
    this.cones = this.room(this.cones, conifers * 2, CONE);
    const { trunks, canopies, cones } = this;
    const [m, q, p, s, c] = [
      new THREE.Matrix4(),
      new THREE.Quaternion(),
      new THREE.Vector3(),
      new THREE.Vector3(),
      new THREE.Color(),
    ];
    const n = { trunks: 0, canopies: 0, cones: 0 };
    const add = (mesh: THREE.InstancedMesh, key: keyof typeof n, color: number) => {
      m.compose(p, q, s);
      mesh.setMatrixAt(n[key], m);
      mesh.setColorAt(n[key], c.set(color));
      n[key]++;
    };
    for (const t of trees) {
      const r = hash2(Math.floor(t.x * 13.1), Math.floor(t.y * 7.7));
      if (t.kind === 'conifer') {
        const [h, rad] = [9 * t.scale, 2.4 * t.scale];
        q.identity();
        [p.set(t.x, 0, t.y), s.set(1, 1.6 * t.scale, 1)];
        add(trunks, 'trunks', TREES.trunk);
        q.setFromAxisAngle(UP, r * 3);
        [p.set(t.x, 1.2 * t.scale, t.y), s.set(rad, h * 0.62, rad)];
        add(cones, 'cones', TREES.conifer);
        [p.set(t.x, 1.2 * t.scale + h * 0.38, t.y), s.set(rad * 0.72, h * 0.55, rad * 0.72)];
        add(cones, 'cones', TREES.conifer);
        continue;
      }
      const street = t.kind === 'street';
      const trunkH = (street ? 2.4 : 2) * t.scale;
      const rad = (street ? 2 : 2.7) * t.scale * (0.85 + r * 0.3);
      q.identity();
      [p.set(t.x, 0, t.y), s.set(1, trunkH + rad * 0.5, 1)];
      add(trunks, 'trunks', TREES.trunk);
      q.setFromEuler(new THREE.Euler(r * 2, r * 5, r * 3));
      [p.set(t.x, trunkH + rad * 0.85, t.y), s.set(rad, rad * (0.85 + r * 0.15), rad)];
      add(canopies, 'canopies', street ? TREES.street : TREES.canopy[Math.floor(r * 3)]);
    }
    for (const [mesh, key] of [
      [trunks, 'trunks'],
      [canopies, 'canopies'],
      [cones, 'cones'],
    ] as const)
      drawFirst(mesh, n[key]);
  }
}
