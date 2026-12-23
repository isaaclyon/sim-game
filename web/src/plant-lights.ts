// Lights power plants share with the buildings' (ADR 0073): lit windows, a red lamp on what is
// tall, and a battery's strip, which must read in the dark. Off by day.
import * as THREE from 'three';
import type { MeshBuilder } from './building-kit/mesh.ts';
import type { Pt } from './building-kit/polygon.ts';
import { nightMaterial } from './lighting.ts';

/** How deep the night is, 0 to 1; `PowerLayer.animate` sets it. */
export const plantNight = { value: 0 };
export const plantMaterial = nightMaterial(plantNight);

const WINDOW = new THREE.Color(0.75, 0.48, 0.18);
const LAMP = new THREE.Color(1, 0.12, 0.08);
const NONE = new THREE.Color(0);
const lampRed = new THREE.Color(0xc0392b);

/** `draw` with every face lit at night in `color`. */
export function lit(mb: MeshBuilder, draw: () => void, color: THREE.Color = WINDOW) {
  mb.glow.copy(color);
  draw();
  mb.glow.copy(NONE);
}

/** A red warning lamp on top of a chimney or tower. */
export function lamp(mb: MeshBuilder, c: Pt, y: number, size = 0.7) {
  lit(mb, () => mb.box(c, y, size, size, size, 0, lampRed), LAMP);
}
