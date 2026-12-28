// Draws public parking lots and garages, the garage doors of buildings with stalls of their own,
// parked cars, and the Parking data view (ADR 0097). Display only.
import * as THREE from 'three';
import { MeshBuilder } from './building-kit/mesh.ts';
import { turn } from './building-kit/parts.ts';
import { along, type Edge, type Pt } from './building-kit/polygon.ts';
import { ParkedCars, parkedModel } from './parked-cars.ts';
import { apron, carsOn, driveway, frontWall, portal } from './parking-driveways.ts';
import { ParkingOverlay } from './parking-overlay.ts';
import { Zone } from './protocol.ts';
import { GARAGE_STRIDE, GarageKind, LOT_HEADER, type ParkingSnapshot } from './protocol-parking.ts';
import { agentHash, VEHICLES } from './vehicle-models.ts';

const ASPHALT = new THREE.Color(0x3b3f45);
const PAINT = new THREE.Color(0xd8dce0);
const SLAB = new THREE.Color(0xbec4ca);
const CORE = new THREE.Color(0x2f343a);
const SIGN = new THREE.Color(0x1c65b8);
const PAD = new THREE.Color(0x8e9296);
const DOOR = new THREE.Color(0x2a2f36);
const PANEL = new THREE.Color(0xd9d6cc);
const GROOVE = new THREE.Color(0xb5b2a8);

/** Stalls in a row of a public lot, from the road back, and rows across it, with two aisles. */
const DEEP = 9;
const ROWS = 4;
const STALL = 5;

/** Each building with stalls, from the packed `lots`. */
function* eachLot(lots: Float32Array) {
  for (let i = 0; i + LOT_HEADER <= lots.length; ) {
    const [stalls, id, zone, x, y, fx, fy, width, n] = lots.subarray(i, i + LOT_HEADER);
    i += LOT_HEADER;
    if (n < 3 || i + n * 2 > lots.length) return;
    const lot: Pt[] = [];
    for (const end = i + n * 2; i < end; i += 2) lot.push([lots[i], lots[i + 1]]);
    const wall = frontWall(x, y, fx, fy, width);
    // Its place, not its turn in the list, so its cars stay the same when others are built.
    const seed = Math.imul(Math.round(x * 8), 31) ^ Math.round(y * 8);
    yield { seed, stalls, id, zone, wall, lot };
  }
}

/** Each public lot or garage, and the edge of its site that faces the road. */
function* eachGarage(garages: Float32Array) {
  for (let i = 0; i + GARAGE_STRIDE <= garages.length; i += GARAGE_STRIDE) {
    const [kind, x, y, half, fx, fy, stalls, id] = garages.subarray(i, i + GARAGE_STRIDE);
    const front = frontWall(x + fx * half, y + fy * half, fx, fy, half * 2);
    yield { kind, front, stalls, id, seed: Math.round(x * 8 + y * 64) };
  }
}

/** Metres across each of the two aisles, which open onto the road. */
const aisleOf = (size: number) => (size - 0.6 - ROWS * STALL) / 2;

/** The middle of stall `k` of a public lot, `s` along its front and `back` from it. */
export function lotStall(size: number, k: number) {
  const row = Math.floor(k / DEEP);
  const pitch = (size - 1) / DEEP;
  return {
    s: 0.3 + (row + 0.5) * STALL + Math.ceil(row / 2) * aisleOf(size),
    back: 0.5 + ((k % DEEP) + 0.5) * pitch,
    pitch,
  };
}

const NONE = new Float32Array();
const EMPTY: ParkingSnapshot = {
  garages: NONE,
  curbs: NONE,
  lots: NONE,
  curbCars: NONE,
  garageUse: new Uint16Array(),
  lotUse: new Uint16Array(),
  curbUse: new Uint16Array(),
  pressure: NONE,
};

export class ParkingLayer {
  readonly group = new THREE.Group();
  private readonly material = new THREE.MeshLambertMaterial({ vertexColors: true });
  private readonly garages = new THREE.Mesh(new THREE.BufferGeometry(), this.material);
  private readonly doors = new THREE.Mesh(new THREE.BufferGeometry(), this.material);
  private readonly cars = new ParkedCars();
  private readonly overlay = new ParkingOverlay();
  private shown: ParkingSnapshot = EMPTY;
  private sites: Float32Array = NONE;
  private lots: Float32Array = NONE;
  private curbs: Float32Array = NONE;
  private driveways: Float32Array = NONE;
  private publicLots: Float32Array = NONE;

  constructor() {
    this.garages.castShadow = this.garages.receiveShadow = true;
    this.doors.receiveShadow = true;
    this.garages.frustumCulled = this.doors.frustumCulled = false;
    this.overlay.mesh.visible = false;
    this.group.add(this.garages, this.doors, this.cars.group, this.overlay.mesh);
  }

  setParkingView(on: boolean) {
    if (on === this.overlay.mesh.visible) return;
    this.overlay.mesh.visible = on;
    if (on) this.drawOverlay();
    else this.overlay.clear();
  }

  update(next: ParkingSnapshot) {
    this.shown = next;
    if (next.garages) {
      this.sites = next.garages;
      this.drawGarages();
    }
    if (next.lots) {
      this.lots = next.lots;
      this.drawDoors();
    }
    if (next.curbs) this.curbs = next.curbs;
    this.cars.update(next, this.publicLots, this.driveways);
    if (!this.overlay.mesh.visible) return;
    if (next.garages || next.lots || next.curbs) this.drawOverlay();
    else this.overlay.recolor(next);
  }

  clear() {
    this.update(EMPTY);
  }

  private replace(mesh: THREE.Mesh, mb: MeshBuilder) {
    mesh.geometry.dispose();
    mesh.geometry = mb.geometry();
  }

  private drawOverlay() {
    const own = eachLot(this.lots);
    const open = Array.from(eachGarage(this.sites), ({ kind, front, stalls, id }) => ({
      stalls,
      id,
      public: true,
      lot: [
        along(front, 0),
        along(front, front.L),
        along(front, front.L, -front.L),
        along(front, 0, -front.L),
      ],
      up: kind === GarageKind.SurfaceLot ? 0.22 : ROOF + 0.2,
    }));
    this.overlay.update(this.curbs, [...own, ...open]);
    this.overlay.recolor(this.shown);
  }

  private drawGarages() {
    const mb = new MeshBuilder();
    const places: number[] = [];
    for (const { kind, front, id, seed } of eachGarage(this.sites)) {
      if (kind !== GarageKind.SurfaceLot) {
        deck(mb, front);
        continue;
      }
      surfaceLot(mb, front);
      // A half-empty lot is not full at one end. Sort only when the layout changes.
      const order = Array.from({ length: DEEP * ROWS }, (_, k) => k);
      order.sort((a, b) => agentHash(seed + a, 5) - agentHash(seed + b, 5));
      order.forEach((k, slot) => {
        const { s, back } = lotStall(front.L, k);
        const turned = agentHash(seed + k, 6) < 0.3 ? Math.PI : 0;
        const heading = Math.atan2(front.u[1], front.u[0]) + turned;
        places.push(id, slot, seed + k, ...along(front, s, -back), heading);
      });
    }
    this.publicLots = new Float32Array(places);
    this.replace(this.garages, mb);
  }

  /** Garage doors, and the aprons of flats; the gardens draw the driveways of houses. */
  private drawDoors() {
    const mb = new MeshBuilder();
    const places: number[] = [];
    for (const { zone, wall, lot, seed, id, stalls } of eachLot(this.lots)) {
      const rot = turn(wall.u);
      if (zone === Zone.ResidentialLow) {
        const drive = driveway(lot, wall);
        if (!drive) continue;
        const lengths = Array.from(
          { length: Math.min(stalls, 3) },
          (_, k) => VEHICLES[parkedModel(seed + k)].length,
        );
        const heading = Math.atan2(wall.n[1], wall.n[0]);
        carsOn(drive, lengths).forEach((out, k) => {
          places.push(id, k, seed + k, ...along(wall, drive.s, out), heading);
        });
        if (!drive.door) continue;
        const { s, door } = drive;
        mb.box(along(wall, s, 0.08), 0, door + 0.36, 2.42, 0.16, rot, SLAB);
        mb.box(along(wall, s, 0.12), 0, door, 2.2, 0.16, rot, PANEL);
        for (const up of [0.55, 1.1, 1.65])
          mb.box(along(wall, s, 0.13), up, door, 0.05, 0.16, rot, GROOVE);
        continue;
      }
      const door = portal(zone, wall);
      if (!door) continue;
      const paving = apron(lot, wall, door);
      if (paving) {
        const { s, width, depth } = paving;
        mb.box(along(wall, s, depth / 2), 0, width, 0.06, depth, rot, PAD);
      }
      mb.box(along(wall, door.s, 0.16), 0, door.width + 0.8, 3.1, 0.36, rot, SLAB);
      mb.box(along(wall, door.s, 0.24), 0, door.width, 2.6, 0.24, rot, DOOR);
    }
    this.driveways = new Float32Array(places);
    this.replace(this.doors, mb);
  }
}

/** Height of a garage's roof, metres. */
const ROOF = 10.65;
/** Metres from a public site's edge to the sidewalk. */
const SETBACK = 1;

function surfaceLot(mb: MeshBuilder, front: Edge) {
  const [size, rot] = [front.L, turn(front.u)];
  mb.box(along(front, size / 2, -size / 2), 0, size, 0.12, size, rot, ASPHALT);
  for (let row = 0; row < ROWS; row++) {
    const { s, back, pitch } = lotStall(size, row * DEEP);
    for (let i = 0; i <= DEEP; i++) {
      const at = along(front, s, -back - (i - 0.5) * pitch);
      mb.box(at, 0.12, STALL - 0.4, 0.015, 0.12, rot, PAINT);
    }
  }
  const aisle = aisleOf(size);
  for (const s of [0.3 + STALL + aisle / 2, size - 0.3 - STALL - aisle / 2])
    mb.box(along(front, s, SETBACK / 2), 0, aisle, 0.08, SETBACK, rot, ASPHALT);
}

/** A multi-storey deck with a way in from the road. */
function deck(mb: MeshBuilder, front: Edge) {
  const [size, rot] = [front.L, turn(front.u)];
  const middle = along(front, size / 2, -size / 2);
  mb.box(middle, 0, size - 1.2, 10.2, size - 1.2, rot, CORE);
  for (const up of [0, 3.2, 6.5, 9.8]) mb.box(middle, up, size, 0.85, size, rot, SLAB);
  mb.box(middle, ROOF, 5.5, 0.12, 5.5, rot, SIGN);
  mb.box(along(front, size / 2, SETBACK / 2), 0, 6, 0.06, SETBACK, rot, ASPHALT);
  mb.box(along(front, size / 2, 0), 0, 6, 2.9, 0.1, rot, CORE);
}
