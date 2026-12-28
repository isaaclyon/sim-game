// Geometry that stays put when a car arrives or leaves (ADR 0097).
import * as THREE from 'three';
import type { Edge, Pt } from '../building-kit/polygon.ts';
import { drawFirst, ensureInstances } from '../instances.ts';
import { driveway, reach } from '../lot-scenery/placement.ts';
import { GARAGE_STRIDE, GarageKind, LOT_HEADER, Zone } from '../protocol.ts';

type Box = [
  x: number,
  y: number,
  z: number,
  yaw: number,
  w: number,
  h: number,
  d: number,
  color: number,
];

const cube = () => new THREE.BoxGeometry();
const pose = new THREE.Object3D();
const paint = new THREE.Color();

/** One box mesh per material, not one object or draw call per parking deck floor. */
class Boxes {
  private batch?: THREE.InstancedMesh;
  private readonly material: THREE.Material;
  private readonly shadow: boolean;

  constructor(lit: boolean, shadow = false) {
    this.material = lit ? new THREE.MeshLambertMaterial() : new THREE.MeshBasicMaterial();
    this.shadow = shadow;
  }

  draw(group: THREE.Group, boxes: Box[]) {
    if (!this.batch && !boxes.length) return;
    const batch = ensureInstances(group, this.batch, boxes.length, cube, this.material);
    this.batch = batch;
    batch.castShadow = batch.receiveShadow = this.shadow;
    for (const [i, [x, y, z, yaw, w, h, d, color]] of boxes.entries()) {
      pose.position.set(x, y, z);
      pose.rotation.y = yaw;
      pose.scale.set(w, h, d);
      pose.updateMatrix();
      batch.setMatrixAt(i, pose.matrix);
      batch.setColorAt(i, paint.setHex(color));
    }
    drawFirst(batch, boxes.length);
  }
}

/** Each entry is a car that can fit on a driveway, not a prediction of whether it's used. */
export interface Driveway {
  building: number;
  slot: number;
  x: number;
  z: number;
  yaw: number;
}

export class Fixtures {
  readonly group = new THREE.Group();
  readonly driveways: Driveway[] = [];
  private readonly sites = new Boxes(true, true);
  private readonly paint = new Boxes(false);
  private readonly homes = new Boxes(true);

  setGarages(data: Float32Array) {
    const solids: Box[] = [];
    const marks: Box[] = [];
    for (let i = 0; i < data.length; i += GARAGE_STRIDE) {
      const [x, z, half, fx, fy] = data.subarray(i + 1, i + 6);
      const yaw = Math.atan2(fx, fy);
      const size = half * 2;
      if (data[i] === GarageKind.SurfaceLot) {
        solids.push([x, 0.07, z, yaw, size, 0.14, size, 0x3b3f45]);
        for (const d of [-half * 0.55, 0, half * 0.55]) {
          marks.push([x + fx * d, 0.15, z + fy * d, yaw, size - 3, 0.02, 0.18, 0xd8dce0]);
        }
      } else {
        solids.push([x, 5.25, z, yaw, size - 1.2, 10.5, size - 1.2, 0x2f343a]);
        for (const y of [0.3, 3.6, 6.9, 10.2]) {
          solids.push([x, y, z, yaw, size, 0.85, size, 0xbec4ca]);
        }
        marks.push([x, 10.72, z, yaw, 5.5, 0.12, 5.5, 0x1c65b8]);
      }
    }
    this.sites.draw(this.group, solids);
    this.paint.draw(this.group, marks);
  }

  setLots(data: Float32Array) {
    const boxes: Box[] = [];
    this.driveways.length = 0;
    for (let i = 0; i < data.length; ) {
      const [stalls, building, zone, x, z, fx, fy, width, n] = data.subarray(i, i + LOT_HEADER);
      const ring = i + LOT_HEADER;
      i = ring + 2 * n;
      const house = zone === Zone.ResidentialLow;
      if (!house && zone !== Zone.ResidentialHigh && zone !== Zone.Mixed && zone !== Zone.Townhouse)
        continue;

      const yaw = -Math.atan2(fy, fx);
      const opening = Math.min(Math.max(width * 0.48, 3.2), 5.6);
      const {
        double,
        wide,
        side,
        depth: maxDepth,
      } = house
        ? driveway(width, stalls)
        : { double: false, wide: opening + 0.8, side: 0, depth: 3.6 };
      const cx = x + fy * side;
      const cz = z - fx * side;
      // Front yards can be shorter than a car. Stop at the lot boundary, not in traffic.
      const edge: Edge = { a: [cx, cz], L: width, u: [-fy, fx], n: [fx, fy] };
      const lot: Pt[] = [];
      for (let j = ring; j < i; j += 2) lot.push([data[j], data[j + 1]]);
      const depth = Math.min(
        maxDepth,
        reach(lot, edge, -wide / 2, 0),
        reach(lot, edge, 0, 0),
        reach(lot, edge, wide / 2, 0),
      );
      if (depth > 0.2) {
        boxes.push([
          cx + (fx * depth) / 2,
          0.03,
          cz + (fy * depth) / 2,
          yaw,
          depth,
          0.06,
          wide,
          0x8e9296,
        ]);
      }
      if (house) {
        boxes.push([
          cx + fx * 0.08,
          1.15,
          cz + fy * 0.08,
          yaw,
          0.18,
          2.1,
          Math.min(wide - 0.3, width * 0.45),
          0x2a2f36,
        ]);
        if (depth < 5.6) continue;
        for (let slot = 0; slot < (double ? 2 : 1); slot++) {
          const across = double ? (0.5 - slot) * 2.3 : 0;
          this.driveways.push({
            building,
            slot,
            x: cx + fx * 2.8 + fy * across,
            z: cz + fy * 2.8 - fx * across,
            yaw,
          });
        }
      } else {
        boxes.push([x + fx * 0.16, 1.6, z + fy * 0.16, yaw, 0.36, 3.2, opening + 1, 0xbec4ca]);
        boxes.push([x + fx * 0.26, 1.3, z + fy * 0.26, yaw, 0.22, 2.5, opening, 0x2a2f36]);
      }
    }
    this.homes.draw(this.group, boxes);
  }
}
