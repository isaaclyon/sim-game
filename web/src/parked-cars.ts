// Parked cars, on kerbs, public lots and driveways (ADR 0097). Display only.
import * as THREE from 'three';
import { VEHICLES, type VehicleModel, vehicleModel, vehiclePaint } from './vehicle-models.ts';

/** Kerb stalls are 6 m; longer vehicles would touch their neighbours. */
const LONGEST = 5.5;

/** The vehicle parked for `seed`: a private car, never a lorry. */
export function parkedModel(seed: number): number {
  const m = vehicleModel(seed);
  return VEHICLES[m].length > LONGEST ? 0 : m;
}

class Fleet {
  readonly group = new THREE.Group();
  private readonly model: VehicleModel;
  private meshes: THREE.InstancedMesh[] = [];
  private room = 0;
  private count = 0;

  constructor(model: VehicleModel) {
    this.model = model;
  }

  start() {
    this.count = 0;
  }

  add(matrix: THREE.Matrix4, paint: THREE.Color) {
    if (this.count === this.room) this.grow();
    for (const mesh of this.meshes) mesh.setMatrixAt(this.count, matrix);
    this.meshes[0].setColorAt(this.count, paint);
    this.count++;
  }

  finish() {
    for (const mesh of this.meshes) {
      mesh.count = this.count;
      mesh.visible = this.count > 0;
      mesh.instanceMatrix.needsUpdate = true;
      if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
    }
  }

  /** Doubles the room, keeping the cars added so far, and the models and materials. */
  private grow() {
    const old = this.meshes;
    this.room = Math.max(64, this.room * 2);
    const parts = old.length
      ? old.map((m) => [m.geometry, m.material] as const)
      : ([
          [this.model.body(), new THREE.MeshLambertMaterial({ color: 0xffffff })],
          [this.model.trim(), new THREE.MeshLambertMaterial({ vertexColors: true })],
        ] as const);
    this.meshes = parts.map(([geometry, material], i) => {
      const mesh = new THREE.InstancedMesh(geometry, material, this.room);
      mesh.frustumCulled = false;
      if (i === 0) mesh.setColorAt(0, new THREE.Color());
      const from = old[i];
      if (from) {
        mesh.instanceMatrix.array.set(from.instanceMatrix.array);
        if (from.instanceColor) mesh.instanceColor?.array.set(from.instanceColor.array);
        from.dispose();
      }
      return mesh;
    });
    this.group.clear();
    this.group.add(...this.meshes);
  }
}

export class ParkedCars {
  readonly group = new THREE.Group();
  private readonly fleets = VEHICLES.map((v) => new Fleet(v));
  private readonly at = new THREE.Object3D();

  constructor() {
    this.group.add(...this.fleets.map((f) => f.group));
  }

  start() {
    for (const f of this.fleets) f.start();
  }

  /** A car at the sim's `(x, y)`, facing `heading`, `up` metres above the ground. */
  add(seed: number, x: number, y: number, heading: number, up: number) {
    this.at.position.set(x, up, y);
    this.at.rotation.set(0, -heading, 0);
    this.at.updateMatrix();
    this.fleets[parkedModel(seed)].add(this.at.matrix, vehiclePaint(seed));
  }

  finish() {
    for (const f of this.fleets) f.finish();
  }
}
