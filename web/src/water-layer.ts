// Pumps and water towers (ADR 0052). The sim decides everything; this draws its `water`
// snapshot. The water view tints dense lots, pumps and towers by network, so separate networks
// stand out; dry dense buildings get a badge (`problem-badges.ts`) with or without it.
import * as THREE from 'three';
import { NetworkTint, type Site } from './network-tint.ts';
import type { Spot } from './problem-badges.ts';
import { WATER_PIECE_STRIDE, type WaterKind } from './protocol.ts';
import { createWaterPiece } from './water-pieces.ts';

export class WaterLayer {
  readonly group = new THREE.Group();
  private readonly pieces = new THREE.Group();
  private readonly tint = new NetworkTint();

  constructor() {
    this.group.add(this.pieces, this.tint.mesh);
  }

  /** See `water` in protocol.ts. Returns where badges for dry buildings go. */
  set(pieces: Float32Array, buildings: Float32Array): Spot[] {
    this.pieces.clear();
    const sites: Site[] = [];
    for (let i = 0; i < pieces.length; i += WATER_PIECE_STRIDE) {
      const [kind, x, y, half, fx, fy] = pieces.subarray(i, i + 6);
      const mesh = createWaterPiece(kind as WaterKind, half);
      mesh.position.set(x, 0, y);
      // Local +z is the front; turn it to face (fx, fy) on the ground (sim y = world z).
      mesh.rotation.y = Math.atan2(fx, fy);
      this.pieces.add(mesh);
      sites.push({ x, y, half, front: [fx, fy], network: pieces[i + 8] });
    }
    return this.tint.set(buildings, sites);
  }

  /** The water view tints every network member. */
  setView(on: boolean) {
    this.tint.show(on);
  }
}
