// Renders public parking lots & garages, SFH driveways, apartment garage podiums, static
// parked cars on curbs/lots/driveways, and the Parking data overlay (ADR 0097). Display only.
import * as THREE from 'three';
import type { Pt } from './building-kit/polygon.ts';
import {
  apron,
  carOn,
  carsAcross,
  driveway,
  type FrontWall,
  WALL_GAP,
} from './parking-driveways.ts';
import { Zone } from './protocol.ts';
import { CURB_STRIDE, GARAGE_STRIDE, GarageKind } from './protocol-parking.ts';
import { VEHICLES, vehicleModel, vehiclePaint } from './vehicle-models.ts';

/** Header floats before the lot ring `[n, x0, y0, ...]` in `lastLots`. */
const LOT_HEADER = 9;

/** Each building with stalls, from the packed `lots`. */
function* eachLot(lots: Float32Array) {
  for (let i = 0, idx = 0; i + LOT_HEADER <= lots.length; idx++) {
    const [stalls, used, zone, x, y, fx, fy, width, n] = lots.subarray(i, i + LOT_HEADER);
    i += LOT_HEADER;
    if (n < 3 || i + n * 2 > lots.length) return;
    const lot: Pt[] = [];
    for (const end = i + n * 2; i < end; i += 2) lot.push([lots[i], lots[i + 1]]);
    const wall: FrontWall = { x, y, fx, fy, width };
    yield { idx, stalls, used: Math.min(used, stalls), zone, wall, lot };
  }
}

function occupancyColor(used: number, stalls: number, pressure: number): number {
  if (pressure > 0.25 || (stalls > 0 && used / stalls >= 0.9)) return 0xd93829;
  if (stalls > 0 && used / stalls >= 0.6) return 0xe59a1f;
  return 0x2e9e5b;
}

export class ParkingLayer {
  readonly group = new THREE.Group();
  private readonly buildings = new THREE.Group();
  private readonly lotFeatures = new THREE.Group();
  private readonly parkedCars = new THREE.Group();
  private readonly overlay = new THREE.Group();
  private overlayOn = false;
  private lastGarages: Float32Array = new Float32Array(0);
  private lastCurbs: Float32Array = new Float32Array(0);
  private lastLots: Float32Array = new Float32Array(0);

  constructor() {
    this.group.add(this.buildings, this.lotFeatures, this.parkedCars, this.overlay);
    this.overlay.visible = false;
  }

  setParkingView(on: boolean) {
    this.overlayOn = on;
    this.overlay.visible = on;
    if (on) this.rebuildOverlay();
  }

  update(garages: Float32Array, curbs: Float32Array, lots: Float32Array) {
    this.lastGarages = garages;
    this.lastCurbs = curbs;
    this.lastLots = lots;
    this.rebuildGarages();
    this.rebuildLotFeatures();
    this.rebuildParkedCars();
    if (this.overlayOn) this.rebuildOverlay();
  }

  clear() {
    this.lastGarages = new Float32Array(0);
    this.lastCurbs = new Float32Array(0);
    this.lastLots = new Float32Array(0);
    this.disposeGroup(this.buildings);
    this.disposeGroup(this.lotFeatures);
    this.disposeGroup(this.parkedCars);
    this.disposeGroup(this.overlay);
  }

  private disposeGroup(g: THREE.Group) {
    while (g.children.length > 0) {
      const child = g.children[g.children.length - 1];
      g.remove(child);
      if (child instanceof THREE.Mesh || child instanceof THREE.InstancedMesh) {
        child.geometry.dispose();
        if (Array.isArray(child.material)) {
          for (const m of child.material) m.dispose();
        } else {
          child.material.dispose();
        }
      }
    }
  }

  private rebuildGarages() {
    this.disposeGroup(this.buildings);
    const data = this.lastGarages;
    for (let i = 0; i + GARAGE_STRIDE <= data.length; i += GARAGE_STRIDE) {
      const kind = data[i];
      const x = data[i + 1];
      const y = data[i + 2];
      const half = data[i + 3];
      const fx = data[i + 4];
      const fy = data[i + 5];
      const angle = Math.atan2(fx, fy);
      const root = new THREE.Group();
      root.position.set(x, 0, y);
      root.rotation.y = angle;

      const size = half * 2;
      if (kind === GarageKind.SurfaceLot) {
        const pad = new THREE.Mesh(
          new THREE.BoxGeometry(size, 0.14, size),
          new THREE.MeshLambertMaterial({ color: 0x3b3f45 }),
        );
        pad.receiveShadow = true;
        pad.position.y = 0.07;
        root.add(pad);
        // Painted stall rows.
        const stripeMat = new THREE.MeshBasicMaterial({ color: 0xd8dce0 });
        for (const zOff of [-half * 0.55, 0, half * 0.55]) {
          const line = new THREE.Mesh(new THREE.BoxGeometry(size - 3, 0.02, 0.18), stripeMat);
          line.position.set(0, 0.15, zOff);
          root.add(line);
        }
      } else {
        // Multi-storey concrete parking deck.
        const h = 10.5;
        const core = new THREE.Mesh(
          new THREE.BoxGeometry(size - 1.2, h, size - 1.2),
          new THREE.MeshLambertMaterial({ color: 0x2f343a }),
        );
        core.castShadow = true;
        core.receiveShadow = true;
        core.position.y = h / 2;
        root.add(core);
        const deckMat = new THREE.MeshLambertMaterial({ color: 0xbec4ca });
        for (const floorY of [0.3, 3.6, 6.9, 10.2]) {
          const slab = new THREE.Mesh(new THREE.BoxGeometry(size, 0.85, size), deckMat);
          slab.castShadow = true;
          slab.receiveShadow = true;
          slab.position.y = floorY;
          root.add(slab);
        }
        // Blue roof P badge.
        const badge = new THREE.Mesh(
          new THREE.BoxGeometry(5.5, 0.12, 5.5),
          new THREE.MeshBasicMaterial({ color: 0x1c65b8 }),
        );
        badge.position.y = 10.72;
        root.add(badge);
      }
      this.buildings.add(root);
    }
  }

  private rebuildParkedCars() {
    this.disposeGroup(this.parkedCars);
    const byModel: { x: number; y: number; z: number; yaw: number; paint: THREE.Color }[][] =
      VEHICLES.map(() => []);

    // 1. On-street parked cars along occupied curbs.
    const curbs = this.lastCurbs;
    for (let i = 0; i + CURB_STRIDE <= curbs.length; i += CURB_STRIDE) {
      const ax = curbs[i];
      const ay = curbs[i + 1];
      const bx = curbs[i + 2];
      const by = curbs[i + 3];
      const road = curbs[i + 4];
      const side = curbs[i + 5];
      const offset = curbs[i + 6];
      const stalls = Math.floor(curbs[i + 7]);
      const used = Math.min(Math.floor(curbs[i + 8]), stalls);
      if (used <= 0 || stalls <= 0) continue;

      const dx = bx - ax;
      const dy = by - ay;
      const len = Math.hypot(dx, dy);
      if (len < 12) continue;
      const ux = dx / len;
      const uy = dy / len;
      // Right-hand normal in sim coordinates (x, y).
      const rx = uy;
      const ry = -ux;
      // Vehicle models face +x on y = 0; sim (ux, uy) maps to Three.js (ux, 0, uy).
      const yaw = -Math.atan2(uy, ux);
      const start = 8;
      const usable = Math.max(len - 16, 4);
      for (let k = 0; k < used; k++) {
        const t = start + ((k + 0.5) / Math.max(stalls, 1)) * usable;
        const px = ax + ux * t + rx * offset;
        const py = ay + uy * t + ry * offset;
        const seed = Math.abs(Math.floor(road * 31 + side * 17 + k * 13));
        byModel[vehicleModel(seed)].push({
          x: px,
          y: 0.04,
          z: py,
          yaw,
          paint: vehiclePaint(seed),
        });
      }
    }

    // 2. Surface lot parked cars.
    const garages = this.lastGarages;
    for (let i = 0; i + GARAGE_STRIDE <= garages.length; i += GARAGE_STRIDE) {
      if (garages[i] !== GarageKind.SurfaceLot) continue;
      const cx = garages[i + 1];
      const cy = garages[i + 2];
      const half = garages[i + 3];
      const fx = garages[i + 4];
      const fy = garages[i + 5];
      const used = Math.min(Math.floor(garages[i + 7]), 36);
      if (used <= 0) continue;
      const rx = -fy;
      const ry = fx;
      const yaw = -Math.atan2(fy, fx);
      for (let k = 0; k < used; k++) {
        const row = Math.floor(k / 9);
        const col = k % 9;
        const lx = -half + 2.5 + col * ((half * 2 - 5) / 8);
        const lz = -half + 3.5 + row * ((half * 2 - 7) / 3);
        const px = cx + rx * lx + fx * lz;
        const py = cy + ry * lx + fy * lz;
        const seed = Math.abs(i * 19 + k * 7);
        byModel[vehicleModel(seed)].push({
          x: px,
          y: 0.14,
          z: py,
          yaw,
          paint: vehiclePaint(seed),
        });
      }
    }

    // 3. Parked cars on SFH driveways.
    for (const { idx, stalls, used, zone, wall, lot } of eachLot(this.lastLots)) {
      if (zone !== Zone.ResidentialLow || used <= 0) continue;
      const drive = driveway(lot, wall, stalls);
      if (!drive) continue;
      const { x, y, fx, fy } = wall;
      const yaw = -Math.atan2(fy, fx);
      for (let k = 0; k < Math.min(used, carsAcross(drive)); k++) {
        const seed = Math.abs(idx * 29 + k * 11 + 5);
        const model = vehicleModel(seed);
        const at = carOn(drive, k, VEHICLES[model].length);
        if (!at) continue;
        byModel[model].push({
          x: x + fx * at.out + fy * at.side,
          y: 0.06,
          z: y + fy * at.out - fx * at.side,
          yaw,
          paint: vehiclePaint(seed),
        });
      }
    }

    const dummy = new THREE.Object3D();
    for (let m = 0; m < VEHICLES.length; m++) {
      const list = byModel[m];
      if (list.length === 0) continue;
      const bodyMesh = new THREE.InstancedMesh(
        VEHICLES[m].body(),
        new THREE.MeshLambertMaterial({ color: 0xffffff }),
        list.length,
      );
      const trimMesh = new THREE.InstancedMesh(
        VEHICLES[m].trim(),
        new THREE.MeshLambertMaterial({ vertexColors: true }),
        list.length,
      );
      for (let i = 0; i < list.length; i++) {
        const p = list[i];
        dummy.position.set(p.x, p.y, p.z);
        dummy.rotation.set(0, p.yaw, 0);
        dummy.updateMatrix();
        bodyMesh.setMatrixAt(i, dummy.matrix);
        bodyMesh.setColorAt(i, p.paint);
        trimMesh.setMatrixAt(i, dummy.matrix);
      }
      bodyMesh.frustumCulled = false;
      trimMesh.frustumCulled = false;
      bodyMesh.instanceMatrix.needsUpdate = true;
      if (bodyMesh.instanceColor) bodyMesh.instanceColor.needsUpdate = true;
      trimMesh.instanceMatrix.needsUpdate = true;
      this.parkedCars.add(bodyMesh, trimMesh);
    }
  }

  /** Draws SFH driveways/garage doors and apartment/townhouse ground-floor garage portals for
   * buildings that have off-street parking stalls. */
  private rebuildLotFeatures() {
    this.disposeGroup(this.lotFeatures);
    const pads: { x: number; y: number; z: number; yaw: number; sx: number; sz: number }[] = [];
    const doors: {
      x: number;
      y: number;
      z: number;
      yaw: number;
      sx: number;
      sy: number;
      sz: number;
    }[] = [];
    const surrounds: {
      x: number;
      y: number;
      z: number;
      yaw: number;
      sx: number;
      sy: number;
      sz: number;
    }[] = [];

    for (const { stalls, zone, wall, lot } of eachLot(this.lastLots)) {
      if (stalls <= 0) continue;
      const { x: bx, y: by, fx, fy, width: bw } = wall;
      const rx = fy;
      const ry = -fx;
      // Box local +x points along sim (fx, fy) = Three.js (fx, 0, fy) -> yaw = -atan2(fy, fx).
      const yaw = -Math.atan2(fy, fx);

      if (zone === Zone.ResidentialLow) {
        const drive = driveway(lot, wall, stalls);
        if (!drive) continue;
        const { side, width: wide, depth } = drive;
        const out = (WALL_GAP + depth) / 2;
        pads.push({
          x: bx + fx * out + rx * side,
          y: 0.03,
          z: by + fy * out + ry * side,
          yaw,
          sx: depth - WALL_GAP,
          sz: wide,
        });
        doors.push({
          x: bx + fx * 0.08 + rx * side,
          y: 1.15,
          z: by + fy * 0.08 + ry * side,
          yaw,
          sx: 0.18,
          sy: 2.1,
          sz: Math.min(wide - 0.3, bw * 0.45),
        });
      } else if (zone === Zone.ResidentialHigh || zone === Zone.Mixed || zone === Zone.Townhouse) {
        const portalW = Math.min(Math.max(bw * 0.48, 3.2), 5.6);
        // Short apron into the garage.
        const paving = apron(lot, wall, portalW + 0.8);
        if (paving) {
          const out = (WALL_GAP + paving.depth) / 2;
          pads.push({
            x: bx + fx * out,
            y: 0.03,
            z: by + fy * out,
            yaw,
            sx: paving.depth - WALL_GAP,
            sz: paving.width,
          });
        }
        // Concrete podium surround + dark recessed garage opening.
        surrounds.push({
          x: bx + fx * 0.16,
          y: 1.6,
          z: by + fy * 0.16,
          yaw,
          sx: 0.36,
          sy: 3.2,
          sz: portalW + 1.0,
        });
        doors.push({
          x: bx + fx * 0.26,
          y: 1.3,
          z: by + fy * 0.26,
          yaw,
          sx: 0.22,
          sy: 2.5,
          sz: portalW,
        });
      }
    }

    const addBoxes = (
      items: {
        x: number;
        y: number;
        z: number;
        yaw: number;
        sx: number;
        sy?: number;
        sz: number;
      }[],
      color: number,
      defaultY: number,
    ) => {
      if (items.length === 0) return;
      const mesh = new THREE.InstancedMesh(
        new THREE.BoxGeometry(1, 1, 1),
        new THREE.MeshLambertMaterial({ color }),
        items.length,
      );
      const dummy = new THREE.Object3D();
      for (let i = 0; i < items.length; i++) {
        const p = items[i];
        dummy.position.set(p.x, p.y, p.z);
        dummy.rotation.set(0, p.yaw, 0);
        dummy.scale.set(p.sx, p.sy ?? defaultY, p.sz);
        dummy.updateMatrix();
        mesh.setMatrixAt(i, dummy.matrix);
      }
      mesh.frustumCulled = false;
      mesh.instanceMatrix.needsUpdate = true;
      this.lotFeatures.add(mesh);
    };

    addBoxes(pads, 0x8e9296, 0.06);
    addBoxes(surrounds, 0xbec4ca, 3.2);
    addBoxes(doors, 0x2a2f36, 2.2);
  }

  private rebuildOverlay() {
    this.disposeGroup(this.overlay);
    const curbs = this.lastCurbs;
    for (let i = 0; i + CURB_STRIDE <= curbs.length; i += CURB_STRIDE) {
      const ax = curbs[i];
      const ay = curbs[i + 1];
      const bx = curbs[i + 2];
      const by = curbs[i + 3];
      const offset = curbs[i + 6];
      const stalls = curbs[i + 7];
      const used = curbs[i + 8];
      const pressure = curbs[i + 9];
      const dx = bx - ax;
      const dy = by - ay;
      const len = Math.hypot(dx, dy);
      if (len < 4) continue;
      const ux = dx / len;
      const uy = dy / len;
      const mx = (ax + bx) * 0.5 + uy * offset;
      const my = (ay + by) * 0.5 - ux * offset;
      const strip = new THREE.Mesh(
        new THREE.BoxGeometry(2.2, 0.25, Math.max(len - 8, 2)),
        new THREE.MeshBasicMaterial({
          color: occupancyColor(used, stalls, pressure),
          transparent: true,
          opacity: 0.72,
        }),
      );
      strip.position.set(mx, 0.3, my);
      strip.rotation.y = Math.atan2(ux, uy);
      this.overlay.add(strip);
    }

    const lots = this.lastLots;
    for (let i = 0; i + LOT_HEADER <= lots.length; ) {
      const stalls = lots[i];
      const used = lots[i + 1];
      const n = Math.floor(lots[i + 8]);
      i += LOT_HEADER;
      if (n < 3 || i + n * 2 > lots.length) break;
      const shape = new THREE.Shape();
      // `rotateX(-PI/2)` maps 2D (x, y) -> 3D (x, 0, -y), so negate sim y to land on z = +y.
      shape.moveTo(lots[i], -lots[i + 1]);
      for (let k = 1; k < n; k++) {
        shape.lineTo(lots[i + k * 2], -lots[i + k * 2 + 1]);
      }
      shape.closePath();
      i += n * 2;
      const geo = new THREE.ShapeGeometry(shape);
      geo.rotateX(-Math.PI / 2);
      const mesh = new THREE.Mesh(
        geo,
        new THREE.MeshBasicMaterial({
          color: occupancyColor(used, stalls, 0),
          transparent: true,
          opacity: 0.42,
        }),
      );
      mesh.position.y = 0.22;
      this.overlay.add(mesh);
    }
  }
}
