// Stands buildings on sloping ground (ADR 0100): each on a level floor at the highest point under
// its footprint, with its walls carried down to the lowest.
import type * as THREE from 'three';
import { hilly, liftAt } from '../relief.ts';

/** Highest and lowest ground under the footprint of a building record. */
export function footing(record: Float32Array): [number, number] {
  if (!hilly()) return [0, 0];
  let [high, low] = [-Infinity, Infinity];
  for (let i = 6; i < 6 + 2 * record[5]; i += 2) {
    const h = liftAt(record[i], record[i + 1]);
    high = Math.max(high, h);
    low = Math.min(low, h);
  }
  return [high, low];
}

/** Moves the vertices of buildings as built at height 0, one geometry group per record; with
 * `floor` false only their walls reach down, for a mesh that is moved up itself. */
export function standOnLand(
  geometry: THREE.BufferGeometry,
  records: Float32Array,
  starts: number[] = [0],
  floor = true,
): THREE.BufferGeometry {
  if (!hilly()) return geometry;
  const p = geometry.getAttribute('position').array as Float32Array;
  const index = geometry.index?.array as Uint16Array | Uint32Array;
  const moved = new Uint8Array(p.length / 3);
  geometry.groups.forEach(({ start, count }, b) => {
    const [high, low] = footing(records.subarray(starts[b]));
    const up = floor ? high : 0;
    for (let i = start; i < start + count; i++) {
      const v = index[i];
      if (moved[v]) continue;
      moved[v] = 1;
      p[3 * v + 1] += p[3 * v + 1] < 0.02 ? up - (high - low) - 0.4 : up;
    }
  });
  geometry.computeBoundingSphere();
  return geometry;
}
