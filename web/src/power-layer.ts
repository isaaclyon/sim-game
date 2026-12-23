// Plants, transmission lines and power markers (ADR 0041). The sim decides everything; this
// draws its `power` snapshot. The power view tints every lot by its grid, so separate grids
// stand out; unpowered buildings get a badge (`problem-badges.ts`) with or without it.
import * as THREE from 'three';
import { createCoalPlant } from './coal-plant.ts';
import { NetworkTint, type Site } from './network-tint.ts';
import { plantNight } from './plant-lights.ts';
import type { Spot } from './problem-badges.ts';
import { PLANT_STRIDE, PlantKind } from './protocol.ts';
import type { River } from './scenery/river.ts';
import { WATER_Y } from './scenery/river-bed.ts';
import { createSolarPlant } from './solar-plant.ts';
import { createCharge, createThermalPlant, type ThermalKind } from './thermal-plants.ts';
import { onSite } from './thing-pick.ts';
import { createWindPlant } from './wind-plant.ts';

const POLE_SPACING = 40;
const POLE_HEIGHT = 14;
/** Wind rotor turns per second at full output (500), slower when the wind drops. */
const ROTOR_SPEED = 0.4 / 500;

const dark = new THREE.MeshLambertMaterial({ color: 0x3d4048 });
const cylinder = new THREE.CylinderGeometry(1, 1, 1, 10);

function part(
  geometry: THREE.BufferGeometry,
  material: THREE.Material,
  x: number,
  y: number,
  z: number,
  sx: number,
  sy: number,
  sz: number,
) {
  const m = new THREE.Mesh(geometry, material);
  m.position.set(x, y, z);
  m.scale.set(sx, sy, sz);
  m.castShadow = m.receiveShadow = true;
  return m;
}

export class PowerLayer {
  /** The sim's river, or null on a flat map. */
  river: River | null = null;
  readonly group = new THREE.Group();
  /** Poles stand apart from the plants, so a click cannot pick a plant by one. */
  private poles = new THREE.Group();
  readonly plants = new THREE.Group();
  private snapshot: Float32Array = new Float32Array();
  private wires: THREE.LineSegments;
  private readonly tint = new NetworkTint();
  /** Wind rotors with their output, turned in `animate`. */
  private rotors: { rotor: THREE.Object3D; output: number }[] = [];

  constructor() {
    this.wires = new THREE.LineSegments(
      new THREE.BufferGeometry(),
      new THREE.LineBasicMaterial({ color: 0x2b2b2b }),
    );
    this.wires.frustumCulled = false;
    this.group.add(this.plants, this.poles, this.wires, this.tint.mesh);
  }

  /** See `power` in protocol.ts. Returns where badges for unpowered buildings go. */
  set(plants: Float32Array, lines: Float32Array, buildings: Float32Array): Spot[] {
    this.plants.clear();
    this.poles.clear();
    this.snapshot = plants;
    this.rotors = [];
    const sites: Site[] = [];
    for (let i = 0; i < plants.length; i += PLANT_STRIDE) {
      const [kind, x, y, half, fx, fy, tx, ty, output, grid, charge] = plants.subarray(
        i,
        i + PLANT_STRIDE,
      );
      sites.push({ x, y, half, front: [fx, fy], network: grid });
      const plant = this.plant(kind, x, y, half, output);
      if (kind === PlantKind.Battery) plant.add(createCharge(charge));
      // Local +z is the plant's front; turn it to face (fx, fy) on the ground (sim y = world z).
      plant.rotation.y = Math.atan2(fx, fy);
      this.plants.add(plant);
      this.poles.add(part(cylinder, dark, tx, POLE_HEIGHT / 2, ty, 0.35, POLE_HEIGHT, 0.35));
    }
    this.setLines(lines);
    return this.tint.set(buildings, sites);
  }

  /** Whether a plant's footprint holds a ground point. */
  at(x: number, y: number): boolean {
    return onSite(this.snapshot, PLANT_STRIDE, 1, x, y);
  }

  /** The power view tints every lot and plant by grid. */
  setView(on: boolean) {
    this.tint.show(on);
  }

  /** `night` is 0 by day to 1. */
  animate(seconds: number, night = 0) {
    plantNight.value = night;
    for (const { rotor, output } of this.rotors)
      rotor.rotation.z = seconds * output * ROTOR_SPEED * Math.PI * 2;
  }

  private plant(kind: number, x: number, y: number, half: number, output: number) {
    const g = new THREE.Group();
    g.position.set(x, 0, y);
    if (kind === PlantKind.Coal) {
      g.add(createCoalPlant(half));
    } else if (kind === PlantKind.Solar) {
      g.add(createSolarPlant(half));
    } else if (kind !== PlantKind.Wind) {
      g.add(createThermalPlant(kind as ThermalKind, half));
    } else {
      const { group, rotor } = createWindPlant(half);
      g.add(group);
      this.rotors.push({ rotor, output });
    }
    return g;
  }

  /** Poles at least every `POLE_SPACING` metres along each line, wires between their tops. */
  private setLines(lines: Float32Array) {
    const wire: number[] = [];
    for (let i = 0; i < lines.length; i += 4) {
      const [ax, ay, bx, by] = lines.subarray(i, i + 4);
      const spans = Math.max(1, Math.ceil(Math.hypot(bx - ax, by - ay) / POLE_SPACING));
      const at = (s: number) => [ax + ((bx - ax) * s) / spans, ay + ((by - ay) * s) / spans];
      for (let s = 0; s <= spans; s++) {
        const [x, y] = at(s);
        // One in the river stands on its bed, not on the ground there would be.
        const foot = this.river && this.river.distance(x, y) < 0 ? WATER_Y : 0;
        const middle = (POLE_HEIGHT + foot) / 2;
        this.poles.add(part(cylinder, dark, x, middle, y, 0.35, POLE_HEIGHT - foot, 0.35));
        if (s === 0) continue;
        const [px, py] = at(s - 1);
        wire.push(px, POLE_HEIGHT, py, x, POLE_HEIGHT, y);
      }
    }
    this.wires.geometry.dispose();
    this.wires.geometry = new THREE.BufferGeometry().setAttribute(
      'position',
      new THREE.Float32BufferAttribute(wire, 3),
    );
  }
}
