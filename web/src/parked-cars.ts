// One pair of instanced meshes per car model, shared by kerbs, public lots and driveways.
import * as THREE from 'three';
import { drawFirst, ensureInstances } from './instances.ts';
import { CURB_CAR_STRIDE, type ParkingSnapshot } from './protocol-parking.ts';
import { VEHICLES, vehicleModel, vehiclePaint } from './vehicle-models.ts';

/** Kerb stalls are 6 m; longer vehicles would touch their neighbours. */
const LONGEST = 5.5;

/** The vehicle parked for `seed`: a private car, never a lorry. */
export function parkedModel(seed: number): number {
  const m = vehicleModel(seed);
  return VEHICLES[m].length > LONGEST ? 0 : m;
}

type Visit = (seed: number, x: number, up: number, z: number, yaw: number) => void;

/** Static poses in the order spaces fill: [owner ID, slot, seed, x, z, heading]. */
function cars(
  { curbCars, garageUse, lotUse }: ParkingSnapshot,
  publicLots: Float32Array,
  driveways: Float32Array,
  visit: Visit,
) {
  for (let i = 0; i < curbCars.length; i += CURB_CAR_STRIDE) {
    visit(curbCars[i + 3], curbCars[i], 0.04, curbCars[i + 1], -curbCars[i + 2]);
  }
  const occupied = (places: Float32Array, used: Uint16Array, up: number) => {
    for (let i = 0; i < places.length; i += 6) {
      if (places[i + 1] < used[places[i]])
        visit(places[i + 2], places[i + 3], up, places[i + 4], -places[i + 5]);
    }
  };
  occupied(publicLots, garageUse, 0.14);
  occupied(driveways, lotUse, 0.03);
}

export class ParkedCars {
  readonly group = new THREE.Group();
  private readonly body = new THREE.MeshLambertMaterial();
  private readonly trim = new THREE.MeshLambertMaterial({ vertexColors: true });
  private readonly bodies: THREE.InstancedMesh[] = [];
  private readonly trims: THREE.InstancedMesh[] = [];
  private readonly count = new Uint32Array(VEHICLES.length);
  private readonly pose = new THREE.Object3D();

  update(frame: ParkingSnapshot, garages: Float32Array, driveways: Float32Array) {
    // Count first, then write directly into the batches. No object or colour per car.
    const { count, bodies, trims, group, pose } = this;
    count.fill(0);
    cars(frame, garages, driveways, (seed) => {
      count[parkedModel(seed)]++;
    });
    for (const [m, model] of VEHICLES.entries()) {
      if (!count[m] && !bodies[m]) continue;
      bodies[m] = ensureInstances(group, bodies[m], count[m], model.body, this.body);
      trims[m] = ensureInstances(group, trims[m], count[m], model.trim, this.trim);
    }
    count.fill(0);
    cars(frame, garages, driveways, (seed, x, y, z, yaw) => {
      const m = parkedModel(seed);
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
