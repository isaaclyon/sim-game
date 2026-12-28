// Public parking, driveways, parked cars and the Parking data view (ADR 0097).
import * as THREE from 'three';
import { clearMesh, flat, mesh, Triangles } from './overlay-mesh.ts';
import { ParkedCars } from './parking/cars.ts';
import { Fixtures } from './parking/fixtures.ts';
import { CURB_STRIDE, LOT_HEADER, type ParkingSnapshot } from './protocol-parking.ts';

const full = new THREE.Color(0xd93829);
const busy = new THREE.Color(0xe59a1f);
const free = new THREE.Color(0x2e9e5b);

function occupancy(used: number, stalls: number, pressure = 0): THREE.Color {
  if (pressure > 0.25 || (stalls > 0 && used / stalls >= 0.9)) return full;
  if (stalls > 0 && used / stalls >= 0.6) return busy;
  return free;
}

export class ParkingLayer {
  readonly group = new THREE.Group();
  private readonly fixtures = new Fixtures();
  private readonly cars = new ParkedCars();
  private readonly strips = mesh(flat(0.72), 6, 0.32);
  private readonly plots = mesh(flat(0.42), 1.2, 0.22);
  private garages: Float32Array = new Float32Array();
  private curbs: Float32Array = new Float32Array();
  private lots: Float32Array = new Float32Array();
  private curbUse: Uint16Array = new Uint16Array();
  private pressure: Float32Array = new Float32Array();
  private lotUse: Uint16Array = new Uint16Array();

  constructor() {
    this.group.add(this.fixtures.group, this.cars.group, this.strips, this.plots);
  }

  setParkingView(on: boolean) {
    if (this.strips.visible === on) return;
    this.strips.visible = this.plots.visible = on;
    if (on) this.drawOverlay();
    else {
      clearMesh(this.strips);
      clearMesh(this.plots);
    }
  }

  update(frame: ParkingSnapshot) {
    if (frame.garages) {
      this.garages = frame.garages;
      this.fixtures.setGarages(this.garages);
    }
    if (frame.curbs) this.curbs = frame.curbs;
    if (frame.lots) {
      this.lots = frame.lots;
      this.fixtures.setLots(this.lots);
    }
    this.curbUse = frame.curbUse;
    this.lotUse = frame.lotUse;
    this.pressure = frame.pressure;
    this.cars.update(frame, this.garages, this.fixtures.driveways);
    if (this.strips.visible) this.drawOverlay();
  }

  /** Two shared meshes for the entire town; the snapshot suffices to reopen the view. */
  private drawOverlay() {
    const { curbs, lots, curbUse, lotUse, pressure } = this;
    const strips = new Triangles();
    for (let i = 0; i < curbs.length; i += CURB_STRIDE) {
      const ax = curbs[i];
      const az = curbs[i + 1];
      const bx = curbs[i + 2];
      const bz = curbs[i + 3];
      const road = curbs[i + 4];
      const len = Math.hypot(bx - ax, bz - az);
      if (!len) continue;
      for (let side = 0; side < 2; side++) {
        const stalls = curbs[i + 7 + side];
        if (!stalls && pressure[road] < 0.05) continue;
        const scale = (curbs[i + 5 + side] * (side === 0 ? 1 : -1)) / len;
        const x = (bz - az) * scale;
        const z = (ax - bx) * scale;
        const color = occupancy(curbUse[2 * road + side], stalls, pressure[road]);
        strips.segment(ax + x, az + z, bx + x, bz + z, 1.1, color);
      }
    }
    strips.upload(this.strips);
    const plots = new Triangles();
    for (let i = 0; i < lots.length; ) {
      const color = occupancy(lotUse[lots[i + 1]], lots[i]);
      const n = lots[i + 8];
      i += LOT_HEADER;
      plots.ring(lots, i, n, color);
      i += 2 * n;
    }
    plots.upload(this.plots);
  }
}
