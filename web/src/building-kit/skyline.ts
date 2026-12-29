// Raised brickwork along the street edge. Profiles are equal-width bays, measured
// in metres above the roof. The coping stays inside even a narrow party line.
import type * as THREE from 'three';
import type { MeshBuilder } from './mesh.ts';
import { type Building, turn } from './parts.ts';
import { along, edge } from './polygon.ts';

export function skyline(
  mb: MeshBuilder,
  b: Building,
  profile: number[],
  body: THREE.Color,
  coping: THREE.Color,
) {
  const e = edge(b.ring, b.front);
  if (e.L < 2) return;
  const w = (e.L - 0.12) / profile.length;
  const rot = turn(e.u);
  for (const [i, h] of profile.entries()) {
    const c = along(e, 0.06 + (i + 0.5) * w, -0.12);
    mb.box(c, b.height, w, h, 0.44, rot, body);
    mb.box(c, b.height + h, w, 0.16, 0.64, rot, coping);
  }
}
