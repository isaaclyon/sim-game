// Lots tinted by the power grid (ADR 0041) or water network (ADR 0052) that serves them, for
// the power and water views. Display only.
import * as THREE from 'three';
import { flat, mesh, Triangles } from './overlay-mesh.ts';
import type { Spot } from './problem-badges.ts';

const UNSERVED = new THREE.Color(0xd6333a);
/** A site is tinted this far past its edge, metres: its pad hides the ground under it. */
const SITE_MARGIN = 4;
/** Badges point this far above the roof, metres. */
const ABOVE_ROOF = 1.5;

/** A distinct colour per network number, the same for the same number. Never red, which means
 * no power or water: hues run from yellow to magenta, starting at blue. */
export function gridColor(grid: number, out = new THREE.Color()): THREE.Color {
  const step = (((grid * 0.618034 + 0.55) % 1) + 1) % 1;
  return out.setHSL(0.14 + 0.72 * step, 0.75, 0.55);
}

/** A plant, pump or tower's square site and its network. */
export interface Site {
  x: number;
  y: number;
  half: number;
  front: [number, number];
  network: number;
}

/**
 * Reads `[x, y, height, network, served, n, x0, y0, …]` per building (see `power` and `water`
 * in protocol.ts): the unserved ones, for badges, and with `shown` every lot's tint.
 */
export class NetworkTint {
  /** Over the zone tint and other overlays, under lot lines and roads. */
  readonly mesh = mesh(flat(0.6), 1.3, 0);
  private buildings: Float32Array = new Float32Array();
  private sites: Site[] = [];

  /** Returns where badges for unserved buildings go. */
  set(buildings: Float32Array, sites: Site[]): Spot[] {
    this.buildings = buildings;
    this.sites = sites;
    this.draw();
    const spots: Spot[] = [];
    for (let i = 0; i < buildings.length; i += 6 + 2 * buildings[i + 5])
      if (!buildings[i + 4])
        spots.push({ x: buildings[i], top: buildings[i + 2] + ABOVE_ROOF, y: buildings[i + 1] });
    return spots;
  }

  show(on: boolean) {
    this.mesh.visible = on;
    this.draw();
  }

  /** Built only while it shows. */
  private draw() {
    if (!this.mesh.visible) return;
    const fills = new Triangles();
    const c = new THREE.Color();
    const b = this.buildings;
    for (let i = 0; i < b.length; i += 6 + 2 * b[i + 5])
      if (b[i + 5]) fills.ring(b, i + 6, b[i + 5], b[i + 4] ? gridColor(b[i + 3], c) : UNSERVED);
    for (const { x, y, half, front, network } of this.sites) {
      const reach = half + SITE_MARGIN;
      const [fx, fy] = [front[0] * reach, front[1] * reach];
      const ring = [x + fx - fy, y + fy + fx, x - fx - fy, y - fy + fx];
      ring.push(x - fx + fy, y - fy - fx, x + fx + fy, y + fy - fx);
      fills.ring(ring, 0, 4, gridColor(network, c));
    }
    fills.upload(this.mesh);
  }
}
