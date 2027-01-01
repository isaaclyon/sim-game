// Where fog gathers: over rivers and lakes and the low ground beside them, and on valley floors, but hardly
// over the open sea. Worked out a few rows a frame, as it takes longer than one. Display only.
import * as THREE from 'three';
import type { Land } from '../scenery/land.ts';
import { seasonUniforms } from './dress.ts';

const SIZE = 160;
const ROWS = 6;
/** Fog reaches this far from the water, metres. */
const REACH = 430;

export class MistMap {
  private land?: Land;
  private row = 0;
  private cells = new Uint8Array(SIZE * SIZE);

  /** Works on the map of `land`; true once it is there. */
  update(land: Land | undefined) {
    if (!land) return;
    if (land !== this.land) {
      this.land = land;
      this.row = 0;
      this.cells = new Uint8Array(SIZE * SIZE);
      seasonUniforms.mistMap.value?.dispose();
      seasonUniforms.mistMap.value = null;
    }
    if (this.row >= SIZE) return;
    const [x0, y0, x1, y1] = land.extent;
    for (let n = 0; n < ROWS && this.row < SIZE; n++, this.row++)
      for (let i = 0; i < SIZE; i++) {
        const x = x0 + ((i + 0.5) / SIZE) * (x1 - x0);
        const y = y0 + ((this.row + 0.5) / SIZE) * (y1 - y0);
        this.cells[this.row * SIZE + i] = Math.round(255 * mistAt(land, x, y));
      }
    if (this.row < SIZE) return;
    const map = new THREE.DataTexture(this.cells, SIZE, SIZE, THREE.RedFormat);
    map.magFilter = map.minFilter = THREE.LinearFilter;
    map.needsUpdate = true;
    seasonUniforms.mistMap.value = map;
    seasonUniforms.mistBox.value.set(x0, y0, x1 - x0, y1 - y0);
  }
}

/** How readily fog lies at a sim point, 0 to 1. */
export function mistAt(land: Land, x: number, y: number): number {
  const { smoothstep } = THREE.MathUtils;
  const water = land.waterDistance(x, y);
  const near = 1 - smoothstep(water, 30, REACH);
  const fresh = near > 0 && land.river ? 1 - 0.85 * land.river.seaAt(x, y) : 0;
  return Math.max(near * fresh, 0.75 * land.valley(x, y));
}
