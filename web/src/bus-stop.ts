// A roadside bus stop (ADR 0069): a flag sign in its line's colour, and a glass shelter with a
// bench. Local +z faces the road and the origin is the kerb. Visual detail only.
import * as THREE from 'three';
import { MeshBuilder } from './building-kit/mesh.ts';

const steel = new THREE.Color(0x5d666d);
const glass = new THREE.Color(0xa9c6cf);
const wood = new THREE.Color(0xa87b4f);
const white = new THREE.Color(0xffffff);
const material = new THREE.MeshLambertMaterial({ vertexColors: true });
let shelter: THREE.BufferGeometry | undefined;
let sign: THREE.BufferGeometry | undefined;

/** The stop's fixed parts, shared by every stop, and its sign and roof in `color`. */
export function createBusStop(color: THREE.Color): THREE.Group {
  shelter ??= shelterGeometry();
  sign ??= signGeometry();
  const painted = new THREE.MeshLambertMaterial({ color, vertexColors: true });
  const group = new THREE.Group();
  for (const [geometry, m] of [
    [shelter, material],
    [sign, painted],
  ] as const) {
    const part = new THREE.Mesh(geometry, m);
    part.castShadow = part.receiveShadow = true;
    group.add(part);
  }
  return group;
}

/** Frees a stop's own paint; its geometry is shared. */
export function disposeBusStop(stop: THREE.Object3D) {
  stop.traverse((o) => {
    if (o instanceof THREE.Mesh && o.material !== material) o.material.dispose();
  });
}

function shelterGeometry() {
  const mb = new MeshBuilder();
  // As deep as the pavement, no more: a shop may stand right behind it.
  for (const x of [-1.9, 1.9]) {
    mb.box([x, -1.8], 0.1, 0.1, 2.4, 0.08, 0, steel);
    mb.box([x, -1.45], 0.5, 0.05, 1.8, 0.7, 0, glass);
  }
  mb.box([0, -1.8], 0.5, 3.8, 1.8, 0.05, 0, glass);
  mb.box([0, -1.6], 0.5, 2.6, 0.08, 0.32, 0, wood);
  for (const x of [-1, 1]) mb.box([x, -1.6], 0.1, 0.08, 0.4, 0.26, 0, steel);
  mb.cylinder([3.4, -0.45], 0.1, 0.06, 2.9, 6, steel);
  return mb.geometry();
}

function signGeometry() {
  const mb = new MeshBuilder();
  mb.box([0, -1.2], 2.5, 4.3, 0.14, 1.3, 0, white);
  mb.box([3.4, -0.45], 2.35, 0.95, 0.75, 0.09, 0, white);
  return mb.geometry();
}
