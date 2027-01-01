// What stands and runs on the railway (ADR 0118): the country station, the carriages of its trains
// and the barriers of its level crossings. Display only: the sim owns where each is.
import * as THREE from 'three';
import { MeshBuilder } from './building-kit/mesh.ts';
import { PRESENT_DAY } from './building-kit/style.ts';

const color = (c: number) => new THREE.Color(c);
const brick = color(0xb5694c);
const stone = color(0xd9cfba);
const slate = color(0x59504f);
const green = color(0x3f6b57);
/** The town's own trains. */
const maroon = color(0xa8483c);
const cream = color(0xf1e8d2);
const glass = color(PRESENT_DAY.glass);
const paving = color(0xcfc8b8);
const dark = color(0x2f3438);
const lit = color(0xffd89a);
const unlit = color(0x000000);

/** A gabled roof along x: eaves at `y`, `w` long and `d` deep, `rise` high, centred on `(x, z)`. */
function gable(
  mb: MeshBuilder,
  [x, z]: [number, number],
  y: number,
  [w, d, rise]: [number, number, number],
  wall: THREE.Color,
) {
  const [a, b, eave] = [x - w / 2, x + w / 2, 0.5];
  for (const s of [-1, 1])
    mb.quad(
      [a - eave, y - 0.15, z + s * (d / 2 + eave)],
      [b + eave, y - 0.15, z + s * (d / 2 + eave)],
      [b + eave, y + rise, z],
      [a - eave, y + rise, z],
      slate,
      [0, d / 2, s * rise],
    );
  for (const [end, out] of [
    [a, -1],
    [b, 1],
  ])
    mb.tri([end, y, z - d / 2], [end, y, z + d / 2], [end, y + rise - 0.1, z], wall, [out, 0, 0]);
}

/** The station on its ground of 16 by 16 metres. Local +z faces the town, -z the platform, whose top is
 * `floor` above the ground. */
export function stationGeometry(floor: number): THREE.BufferGeometry {
  const mb = new MeshBuilder();
  mb.box([0, 4.5], 0, 16, 0.12, 7, 0, paving);
  // The platform reaches the back wall.
  mb.box([0, -5.5], 0, 16, floor, 5, 0, paving);
  const [w, d, h] = [13, 6.5, 4.4];
  const z = -0.5;
  mb.box([0, z], 0, w + 0.3, 0.6, d + 0.3, 0, stone);
  mb.box([0, z], 0.6, w, h, d, 0, brick);
  gable(mb, [0, z], 0.6 + h, [w, d, 2.4], brick);
  // A taller middle with its own gable over the door.
  mb.box([0, z + 0.5], 0.6, 4.6, h + 0.5, d, 0, brick);
  const y = 1.1 + h;
  for (const s of [-1, 1])
    mb.quad(
      [s * 2.7, y - 0.15, z + 0.5 + d / 2 + 0.4],
      [s * 2.7, y - 0.15, z],
      [0, y + 2.2, z],
      [0, y + 2.2, z + 0.5 + d / 2 + 0.4],
      slate,
      [s, 1, 0],
    );
  const front = z + 0.5 + d / 2;
  mb.tri([-2.3, y, front], [2.3, y, front], [0, y + 1.9, front], brick, [0, 0, 1]);
  // The clock.
  mb.box([0, front + 0.05], y - 0.1, 1.1, 1.1, 0.08, 0, cream);
  mb.box([0, front + 0.1], y + 0.43, 0.08, 0.45, 0.04, 0, dark);
  mb.box([0.15, front + 0.1], y + 0.43, 0.34, 0.08, 0.04, 0, dark);
  mb.box([0, front + 0.04], 0.6, 1.9, 2.5, 0.08, 0, green);
  mb.glow.copy(lit);
  for (const side of [-1, 1]) {
    for (const x of [3.3, 5.3]) {
      mb.box([side * x, z + d / 2 + 0.03], 1.7, 1, 1.9, 0.06, 0, glass);
      mb.box([side * x, z - d / 2 - 0.03], 1.9, 1, 1.7, 0.06, 0, glass);
    }
    mb.box([side * (w / 2 + 0.03), z], 1.7, 0.06, 1.9, 1.2, 0, glass);
  }
  mb.glow.copy(unlit);
  for (const side of [-1, 1]) {
    for (const x of [3.3, 5.3])
      mb.box([side * x, z + d / 2 + 0.06], 1.5, 1.3, 0.16, 0.16, 0, stone);
    mb.box([side * 5, z], 5.5, 0.9, 2.6, 0.9, 0, brick);
  }
  // A canopy over the platform side.
  mb.box([0, -5.6], floor + 2.7, 12, 0.16, 4, 0, green);
  for (const x of [-5.5, 0, 5.5]) mb.box([x, -7.3], floor, 0.16, 2.7, 0.16, 0, cream);
  return mb.geometry();
}

/** A carriage 19.2 metres long that runs towards +x; `cab` slopes its front and gives it lights. */
export function carriageGeometry(cab: boolean, town = false): THREE.BufferGeometry {
  const mb = new MeshBuilder();
  const livery = town ? maroon : green;
  const [half, w] = [9.6, 1.45];
  const nose = cab ? 1.5 : 0;
  const side = (y0: number, y1: number, c: THREE.Color, slope = true): void => {
    // The nose leans back from the floor to the roof.
    const lean = (y: number) => (slope ? half - nose * Math.max(0, (y - 1.9) / 1.9) : half);
    mb.extrude(
      [
        [-half, y0],
        [lean(y0), y0],
        [lean(y1), y1],
        [-half, y1],
      ],
      w,
      0,
      c,
    );
  };
  side(0.95, 1.95, cream);
  side(1.95, 2.95, cream);
  side(2.95, 3.55, livery);
  mb.box([-nose / 2, 0], 3.55, 2 * half - nose - 0.8, 0.18, 2.2, 0, slate);
  mb.box([0, 0], 0.95, 2 * half - 0.4, 0.32, 2 * w + 0.04, 0, livery);
  for (const x of [-6.6, 6.6]) {
    mb.box([x, 0], 0.45, 3.4, 0.5, 2, 0, dark);
    for (const a of [-1.1, 1.1])
      for (const s of [-1, 1]) mb.box([x + a, s * 0.75], 0, 0.84, 0.84, 0.12, 0, dark);
  }
  mb.glow.copy(lit);
  for (const s of [-1, 1])
    for (const x of [-7.4, -4.9, -1.3, 1.3, 4.9, ...(cab ? [] : [7.4])])
      mb.box([x, s * (w + 0.02)], 2, 1.7, 0.85, 0.05, 0, glass);
  mb.glow.copy(unlit);
  for (const s of [-1, 1])
    for (const x of [-3.1, 3.1]) mb.box([x, s * (w + 0.02)], 1.1, 1.3, 1.95, 0.05, 0, slate);
  if (cab) {
    const at = (y: number) => half - nose * Math.max(0, (y - 1.9) / 1.9) + 0.03;
    const shape = [at(2.05), at(2.95)];
    mb.quad(
      [shape[0], 2.05, -1.2],
      [shape[0], 2.05, 1.2],
      [shape[1], 2.95, 1.2],
      [shape[1], 2.95, -1.2],
      glass,
      [1, 0.5, 0],
    );
    mb.glow.copy(cream);
    for (const s of [-1, 1]) mb.box([half + 0.02, s], 1.4, 0.08, 0.26, 0.4, 0, cream);
    mb.glow.copy(unlit);
  }
  return mb.geometry();
}

const steel = color(0x8d9196);
const white = color(0xf4f1ea);
const red = color(0xc8372d);

/** Where a barrier's arm turns, metres up and towards the road from its post. */
export const HINGE = { y: 1.15, z: -0.35 };
export const LAMP = { y: 2.55, z: 0.36 };

/** The post of a barrier beside the road, which cars come to from -x; the road is on its -z side. */
export function barrierPost(): THREE.BufferGeometry {
  const mb = new MeshBuilder();
  mb.box([0, 0], 0, 0.5, 1.3, 0.5, 0, steel);
  mb.box([0, 0], 0, 0.14, 3.9, 0.14, 0, steel);
  mb.box([-0.08, 0], 2.32, 0.1, 0.5, 1.2, 0, dark);
  // The crossed boards above.
  for (const s of [-1, 1]) {
    const [dy, dz] = [0.42, 0.7];
    const n = [0.11, 0.066];
    mb.quad(
      [-0.14, 3.4 - dy - n[0], s * (-dz + n[1])],
      [-0.14, 3.4 + dy - n[0], s * (dz + n[1])],
      [-0.14, 3.4 + dy + n[0], s * (dz - n[1])],
      [-0.14, 3.4 - dy + n[0], s * (-dz - n[1])],
      s > 0 ? white : red,
      [-1, 0, 0],
    );
  }
  return mb.geometry();
}

/** The arm, lying along -z from its hinge, one metre long: the layer stretches it. */
export function barrierArm(): THREE.BufferGeometry {
  const mb = new MeshBuilder();
  const stripes = 8;
  for (let i = 0; i < stripes; i++)
    mb.box([0, -(i + 0.5) / stripes], -0.08, 0.07, 0.17, 1 / stripes, 0, i % 2 ? white : red);
  return mb.geometry();
}

export function barrierLamp(): THREE.BufferGeometry {
  const mb = new MeshBuilder();
  mb.box([-0.16, 0], -0.16, 0.06, 0.32, 0.32, 0, color(0xffffff));
  return mb.geometry();
}
