import * as THREE from 'three';
import type { MeshBuilder } from '../building-kit/mesh.ts';
import { inside, type Pt } from '../building-kit/polygon.ts';
import { spread } from '../subdivide.ts';

// Linear scale in sRGB bytes. Even the best lawn belongs beside the town's meadow grass.
const LOW = [177, 162, 119];
const HIGH = [143, 172, 121];
const DRY = [181, 156, 100];
const DRY_SHARE = 0.52;
const HUE_JITTER = 5;
const LIGHT_JITTER = 6;
const FADE_SECONDS = 1.5;

export interface LandGrid {
  cells: Uint8Array;
  layout: [number, number, number, number, number];
}

/** A small shift towards straw or blue-green and an independent shift in lightness.
 * Hash the stable building ID, never the packed slot, time of day or geometry. */
export function lawnColor(id: number, value: number, dry: boolean) {
  let hash = Math.imul(id + 1, 0x9e3779b1);
  hash = Math.imul(hash ^ (hash >>> 16), 0x85ebca6b);
  const hue = ((hash & 255) / 127.5 - 1) * HUE_JITTER;
  const light = (((hash >>> 16) & 255) / 127.5 - 1) * LIGHT_JITTER;
  return LOW.map((low, i) => {
    const base = THREE.MathUtils.lerp(low, HIGH[i], value / 100);
    const grass = dry ? THREE.MathUtils.lerp(base, DRY[i], DRY_SHARE) : base;
    return Math.round(grass + light + (1 - i) * hue);
  });
}

/** Approximate the card's lot mean. Each zone cell centre inside the outline contributes
 * once, so the same pollution cell may count several times. Retained slivers without a
 * centre take the nearest sample. This colour is never used to price or rate a home. */
export function samples(lot: Pt[], [x, y, size, cols, rows]: LandGrid['layout']) {
  if (!(size > 0 && cols > 0 && rows > 0)) return [];
  const step = size / 4;
  let left = Infinity,
    top = Infinity,
    right = -Infinity,
    bottom = -Infinity;
  for (const [u, v] of lot) {
    left = Math.min(left, u);
    right = Math.max(right, u);
    top = Math.min(top, v);
    bottom = Math.max(bottom, v);
  }
  const indices: number[] = [];
  const lastRow = Math.min(rows * 4, Math.ceil((bottom - y) / step));
  const lastCol = Math.min(cols * 4, Math.ceil((right - x) / step));
  for (let r = Math.max(0, Math.floor((top - y) / step)); r < lastRow; r++) {
    for (let c = Math.max(0, Math.floor((left - x) / step)); c < lastCol; c++) {
      if (inside([x + (c + 0.5) * step, y + (r + 0.5) * step], lot))
        indices.push(4 * ((r >> 2) * cols + (c >> 2)) + 3);
    }
  }
  if (!indices.length) {
    const c = THREE.MathUtils.clamp(Math.floor(((left + right) / 2 - x) / size), 0, cols - 1);
    const r = THREE.MathUtils.clamp(Math.floor(((top + bottom) / 2 - y) / size), 0, rows - 1);
    indices.push(4 * (r * cols + c) + 3);
  }
  return indices;
}

interface Patch {
  id: number;
  dry: boolean;
  lot: Pt[];
  start: number;
  end: number;
  indices: number[];
  value: number;
  from: number[];
  to: number[];
  since: number;
}

/** Only the ground colour bytes stay on the CPU. Land snapshots never rebuild the tile. */
export class Lawns {
  private patches: Patch[] = [];
  private grid?: LandGrid;
  private geometry?: THREE.BufferGeometry;
  private moving = false;

  add(surface: MeshBuilder, lot: Pt[], id: number, dry: boolean) {
    const to = lawnColor(id, 50, dry);
    const start = surface.vertexCount;
    surface.separateCorners();
    surface.poly(lot, 0, new THREE.Color((to[0] << 16) | (to[1] << 8) | to[2]));
    const end = surface.vertexCount;
    if (end > start)
      this.patches.push({
        id,
        dry,
        lot,
        start,
        end,
        indices: [],
        value: 50,
        from: to,
        to,
        since: -Infinity,
      });
  }

  attach(geometry: THREE.BufferGeometry) {
    if (!this.patches.length) return;
    const attr = geometry.getAttribute('color') as THREE.InterleavedBufferAttribute;
    this.geometry = geometry;
    attr.data.setUsage(THREE.DynamicDrawUsage);
    // Undo dropArraysOnUpload only for these live bytes.
    attr.data.onUpload(() => {});
  }

  update(grid: LandGrid | undefined, now: number, animate: boolean) {
    // Looked up each time: hills cut the tile's long triangles and give it new buffers.
    const color = this.geometry?.getAttribute('color') as THREE.InterleavedBufferAttribute;
    const colors = color?.data;
    if (!colors || !grid || (!this.moving && grid === this.grid)) return;
    const resample = !this.grid || grid.layout.some((v, i) => v !== this.grid?.layout[i]);
    let changed = false;
    this.moving = false;
    for (const p of this.patches) {
      if (resample) p.indices = samples(p.lot, grid.layout);
      if (grid !== this.grid) {
        let sum = 0;
        for (const index of p.indices) sum += grid.cells[index] ?? 128;
        const value = p.indices.length
          ? Math.round((Math.floor(sum / p.indices.length) * 100) / 255)
          : 50;
        if (value !== p.value) {
          p.value = value;
          p.from = p.to.map((_, i) => colors.array[p.start * 4 + i]);
          p.to = lawnColor(p.id, value, p.dry);
          p.since = animate && !resample ? now : now - FADE_SECONDS;
        }
      }
      if (p.since === -Infinity) continue;
      const t = THREE.MathUtils.smoothstep(now - p.since, 0, FADE_SECONDS);
      if (t === 1) p.since = -Infinity;
      else this.moving = true;
      for (let i = 0; i < 3; i++) {
        const value = Math.round(THREE.MathUtils.lerp(p.from[i], p.to[i], t));
        if (colors.array[p.start * 4 + i] === value) continue;
        for (let v = p.start; v < p.end; v++) colors.array[v * 4 + i] = value;
        changed = true;
      }
    }
    this.grid = grid;
    if (!changed) return;
    spread(this.geometry as THREE.BufferGeometry, 'color');
    colors.needsUpdate = true;
  }
}
