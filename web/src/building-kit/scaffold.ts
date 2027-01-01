// Display-only scaffolding around a building going up: steel standards along every footprint
// edge, a timber deck and guard rail at each lift, and a diagonal brace per face.
import * as THREE from 'three';
import type { MeshBuilder } from './mesh.ts';
import { along, edge, type Pt } from './polygon.ts';
import { openCorner, type Span } from './site-room.ts';

const STEEL = new THREE.Color(0x9aa0a6);
const TIMBER = new THREE.Color(0xc89a5a);
const RAIL = new THREE.Color(0xe0b23a);
/** Metres: how far the outer standards stand from the wall, lift height, bay length. */
const OUT = 1.2;
export const LIFT = 2;
const BAY = 2.5;
const POLE = 0.12;
/** The middle of a deck, metres out from the wall. */
export const DECK = OUT / 2 + 0.1;

/** Scaffolding round a counter-clockwise footprint `ring` (sim x, y), along the stretches that are `open`,
 * from `base` up `height` metres. */
export function scaffold(
  mb: MeshBuilder,
  ring: Pt[],
  open: Span[][],
  base: number,
  height: number,
) {
  const top = height + 1;
  for (let i = 0; i < ring.length; i++) {
    const e = edge(ring, i);
    if (e.L < 1) continue;
    const rot = Math.atan2(-e.u[1], e.u[0]);
    for (const [from, to] of open[i]) {
      const [L, mid] = [to - from, (from + to) / 2];
      const bays = Math.max(1, Math.round(L / BAY));
      for (let k = 0; k <= bays; k++)
        mb.box(along(e, from + (L * k) / bays, OUT), base, POLE, top, POLE, rot, STEEL);
      // Decks go round the corners that have room.
      const before = from === 0 && openCorner(ring, open, (i + ring.length - 1) % ring.length);
      const after = to === e.L && openCorner(ring, open, i);
      const [a0, b0] = [from - (before ? OUT / 2 : 0), to + (after ? OUT / 2 : 0)];
      for (let y = LIFT; y <= height + 0.01; y += LIFT) {
        mb.box(along(e, (a0 + b0) / 2, DECK), base + y, b0 - a0, 0.08, OUT - 0.1, rot, TIMBER);
        mb.box(along(e, mid, OUT), base + y + 1, L, 0.08, 0.08, rot, RAIL);
      }
      // One brace across the face, from the first standard's foot to the last one's top lift.
      const [a, b] = [along(e, from, OUT + 0.08), along(e, to, OUT + 0.08)];
      const [lo, hi, w] = [base + 0.2, base + Math.max(height, LIFT), 0.1];
      mb.quad(
        [a[0], lo, a[1]],
        [b[0], hi - w, b[1]],
        [b[0], hi + w, b[1]],
        [a[0], lo + 2 * w, a[1]],
        STEEL,
        [e.n[0], 0, e.n[1]],
      );
    }
  }
}
