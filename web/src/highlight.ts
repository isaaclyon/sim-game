// The ground of the building picked, washed and edged in sign yellow. Display only.
import * as THREE from 'three';
import { flat, mesh, Triangles } from './overlay-mesh.ts';

const YELLOW = new THREE.Color(0xf8c21c);
const EDGE_M = 0.7;

export class Highlight {
  /** Over the lot's yard and any view's tint. */
  readonly mesh = mesh(flat(0.85), 7, 0.35);
  private key = '';

  /** `[x, y]` per outline point, not closed; empty hides it. */
  set(ring: Float32Array) {
    const key = ring.join();
    if (key === this.key) return;
    this.key = key;
    const n = ring.length / 2;
    this.mesh.visible = n > 0;
    const edge = new Triangles();
    for (let i = 0; i < n; i++) {
      const j = (i + 1) % n;
      edge.segment(ring[2 * i], ring[2 * i + 1], ring[2 * j], ring[2 * j + 1], EDGE_M, YELLOW);
    }
    edge.upload(this.mesh);
  }
}
