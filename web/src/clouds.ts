// Low-poly clouds around the viewer, as one mesh. They are only ever seen from its centre, so
// puffs sorted far to near cover each other correctly without a depth buffer.
import * as THREE from 'three';
import { dropArraysOnUpload } from './building-kit/mesh.ts';
import { rng } from './scenery/noise.ts';

export const CLOUDS = 34;
const DISTANCE = 10;

interface Puff {
  centre: THREE.Vector3;
  size: THREE.Vector3;
  /** Flat underside of its cloud. */
  base: number;
  turn: number;
}

function puffs(): Puff[] {
  const r = rng(515);
  const out: Puff[] = [];
  for (let i = 0; i < CLOUDS; i++) {
    const turn = ((i + r() * 0.9) / CLOUDS) * Math.PI * 2;
    const elevation = 0.07 + r() * 0.3;
    // Clouds low in the sky are further off, so smaller.
    const half = (0.35 + elevation * 2.4) * (0.7 + r() * 0.6);
    const base = Math.sin(elevation) * DISTANCE;
    const [cos, sin] = [Math.cos(turn), Math.sin(turn)];
    const count = 5 + Math.floor(r() * 4);
    for (let k = 0; k < count; k++) {
      const along = ((k + 0.5) / count) * 2 - 1;
      const bulk = half * (0.22 + 0.26 * (1 - along * along)) * (0.8 + r() * 0.45);
      const near = DISTANCE + (r() - 0.5) * half * 0.6;
      out.push({
        centre: new THREE.Vector3(
          cos * near - sin * along * half,
          base + bulk * 0.25,
          sin * near + cos * along * half,
        ),
        size: new THREE.Vector3(bulk * 1.25, bulk * 0.8, bulk * 1.25),
        base,
        turn: r() * 6,
      });
    }
  }
  return out.sort((a, b) => b.centre.length() - a.centre.length());
}

export function cloudGeometry(): THREE.BufferGeometry {
  const ball = new THREE.IcosahedronGeometry(1, 1).getAttribute('position');
  const all = puffs();
  const positions = new Float32Array(all.length * ball.count * 3);
  const p = new THREE.Vector3();
  let at = 0;
  for (const { centre, size, base, turn } of all)
    for (let i = 0; i < ball.count; i++) {
      p.fromBufferAttribute(ball, i).applyAxisAngle(THREE.Object3D.DEFAULT_UP, turn);
      p.multiply(size).add(centre);
      positions.set([p.x, Math.max(p.y, base), p.z], at);
      at += 3;
    }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
  geometry.computeVertexNormals(); // No index, so faces stay flat.
  geometry.computeBoundingSphere();
  dropArraysOnUpload(geometry);
  return geometry;
}
