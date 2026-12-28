// The Parking data view (ADR 0097): how full each kerb and each building's own stalls are, in
// one mesh however big the city is. Display only.
import * as THREE from 'three';
import type { Pt } from './building-kit/polygon.ts';
import { CURB_STRIDE } from './protocol-parking.ts';

const STRIP = 2.2;

function occupancyColor(used: number, stalls: number, pressure: number): THREE.Color {
  const full = stalls > 0 ? used / stalls : 0;
  return pressure > 0.25 || full >= 0.9 ? RED : full >= 0.6 ? AMBER : GREEN;
}
const RED = new THREE.Color(0xd93829);
const AMBER = new THREE.Color(0xe59a1f);
const GREEN = new THREE.Color(0x2e9e5b);

/** Ground with stalls, coloured `up` metres above the street. */
export interface Filled {
  stalls: number;
  used: number;
  lot: Pt[];
  up?: number;
}

export class ParkingOverlay {
  readonly mesh = new THREE.Mesh(
    new THREE.BufferGeometry(),
    new THREE.MeshBasicMaterial({
      vertexColors: true,
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
    }),
  );

  constructor() {
    this.mesh.frustumCulled = false;
    // Over the road surface, whose layers go up to 5.5.
    this.mesh.renderOrder = 6;
  }

  update(curbs: Float32Array, lots: Iterable<Filled>) {
    const at: number[] = [];
    const colors: number[] = [];
    const index: number[] = [];
    const point = (x: number, y: number, up: number, c: THREE.Color, alpha: number) => {
      at.push(x, up, y);
      colors.push(c.r, c.g, c.b, alpha);
    };
    for (const { stalls, used, lot, up = 0.22 } of lots) {
      const first = at.length / 3;
      const color = occupancyColor(used, stalls, 0);
      for (const [x, y] of lot) point(x, y, up, color, 0.42);
      const outline = lot.map(([x, y]) => new THREE.Vector2(x, y));
      for (const face of THREE.ShapeUtils.triangulateShape(outline, []))
        index.push(...face.map((k) => first + k));
    }
    for (let i = 0; i + CURB_STRIDE <= curbs.length; i += CURB_STRIDE) {
      const [ax, ay, bx, by, , , stalls, used, pressure] = curbs.subarray(i, i + CURB_STRIDE);
      const len = Math.hypot(bx - ax, by - ay);
      if (len < 0.01) continue;
      const [nx, ny] = [((by - ay) / len) * (STRIP / 2), ((ax - bx) / len) * (STRIP / 2)];
      const color = occupancyColor(used, stalls, pressure);
      const k = at.length / 3;
      point(ax - nx, ay - ny, 0.3, color, 0.72);
      point(ax + nx, ay + ny, 0.3, color, 0.72);
      point(bx + nx, by + ny, 0.3, color, 0.72);
      point(bx - nx, by - ny, 0.3, color, 0.72);
      index.push(k, k + 1, k + 2, k, k + 2, k + 3);
    }
    this.clear();
    const geometry = this.mesh.geometry;
    geometry.setAttribute('position', new THREE.Float32BufferAttribute(at, 3));
    geometry.setAttribute('color', new THREE.Float32BufferAttribute(colors, 4));
    geometry.setIndex(index);
  }

  clear() {
    this.mesh.geometry.dispose();
    this.mesh.geometry = new THREE.BufferGeometry();
  }
}
