// Small plans of the quarters for the build menu (ADR 0108): streets between ground in zone colours.
// Display only, in the coordinates of `picture-models.ts`.
import * as THREE from 'three';
import { mesh, Triangles } from '../overlay-mesh.ts';
import { ZONE_OVERLAY } from '../palette.ts';
import type { QuarterKind } from '../protocol-quarter.ts';
import { type Line, PLANS } from './quarter-plans.ts';

const [W, D] = [22, 15];
const EDGE: Line = [
  [-W, -D],
  [W, -D],
  [W, D],
  [-W, D],
  [-W, -D],
];
const [OPEN, STREET, WALK, WATER] = [0xcdd9b4, 0x4a4e55, 0xe6d3b1, 0x5fa9d6];

export function quarterModel(kind: QuarterKind): THREE.Object3D {
  const { ground, patches, streets, half, main, water } = PLANS[kind];
  const model = new THREE.Group();
  let y = 0;
  /** Each layer lies just over the one before. */
  const layer = (fill: (out: Triangles) => void) => {
    const out = new Triangles();
    fill(out);
    const material = new THREE.MeshBasicMaterial({ vertexColors: true, side: THREE.DoubleSide });
    const m = mesh(material, 0, y);
    out.upload(m);
    m.visible = true;
    model.add(m);
    y += 0.08;
  };
  const area = (ring: Line, color: number) =>
    layer((out) => out.ring(ring.flat(), 0, ring.length, new THREE.Color(color)));
  const lines = (all: Line[], wide: number, color: number) =>
    layer((out) => {
      for (const line of all)
        line.slice(1).forEach(([x, z], i) => {
          out.segment(line[i][0], line[i][1], x, z, wide, new THREE.Color(color));
        });
    });
  area(EDGE.slice(0, 4), ZONE_OVERLAY[ground] ?? OPEN);
  for (const [zone, ring] of patches) area(ring, ZONE_OVERLAY[zone] ?? OPEN);
  lines([EDGE, ...streets], half, STREET);
  if (main) lines([main.line], main.half, main.walk ? WALK : STREET);
  if (water) {
    area(water, WATER);
    lines([water.slice(2)], half, STREET);
  }
  return model;
}
