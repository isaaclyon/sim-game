import * as THREE from 'three';
import type { MeshBuilder } from '../building-kit/mesh.ts';
import { along, type Edge, type Pt } from '../building-kit/polygon.ts';
import { rectangle } from './placement.ts';

const clipped = new THREE.Color(0x39734c);
const weeds = [0x8d883c, 0x707538, 0xb2a459].map((c) => new THREE.Color(c));
const petals = [0xff8582, 0xffdfa1, 0xffb4cc].map((c) => new THREE.Color(c));

/** Try two shallow beds on either side of a facade, with the same reservations as other
 * planting. No sampling along the lot or dependence on finding a finite rear boundary. */
export function planting(
  mb: MeshBuilder,
  care: number | undefined,
  e: Edge,
  place: (shape: Pt[], draw: () => void) => boolean,
) {
  if (!care || !Number.isFinite(e.L) || e.L < 4) return;
  for (const side of [0.17, 0.83]) {
    const s = e.L * side;
    const bed = rectangle(e, s, 0.78, 1.85, 0.68);
    place(bed, () => {
      if (care > 0) mb.prism(bed, 0, 0.66, clipped, true);
      for (let k = 0; k < 3; k++) {
        const p = along(e, s + (k - 1) * 0.58, 0.78);
        if (care > 0) mb.cylinder(p, 0.65, 0.25, 0.23, 5, petals[k], 0.18);
        else mb.cylinder(p, 0, 0.29, [0.62, 1.04, 0.4][k], 5, weeds[k], 0.045);
      }
    });
  }
}
