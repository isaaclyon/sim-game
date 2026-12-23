// Gas, geothermal and nuclear plants and the battery (ADR 0073), flat-shaded like the coal
// plant. Local +z is the front. Visual detail only: the sim owns footprints, output and charge.
import * as THREE from 'three';
import { MeshBuilder } from './building-kit/mesh.ts';
import { lamp, lit, plantMaterial } from './plant-lights.ts';
import { PlantKind } from './protocol.ts';

const concrete = new THREE.Color(0xc3baa7);
const pale = new THREE.Color(0xd9d5c9);
const asphalt = new THREE.Color(0x777973);
const roof = new THREE.Color(0x52616a);
const steel = new THREE.Color(0x8a989b);
const dark = new THREE.Color(0x354046);
const cream = new THREE.Color(0xe6ddc8);
const white = new THREE.Color(0xeeece5);
const blue = new THREE.Color(0x4d7f9e);
const red = new THREE.Color(0xa84e3d);
const yellow = new THREE.Color(0xd3a04b);
const pipe = new THREE.Color(0xb9c2c2);
const glass = new THREE.Color(0x8fb4c4);
const green = new THREE.Color(0x3fae5a);
/** A battery's strip at night. */
const STRIP = new THREE.Color(0.12, 0.75, 0.3);

export type ThermalKind = Exclude<PlantKind, 0 | 1 | 2>;
/** The half size each model is drawn at; the sim's footprint scales it. */
export const THERMAL_HALF: Record<ThermalKind, number> = {
  [PlantKind.Gas]: 14,
  [PlantKind.Geothermal]: 12,
  [PlantKind.Nuclear]: 40,
  [PlantKind.Battery]: 6,
};
/** Where smoke or steam leaves each model, in its local frame at `THERMAL_HALF`. */
export const VENTS: Partial<Record<PlantKind, { x: number; z: number; top: number }[]>> = {
  [PlantKind.Gas]: [
    { x: -5.5, z: -6, top: 20 },
    { x: 1.5, z: -6, top: 20 },
  ],
  [PlantKind.Nuclear]: [
    { x: -19, z: -17, top: 46 },
    { x: 19, z: -17, top: 46 },
  ],
};
const builders: Record<ThermalKind, (mb: MeshBuilder) => void> = {
  [PlantKind.Gas]: gas,
  [PlantKind.Geothermal]: geothermal,
  [PlantKind.Nuclear]: nuclear,
  [PlantKind.Battery]: battery,
};
const geometries = new Map<ThermalKind, THREE.BufferGeometry>();
let gauge: THREE.BufferGeometry | undefined;

/** One shared mesh per kind, scaled to the footprint's half size. */
export function createThermalPlant(kind: ThermalKind, half: number): THREE.Mesh {
  let geometry = geometries.get(kind);
  if (!geometry) {
    const mb = new MeshBuilder();
    const side = 2 * THERMAL_HALF[kind];
    mb.box([0, 0], 0, side, 0.18, side, 0, concrete);
    builders[kind](mb);
    geometry = mb.geometry();
    geometries.set(kind, geometry);
  }
  const mesh = new THREE.Mesh(geometry, plantMaterial);
  const s = half / THERMAL_HALF[kind];
  mesh.scale.set(s, 1, s);
  mesh.castShadow = mesh.receiveShadow = true;
  return mesh;
}

/** The green strip along a battery's roof, as long as the battery is full (0 to 1). */
export function createCharge(charge: number): THREE.Mesh {
  if (!gauge) {
    const mb = new MeshBuilder();
    // Its left end is the origin, so scaling x fills it from there.
    lit(mb, () => mb.box([0.5, 0], 0, 1, 0.12, 1.5, 0, green), STRIP);
    gauge = mb.geometry();
  }
  const mesh = new THREE.Mesh(gauge, plantMaterial);
  mesh.position.set(-4.4, 3.72, 0);
  mesh.scale.x = Math.max(8.8 * charge, 0.001);
  mesh.visible = charge > 0;
  return mesh;
}

/** Two turbines with short stacks behind a long hall, and a round tank beside them. */
function gas(mb: MeshBuilder) {
  mb.box([0, 0], 0.18, 26.6, 0.04, 26.6, 0, asphalt);
  mb.box([-2, 4], 0.22, 19, 7.5, 10, 0, cream);
  mb.box([-2, 4], 7.72, 19.6, 0.4, 10.6, 0, roof);
  lit(mb, () => mb.box([-2, 9.03], 5, 17, 1.4, 0.06, 0, glass));
  mb.box([-2, 9.04], 2.6, 19, 0.7, 0.05, 0, blue);
  for (const x of [-8, 3]) mb.box([x, 9.06], 0.22, 3.2, 4, 0.08, 0, dark);
  for (const x of [-7, -2, 3]) mb.box([x, 4], 8.12, 2.2, 1, 3.4, 0, steel);
  for (const { x, z, top } of VENTS[PlantKind.Gas] ?? []) {
    mb.box([x, -3.2], 0.22, 4, 5.4, 4.4, 0, steel);
    mb.cylinder([x, z], 0.22, 1.7, top - 3.2, 14, pale, 1.3);
    mb.cylinder([x, z], top - 3, 1.36, 2, 14, red, 1.3);
    mb.cylinder([x, z], top - 1, 1.4, 1, 14, dark);
    lamp(mb, [x, z + 1.5], top - 0.8);
  }
  mb.cylinder([9.2, -5.5], 0.22, 3.6, 6, 18, white);
  mb.cylinder([9.2, -5.5], 6.22, 3.6, 1, 18, white, 1);
  mb.cylinder([9.2, -5.5], 3, 3.66, 0.5, 18, blue);
  mb.box([9.2, 0.2], 1.4, 0.5, 0.5, 5, 0, yellow);
  mb.box([8.2, 2.6], 1.4, 2.4, 0.5, 0.5, 0, yellow);
  yard(mb, -9.8, -10.4);
}

/** A low hall, a row of cooling fans and three wellheads joined by bright pipes. */
function geothermal(mb: MeshBuilder) {
  mb.box([-3.5, 5.5], 0.18, 14, 4.6, 8, 0, cream);
  mb.extrude(
    [
      [-11, 4.78],
      [4, 4.78],
      [4, 5.3],
      [-11, 6.8],
    ],
    4.3,
    5.5,
    blue,
  );
  lit(mb, () => mb.box([-3.5, 9.53], 2.4, 9, 1.2, 0.06, 0, glass));
  mb.box([2, 9.54], 0.18, 1.8, 2.8, 0.06, 0, dark);
  // Air coolers: fans in a raised deck.
  mb.box([-3.5, -5], 3.2, 14, 1, 6.4, 0, steel);
  for (const x of [-10, -3.5, 3])
    for (const z of [-7.8, -2.2]) mb.box([x, z], 0.18, 0.35, 3, 0.35, 0, dark);
  for (const x of [-8, -3.5, 1]) {
    mb.cylinder([x, -5], 4.2, 1.9, 0.7, 16, pale);
    mb.cylinder([x, -5], 4.91, 1.6, 0.02, 16, dark);
  }
  for (const z of [-6, 0, 6]) {
    mb.cylinder([8.4, z], 0.18, 1, 0.5, 10, pale);
    mb.cylinder([8.4, z], 0.68, 0.4, 1.8, 10, red);
    mb.box([8.4, z], 2.2, 1.3, 0.25, 0.25, 0, dark);
    mb.box([7.2, z], 1.1, 2.4, 0.5, 0.5, 0, pipe);
  }
  mb.box([5.9, 0], 1.1, 0.6, 0.5, 13, 0, pipe);
  mb.box([4.6, 3], 1.1, 2.4, 0.5, 0.5, 0, pipe);
}

/** Two cooling towers behind a domed reactor and a long turbine hall. */
function nuclear(mb: MeshBuilder) {
  mb.box([0, 2], 0.18, 76, 0.04, 72, 0, asphalt);
  // Waisted towers, a ring at a time.
  const profile = [
    [2.2, 14.5],
    [10, 12.4],
    [18, 10.8],
    [26, 9.8],
    [34, 9.4],
    [40, 9.6],
    [46, 10.2],
  ];
  for (const { x, z } of VENTS[PlantKind.Nuclear] ?? []) {
    for (let a = 0; a < 16; a++) {
      const at = (a * Math.PI) / 8;
      mb.box([x + Math.cos(at) * 14, z + Math.sin(at) * 14], 0.22, 0.6, 2.1, 0.6, at, steel);
    }
    for (let i = 1; i < profile.length; i++) {
      const [[lo, r], [hi, top]] = [profile[i - 1], profile[i]];
      mb.cylinder([x, z], lo, r, hi - lo, 28, white, top);
    }
    mb.cylinder([x, z], 46.01, 9.3, 0.02, 28, dark);
    for (const side of [-10.2, 10.2]) lamp(mb, [x, z + side], 45, 0.9);
  }
  mb.cylinder([-18, 14], 0.22, 9.5, 15, 24, pale);
  // The dome, in shrinking rings.
  for (let i = 0; i < 5; i++) {
    const [a, b] = [(i * Math.PI) / 10, ((i + 1) * Math.PI) / 10];
    const [lo, hi] = [15.22 + 9 * Math.sin(a), 15.22 + 9 * Math.sin(b)];
    mb.cylinder(
      [-18, 14],
      lo,
      9.5 * Math.cos(a),
      hi - lo,
      24,
      pale,
      i === 4 ? 0.1 : 9.5 * Math.cos(b),
    );
  }
  mb.cylinder([-18, 14], 13, 9.6, 0.7, 24, red);
  mb.box([12, 16], 0.22, 38, 11, 17, 0, cream);
  mb.box([12, 16], 11.22, 39, 0.6, 18, 0, roof);
  lit(mb, () => mb.box([12, 24.53], 7, 35, 2, 0.06, 0, glass));
  mb.box([12, 24.54], 3.8, 38, 0.8, 0.05, 0, blue);
  for (const x of [0, 8, 16, 24]) mb.box([x, 16], 11.82, 3, 1.5, 6, 0, steel);
  mb.box([-5.5, 14], 0.22, 5, 8, 8, 0, steel);
  mb.box([26, 33], 0.22, 12, 4.4, 6, 0, cream);
  mb.box([26, 33], 4.62, 12.6, 0.3, 6.6, 0, roof);
  yard(mb, 0, -34);
  for (const x of [-39, 39]) mb.box([x, 0], 0.18, 0.3, 1.8, 78, 0, steel);
  mb.box([0, -39], 0.18, 78, 1.8, 0.3, 0, steel);
  for (const [x, width] of [
    [-22, 34],
    [24, 30],
  ])
    mb.box([x, 39], 0.18, width, 1.8, 0.3, 0, steel);
}

/** Rows of white cabinets; the charge strip lies on the middle one. */
function battery(mb: MeshBuilder) {
  for (const z of [-3.7, 0, 3.7]) {
    mb.box([0, z], 0.18, 10, 3.2, 2.5, 0, white);
    mb.box([0, z], 3.38, 10.2, 0.2, 2.7, 0, z ? steel : dark);
    for (const x of [-3.6, -1.2, 1.2, 3.6]) mb.box([x, z + 1.27], 0.6, 1.8, 2.3, 0.05, 0, steel);
    mb.box([0, z + 1.29], 3, 10, 0.25, 0.04, 0, green);
  }
}

/** Two transformers. */
function yard(mb: MeshBuilder, x: number, z: number) {
  for (const dx of [-2, 2]) {
    mb.box([x + dx, z], 0.22, 2.6, 2.4, 2, 0, steel);
    for (const d of [-0.7, 0.7]) mb.cylinder([x + dx + d, z], 2.62, 0.16, 1.2, 6, dark);
  }
}
