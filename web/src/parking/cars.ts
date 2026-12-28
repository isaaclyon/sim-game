// Reuse parked-car instances and materials across parking snapshots.
import * as THREE from 'three';
import { drawFirst, ensureInstances } from '../instances.ts';
import {
  GARAGE_STRIDE,
  GarageKind,
  PARKED_STRIDE,
  type ParkingSnapshot,
} from '../protocol-parking.ts';
import { VEHICLES, vehicleModel, vehiclePaint } from '../vehicle-models.ts';
import type { Driveway } from './fixtures.ts';

type Visit = (seed: number, x: number, height: number, z: number, yaw: number) => void;

function cars(
  { parked, garageUse, lotUse }: ParkingSnapshot,
  garages: Float32Array,
  driveways: Driveway[],
  visit: Visit,
) {
  for (let i = 0; i < parked.length; i += PARKED_STRIDE) {
    visit(parked[i + 3], parked[i], 0.04, parked[i + 1], -parked[i + 2]);
  }
  for (let i = 0; i < garages.length; i += GARAGE_STRIDE) {
    if (garages[i] !== GarageKind.SurfaceLot) continue;
    const [cx, cz, half, fx, fy, stalls, id] = garages.subarray(i + 1, i + GARAGE_STRIDE);
    const yaw = -Math.atan2(fy, fx);
    const count = Math.min(garageUse[id], stalls);
    for (let k = 0; k < count; k++) {
      const across = -half + 2.5 + (k % 9) * ((half * 2 - 5) / 8);
      const out = -half + 3.5 + Math.floor(k / 9) * ((half * 2 - 7) / 3);
      visit(id * 19 + k * 7, cx - fy * across + fx * out, 0.14, cz + fx * across + fy * out, yaw);
    }
  }
  for (const { building, slot, x, z, yaw } of driveways) {
    if (slot < lotUse[building]) visit(building * 29 + slot * 11 + 5, x, 0.06, z, yaw);
  }
}

export class ParkedCars {
  readonly group = new THREE.Group();
  private readonly body = new THREE.MeshLambertMaterial();
  private readonly trim = new THREE.MeshLambertMaterial({ vertexColors: true });
  private readonly bodies: THREE.InstancedMesh[] = [];
  private readonly trims: THREE.InstancedMesh[] = [];
  private readonly count = new Uint32Array(VEHICLES.length);
  private readonly pose = new THREE.Object3D();

  update(frame: ParkingSnapshot, garages: Float32Array, driveways: Driveway[]) {
    // Count first, then write directly into the batches. No object or colour per car.
    const { count, bodies, trims, group, pose } = this;
    count.fill(0);
    cars(frame, garages, driveways, (seed) => {
      count[vehicleModel(seed)]++;
    });
    for (const [m, model] of VEHICLES.entries()) {
      if (!count[m] && !bodies[m]) continue;
      bodies[m] = ensureInstances(group, bodies[m], count[m], model.body, this.body);
      trims[m] = ensureInstances(group, trims[m], count[m], model.trim, this.trim);
    }
    count.fill(0);
    cars(frame, garages, driveways, (seed, x, y, z, yaw) => {
      const m = vehicleModel(seed);
      const i = count[m]++;
      pose.position.set(x, y, z);
      pose.rotation.y = yaw;
      pose.updateMatrix();
      bodies[m].setMatrixAt(i, pose.matrix);
      bodies[m].setColorAt(i, vehiclePaint(seed));
      trims[m].setMatrixAt(i, pose.matrix);
    });
    for (let m = 0; m < count.length; m++) {
      if (!bodies[m]) continue;
      drawFirst(bodies[m], count[m]);
      drawFirst(trims[m], count[m]);
    }
  }
}
