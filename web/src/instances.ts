// Growable instanced meshes for things drawn many times per frame: cars, walkers, signals.
// Only the drawn instances are uploaded after a change (`drawFirst`).

import * as THREE from 'three';

/**
 * Reuses `mesh` if it fits `count` with reasonable slack. Otherwise adds a replacement to `scene`
 * with a fresh `geometry()` and the same `material`. `mesh.count` is how many instances were
 * drawn last frame; `instanceMatrix.count` is capacity.
 */
export function ensureInstances(
  scene: THREE.Object3D,
  mesh: THREE.InstancedMesh | undefined,
  count: number,
  geometry: () => THREE.BufferGeometry,
  material: THREE.Material,
): THREE.InstancedMesh {
  const current = mesh?.instanceMatrix.count ?? 0;
  if (mesh && current >= count && current <= Math.max(256, count * 4)) return mesh;
  if (mesh) {
    scene.remove(mesh);
    mesh.dispose();
    mesh.geometry.dispose();
  }
  // A new batch (e.g. all the trees on the map) needs no headroom yet.
  // Grow geometrically on overflow and release oversized buffers after a city switch.
  const capacity = Math.max(16, count, current < count ? Math.ceil(current * 1.5) : 0);
  const instances = new THREE.InstancedMesh(geometry(), material, capacity);
  instances.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
  instances.frustumCulled = false;
  scene.add(instances);
  return instances;
}

/**
 * Draws the first `count` instances of `mesh` and marks only those for upload. three.js
 * otherwise sends the whole capacity on every change, even with nothing to draw.
 */
export function drawFirst(mesh: THREE.InstancedMesh, count: number) {
  mesh.count = count;
  if (count === 0) return;
  for (const attribute of [mesh.instanceMatrix, mesh.instanceColor]) {
    if (!attribute) continue;
    attribute.clearUpdateRanges();
    attribute.addUpdateRange(0, count * attribute.itemSize);
    attribute.needsUpdate = true;
  }
}
