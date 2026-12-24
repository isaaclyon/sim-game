// A full-width zebra, two button boxes and signal heads facing approaching traffic.

import * as THREE from 'three';
import { MeshBuilder } from './building-kit/mesh.ts';
import { approach, STRIPES } from './crosswalk-space.ts';
import { MARKINGS } from './palette.ts';

const steel = new THREE.Color(0x8d9196),
  black = new THREE.Color(0x2b2e33),
  white = new THREE.Color(MARKINGS.edge),
  yellow = new THREE.Color(0xffb020);
const body = new THREE.MeshLambertMaterial({ vertexColors: true });
const reflective = new THREE.MeshLambertMaterial({ vertexColors: true, emissive: 0x4a4a46 });
const lamp = new THREE.MeshBasicMaterial({ vertexColors: true });

export function createCrosswalk(half: number, green: boolean, walk: boolean, way = 0) {
  const mb = new MeshBuilder(),
    paint = new MeshBuilder(),
    light = new MeshBuilder();
  const bars = Math.max(2, Math.round(2 * half));
  const pitch = (2 * half) / bars;
  for (let i = 0; i < bars; i++)
    paint.box([0, -half + (i + 0.5) * pitch], 0.1, STRIPES, 0.02, pitch * 0.6, 0, white);
  for (const sign of [-1, 1]) {
    const x = -sign * 2.35,
      z = -sign * (half + 0.55);
    const cars = !way || way === sign;
    if (cars)
      paint.box(
        [-3.4 * sign, way ? 0 : (-half * sign) / 2],
        0.1,
        0.35,
        0.02,
        way ? 2 * half : half,
        0,
        white,
      );
    mb.box([x, z], 0, 0.22, cars ? 4.4 : 2.5, 0.22, 0, steel);
    mb.box([x, z], 1, 0.4, 0.65, 0.42, 0, yellow);
    mb.box([x + sign * 0.21, z], 1.16, 0.05, 0.24, 0.24, 0, black);
    if (cars) mb.box([x, z], 2.8, 0.55, 1.7, 0.75, 0, black);
    mb.box([x, z], 1.95, 0.52, 0.64, 0.52, 0, black);
    if (cars)
      for (const [height, color] of [
        [3.9, green ? 0x3f1a19 : 0xff3b30],
        [3.1, green ? 0x35e07a : 0x173826],
      ]) {
        light.box([x - sign * 0.35, z], height, 0.19, 0.42, 0.45, 0, new THREE.Color(color));
      }
    light.box(
      [x, z + sign * 0.28],
      2.05,
      0.35,
      0.42,
      0.06,
      0,
      new THREE.Color(walk ? 0x35e07a : 0xff3b30),
    );
  }
  return new THREE.Group().add(
    new THREE.Mesh(paint.geometry(), reflective),
    new THREE.Mesh(mb.geometry(), body),
    new THREE.Mesh(light.geometry(), lamp),
  );
}
export class CrosswalkLayer {
  private directions: number[] = [];
  private models: THREE.Group[] = [];
  private last: Float32Array = new Float32Array();
  private scene: THREE.Object3D;
  constructor(scene: THREE.Object3D) {
    this.scene = scene;
  }
  private segments: Float32Array = new Float32Array();
  setRoads(segments: Float32Array) {
    this.segments = segments;
    // Turning a one-way road around need not move the crossing.
    this.last = new Float32Array();
  }
  draw(data: Float32Array) {
    for (let i = 0; i < Math.max(this.models.length * 6, data.length); i += 6) {
      const sameSite =
        i < data.length &&
        data[i] === this.last[i] &&
        data[i + 1] === this.last[i + 1] &&
        data[i + 2] === this.last[i + 2] &&
        data[i + 3] === this.last[i + 3];
      if (sameSite && data[i + 4] === this.last[i + 4] && data[i + 5] === this.last[i + 5])
        continue;
      const old = this.models[i / 6];
      if (old) {
        this.scene.remove(old);
        for (const part of old.children) (part as THREE.Mesh).geometry.dispose();
      }
      if (i >= data.length) continue;
      if (!sameSite)
        this.directions[i / 6] = approach(
          this.segments,
          data[i],
          data[i + 1],
          data[i + 2],
          data[i + 3],
        );
      const model = createCrosswalk(
        data[i + 3],
        !!data[i + 4],
        !!data[i + 5],
        this.directions[i / 6],
      );
      model.position.set(data[i], 0, data[i + 1]);
      model.rotation.y = -data[i + 2];
      this.scene.add(model);
      this.models[i / 6] = model;
    }
    this.models.length = this.directions.length = data.length / 6;
    this.last = data;
  }
}
