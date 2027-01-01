// Public spaces (ADR 0082). One instanced mesh per kind, local +z facing the road.
import * as THREE from 'three';
import { MeshBuilder } from './building-kit/mesh.ts';
import { drawFirst, ensureInstances } from './instances.ts';
import { TREES } from './palette.ts';
import { ParkPeople } from './park-people.ts';
import { SHADES, type Site } from './park-spots.ts';
import { ParkKind } from './protocol.ts';
import { liftAt } from './relief.ts';

const modelHalf = [7, 22, 14, 9, 16];
const color = (c: number) => new THREE.Color(c);
const bark = color(0x926343),
  iron = color(0x354e51),
  wood = color(0xc9804f),
  path = color(0xe2d3b5),
  grass = color(0x84b860),
  stone = color(0xaaa398);
const canopy = TREES.park.map(color);
const gold = color(0xffb632),
  red = color(0xd45643),
  blue = color(0x469eb9);
/** A beach, the sea behind it: loungers and parasols in uneven rows, and a lifeguard's chair. */
function beach() {
  const m = new MeshBuilder();
  const box = (x: number, z: number, y: number, [w, h, l]: number[], c: THREE.Color) =>
    m.box([x, z], y, w, h, l, 0, c);
  const h = modelHalf[ParkKind.Beach];
  // Boards from the road down to the sand.
  for (let z = 2; z < h; z += 1.1) box(0, z, 0.12, [2.4, 0.08, 0.9], wood);
  const shades = [red, gold, blue, path];
  for (const { x, z, n } of SHADES) {
    m.cylinder([x, z], 0.12, 0.07, 2.3, 6, path);
    m.cylinder([x, z], 2.1, 1.7, 0.75, 8, shades[n % 4], 0.12);
    box(x + 1.2, z - 0.6, 0.12, [0.8, 0.28, 2], path);
    box(x - 1.1, z + 0.3, 0.12, [0.9, 0.05, 1.9], shades[(n + 2) % 4]);
  }
  // The lifeguard looks out from between the rows.
  for (const x of [-0.7, 0.7])
    for (const z of [-12.7, -11.3]) box(x, z, 0.1, [0.16, 2.2, 0.16], path);
  box(0, -12, 2.2, [1.8, 0.16, 1.8], path);
  box(0, -11.3, 2.3, [1.5, 1.2, 0.14], red);
  box(0, -12, 4, [2.1, 0.14, 2.1], red);
  for (const x of [-0.9, 0.9]) box(x, -11.2, 2.2, [0.1, 1.9, 0.1], path);
  return m.geometry();
}
/** A beach's bare sand is the shore's own, so this is what a click on it finds. */
const SAND = new THREE.BoxGeometry(32, 0.05, 32);

function geometry(k: ParkKind) {
  if (k === ParkKind.Beach) return beach();
  const m = new MeshBuilder();
  const h = modelHalf[k];
  const paved = k === ParkKind.Plaza;
  const box = (
    x: number,
    z: number,
    width: number,
    length: number,
    y: number,
    height: number,
    c: THREE.Color,
  ) => m.box([x, z], y, width, height, length, 0, c);
  box(0, 0, 2 * h, 2 * h, 0, 0.16, stone);
  box(0, 0, 2 * h - 0.5, 2 * h - 0.5, 0.15, 0.08, paved ? color(0xd9b49a) : grass);
  const tree = (x: number, z: number, r: number, n: number) => {
    if (paved) box(x, z, 3, 3, 0.22, 0.4, grass);
    m.cylinder([x, z], 0.2, 0.25, 3, 6, bark);
    m.cylinder([x, z], 2, r * 0.55, r * 0.7, 8, canopy[n], r);
    m.cylinder([x, z], 2 + r * 0.7, r, r, 8, canopy[n], r * 0.55);
  };
  const bench = (x: number, z: number) => {
    for (const dx of [-0.84, 0.84]) box(x + dx, z, 0.18, 0.58, 0.22, 0.48, iron);
    box(x, z, 2.3, 0.72, 0.68, 0.13, wood);
    box(x, z - 0.33, 2.3, 0.13, 0.84, 0.75, wood);
  };
  const lamp = (x: number, z: number) => {
    m.cylinder([x, z], 0.2, 0.11, 3.2, 6, iron);
    m.glow.setHex(0xffda83);
    m.cylinder([x, z], 3.4, 0.24, 0.54, 6, path, 0.36);
    m.glow.setHex(0);
    m.cylinder([x, z], 3.94, 0.45, 0.25, 6, iron, 0.05);
  };
  if (k === ParkKind.Park) {
    box(0, 0, 3, 44, 0.23, 0.04, path);
    box(0, 0, 44, 3, 0.23, 0.05, path);
    for (const d of [-15, 15]) {
      box(d, 0, 2, 32, 0.23, 0.04, path);
      box(0, d, 28, 2, 0.23, 0.04, path);
    }
    m.cylinder([0, 0], 0.28, 6, 0.04, 16, path);
    m.cylinder([0, 0], 0.32, 3.6, 0.4, 16, grass);
    tree(0, 0, 3.6, 2);
    for (const d of [-1, 1]) {
      for (const z of [-18.5, -8, 8, 18.5]) tree(d * 18.5, z, 2.7, z > 0 ? 1 : 3);
      for (const z of [-10, 9]) {
        tree(d * 8, z, 3.4, d > 0 ? 0 : 2);
        tree(d * 11, z - 3, 2.1, 1);
      }
      for (const z of [-12, 13]) {
        bench(d * 4, z);
        lamp(d * 2, z);
      }
      for (const z of [-3, 3]) box(d * 9, z, 6, 1, 0.22, 0.5, canopy[0]);
    }
  } else if (paved) {
    for (const d of [-12, -6, 0, 6, 12]) {
      box(d, 0, 0.48, 27.5, 0.23, 0.02, path);
      box(0, d, 27.5, 0.48, 0.23, 0.03, path);
    }
    for (const x of [-9, 9]) {
      for (const z of [-9, 9]) tree(x, z, 2.5, x * z > 0 ? 2 : 3);
      for (const z of [-4, 3]) bench(x, z);
      lamp(x, 0);
    }
    // A little stepped fountain with a blue basin.
    m.cylinder([0, 0], 0.26, 4, 0.35, 12, stone);
    m.cylinder([0, 0], 0.61, 3.45, 0.08, 12, blue);
    m.cylinder([0, 0], 0.68, 0.52, 1.4, 8, path);
    m.cylinder([0, 0], 2, 1, 0.65, 12, path, 1.9);
    m.cylinder([0, 0], 2.65, 1.65, 0.05, 12, blue);
  } else if (k === ParkKind.Pocket) {
    box(0, 2, 2.2, 10, 0.23, 0.03, path);
    m.cylinder([0, -2], 0.26, 3.3, 0.04, 12, path);
    tree(-4, -4, 2.4, 2);
    tree(4, 2, 2.2, 1);
    bench(0, -4);
    bench(-3, 1);
    lamp(-1.5, 4);
    for (const d of [-6, 6]) box(d, 0, 1, 12, 0.22, 0.85, canopy[0]);
  } else {
    box(0, 0, 14, 13, 0.23, 0.06, path);
    box(0, 7.5, 2.4, 3, 0.23, 0.06, path);
    tree(-6, -6, 2.4, 3);
    tree(6, 6, 2, 1);
    bench(-4, 5);
    lamp(-6, 6);
    // Slide tower, sun roof and a pair of swings.
    for (const x of [-3.9, -2.1]) for (const z of [-2.9, -1.1]) box(x, z, 0.2, 0.2, 0.28, 4, red);
    box(-3, -2, 2.2, 2.2, 2, 0.2, blue);
    m.cylinder([-3, -2], 4.25, 2, 1.5, 4, gold, 0.08);
    for (let i = 0; i < 14; i++) box(-3, -1 + i * 0.27, 1.1, 0.36, 2 - i * 0.13, 0.18, gold);
    for (const x of [1, 5]) box(x, -1, 0.22, 0.24, 0.29, 3, blue);
    box(3, -1, 4.5, 0.24, 3.29, 0.24, red);
    for (const x of [2, 4]) {
      for (const d of [-0.4, 0.4]) box(x + d, -1, 0.07, 0.07, 0.85, 2.45, iron);
      box(x, -1, 0.94, 0.56, 0.85, 0.15, red);
    }
  }
  return m.geometry();
}

export function createPark(k: ParkKind) {
  return new THREE.Mesh(geometry(k), new THREE.MeshLambertMaterial({ vertexColors: true }));
}
export class ParkLayer {
  readonly group = new THREE.Group();
  private batches = new Map<ParkKind, THREE.InstancedMesh>();
  private ids = new Map<THREE.Object3D, number[]>();
  private material: THREE.Material;
  readonly people = new ParkPeople();
  constructor(material: THREE.Material) {
    this.material = material;
    this.group.userData.season = 'garden';
    this.people.group.userData.season = 'bare';
  }
  set(data: Float32Array, building: Uint32Array) {
    const sites = new Map<number, Site>();
    building.forEach((id, i) => {
      const [kind, x, y, half, fx, fy] = data.subarray(i * 6, i * 6 + 6);
      const scale = half / modelHalf[kind];
      sites.set(id, { kind: kind as ParkKind, x, y, scale, turn: Math.atan2(fx, fy) });
    });
    this.people.setSites(sites);
    for (const kind of Object.values(ParkKind)) {
      const indices: number[] = [];
      for (let i = 0; i < building.length; i++) if (data[6 * i] === kind) indices.push(i);
      const old = this.batches.get(kind);
      if (!old && !indices.length) continue;
      const mesh = ensureInstances(
        this.group,
        old,
        indices.length,
        () => geometry(kind),
        this.material,
      );
      if (old) this.ids.delete(old);
      this.batches.set(kind, mesh);
      this.ids.set(
        mesh,
        indices.map((i) => building[i]),
      );
      mesh.castShadow = mesh.receiveShadow = true;
      const m = new THREE.Matrix4();
      indices.forEach((i, j) => {
        const [x, y, h, fx, fy] = data.subarray(i * 6 + 1, i * 6 + 6);
        const s = h / modelHalf[kind];
        m.makeRotationY(Math.atan2(fx, fy))
          .scale(new THREE.Vector3(s, 1, s))
          .setPosition(x, 0, y);
        mesh.setMatrixAt(j, m);
      });
      drawFirst(mesh, indices.length);
      mesh.boundingSphere = null;
    }
  }
  hit(ray: THREE.Raycaster): { distance: number; id: number } | null {
    this.group.updateWorldMatrix(true, true);
    let best: { distance: number; id: number } | null = null;
    const [at, probe] = [new THREE.Matrix4(), new THREE.Mesh(undefined, this.material)];
    for (const [kind, mesh] of this.batches) {
      this.ids.get(mesh)?.forEach((id, j) => {
        mesh.getMatrixAt(j, at);
        // The shader lifts them onto the hills; the matrices are of the flat city.
        at.elements[13] += liftAt(at.elements[12], at.elements[14]);
        probe.matrixWorld.multiplyMatrices(mesh.matrixWorld, at);
        for (const shape of kind === ParkKind.Beach ? [mesh.geometry, SAND] : [mesh.geometry]) {
          probe.geometry = shape;
          const hit = ray.intersectObject(probe, false)[0];
          if (hit && (!best || hit.distance < best.distance)) best = { distance: hit.distance, id };
        }
      });
    }
    return best;
  }
}
