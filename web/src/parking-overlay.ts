// One Parking data view mesh. Rebuild on edits, recolour in place on arrivals, release on close.
import * as THREE from 'three';
import type { Pt } from './building-kit/polygon.ts';
import { CURB_STRIDE, type ParkingSnapshot } from './protocol-parking.ts';
import { spread } from './subdivide.ts';

const STRIP = 2.2;
const RED = new THREE.Color(0xd93829);
const AMBER = new THREE.Color(0xe59a1f);
const GREEN = new THREE.Color(0x2e9e5b);

interface Site {
  stalls: number;
  id: number;
  lot: Pt[];
  public?: boolean;
  up?: number;
}

const PRIVATE = 0,
  PUBLIC = 1,
  KERB = 2;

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
  /** Exclusive end vertex, kind, stable ID and capacity per patch in mesh order. */
  private patches = new Uint32Array();

  constructor() {
    this.mesh.frustumCulled = false;
    // Over the road surface, whose layers go up to 5.5.
    this.mesh.renderOrder = 6;
  }

  update(curbs: Float32Array, lots: Iterable<Site>) {
    this.clear();
    const at: number[] = [];
    const index: number[] = [];
    const patches: number[] = [];
    for (const site of lots) {
      const first = at.length / 3;
      for (const [x, y] of site.lot) at.push(x, site.up ?? 0.22, y);
      const outline = site.lot.map(([x, y]) => new THREE.Vector2(x, y));
      for (const face of THREE.ShapeUtils.triangulateShape(outline, []))
        index.push(...face.map((k) => first + k));
      patches.push(at.length / 3, site.public ? PUBLIC : PRIVATE, site.id, site.stalls);
    }
    for (let i = 0; i + CURB_STRIDE <= curbs.length; i += CURB_STRIDE) {
      const [ax, ay, bx, by, lane, stalls] = curbs.subarray(i, i + CURB_STRIDE);
      const len = Math.hypot(bx - ax, by - ay);
      if (len < 0.01) continue;
      const [nx, ny] = [((by - ay) / len) * (STRIP / 2), ((ax - bx) / len) * (STRIP / 2)];
      const k = at.length / 3;
      at.push(ax - nx, 0.3, ay - ny, ax + nx, 0.3, ay + ny);
      at.push(bx + nx, 0.3, by + ny, bx - nx, 0.3, by - ny);
      index.push(k, k + 1, k + 2, k, k + 2, k + 3);
      patches.push(k + 4, KERB, lane, stalls);
    }
    this.patches = new Uint32Array(patches);
    const geometry = this.mesh.geometry;
    geometry.setAttribute('position', new THREE.Float32BufferAttribute(at, 3));
    geometry.setAttribute(
      'color',
      new THREE.BufferAttribute(new Float32Array((at.length / 3) * 4), 4),
    );
    geometry.setIndex(index);
  }

  recolor({ garageUse, lotUse, curbUse, pressure }: ParkingSnapshot) {
    const colors = this.mesh.geometry.getAttribute('color');
    const p = this.patches;
    const use = [lotUse, garageUse, curbUse];
    for (let i = 0, k = 0; i < p.length; i += 4) {
      const kind = p[i + 1],
        id = p[i + 2],
        stalls = p[i + 3];
      const cruising = kind === KERB ? pressure[id >> 1] : 0;
      const full = stalls ? use[kind][id] / stalls : 0;
      const c = cruising > 0.25 || full >= 0.9 ? RED : full >= 0.6 ? AMBER : GREEN;
      const alpha = !stalls && cruising < 0.05 ? 0 : kind === KERB ? 0.72 : 0.42;
      for (; k < p[i]; k++) colors.setXYZW(k, c.r, c.g, c.b, alpha);
    }
    spread(this.mesh.geometry, 'color');
    colors.needsUpdate = true;
  }

  clear() {
    this.mesh.geometry.dispose();
    this.mesh.geometry = new THREE.BufferGeometry();
    this.patches = new Uint32Array();
  }
}
