// Cacti, which stand wherever trees would on a hot, arid map (ADR 0102). Decoration only.
import * as THREE from 'three';
import { dropArrayOnUpload, MeshBuilder } from '../building-kit/mesh.ts';
import type { Pt } from '../building-kit/polygon.ts';
import { Uprights, uprightPoses } from '../upright.ts';
import { hash2 } from './noise.ts';
import type { Tree } from './trees.ts';

const greens = [0x74a862, 0x84b268, 0x679a5e].map((c) => new THREE.Color(c));
const fruit = new THREE.Color(0xc8527a);

/** Two-armed saguaro, one-armed saguaro and prickly pear. */
const SHAPES = 3;

let gardens = false;
/** Whether gardens grow cacti too: set with the land, before any lot is drawn. */
export function setCactusGardens(on: boolean) {
  gardens = on;
}
export const cactusGardens = () => gardens;

/** A ribbed column with a rounded top. */
function column(mb: MeshBuilder, c: Pt, y: number, r: number, h: number, n: number, far: boolean) {
  const sides = far ? 4 : 7;
  mb.cylinder(c, y, r, h - r, sides, greens[n]);
  mb.cylinder(c, y + h - r, r, r, sides, greens[n], r * 0.45);
}

function saguaro(mb: MeshBuilder, c: Pt, s: number, shape: number, turn: number, far: boolean) {
  const [r, h] = [0.52 * s, (shape ? 5.6 : 6.6) * s];
  column(mb, c, 0, r, h, shape, far);
  // Each arm goes out from the trunk and turns up: direction, height and length.
  const arms = [
    [1, 2.5, 2.7],
    [-1, 3.3, 1.9],
  ].slice(shape);
  for (const [side, from, up] of arms) {
    const at = (d: number): Pt => [
      c[0] + Math.cos(turn) * d * side * s,
      c[1] - Math.sin(turn) * d * side * s,
    ];
    mb.box(at(0.85), (from - 0.3) * s, 1.3 * s, 0.6 * s, 0.6 * s, turn, greens[shape]);
    column(mb, at(1.4), (from - 0.35) * s, 0.36 * s, up * s, shape, far);
  }
}

/** Flat pads on edge, one growing from another, with fruit on the top ones. */
function pricklyPear(mb: MeshBuilder, c: Pt, s: number, turn: number, far: boolean) {
  for (const [x, y, size, lean] of [
    [0, 0, 1.5, 0],
    [-0.75, 0.9, 1.15, 0.5],
    [0.7, 1.1, 1.2, -0.4],
    [0.05, 1.35, 1.05, 0.2],
  ]) {
    const p: Pt = [c[0] + Math.cos(turn) * x * s, c[1] - Math.sin(turn) * x * s];
    const [w, h] = [size * s, size * 1.15 * s];
    mb.box(p, y * s, w * 0.7, h, 0.34 * s, turn + lean, greens[1]);
    if (far) continue;
    mb.box(p, y * s + h * 0.2, w, h * 0.6, 0.3 * s, turn + lean, greens[1]);
    if (y) mb.box(p, y * s + h, 0.2 * s, 0.24 * s, 0.2 * s, turn, fruit);
  }
}

/** One cactus of `shape` at `c`, `s` times its usual size, its arms along `turn`. */
export function cactus(
  mb: MeshBuilder,
  c: Pt,
  s: number,
  shape: number,
  turn: number,
  far = false,
) {
  if (shape === 2) pricklyPear(mb, c, s, turn, far);
  else saguaro(mb, c, s, shape, turn, far);
}

/** A garden's cactus, small enough for the ground a garden tree takes. */
export function gardenCactus(mb: MeshBuilder, c: Pt, rand: () => number, far = false) {
  cactus(mb, c, 0.6 + rand() * 0.25, Math.floor(rand() * SHAPES), rand() * Math.PI, far);
}

/** One batch of cacti per shape, in the places a `TreeLayer` would put trees. */
export class CactusLayer {
  readonly group = new THREE.Group();
  private readonly shapes: Uprights[] = [];

  constructor(far = false) {
    const material = new THREE.MeshLambertMaterial({ flatShading: true, vertexColors: true });
    for (let shape = 0; shape < SHAPES; shape++) {
      const mb = new MeshBuilder();
      cactus(mb, [0, 0], 1, shape, 0, far);
      const uprights = new Uprights(mb.geometry(), shape ? material.clone() : material);
      uprights.mesh.castShadow = uprights.mesh.receiveShadow = true;
      this.shapes.push(uprights);
      this.group.add(uprights.mesh);
    }
  }

  set(street: Tree[], wild: Float64Array = new Float64Array()) {
    const poses: number[][] = this.shapes.map(() => []);
    const add = (x: number, y: number, scale: number, width: number) => {
      const r = hash2(Math.floor(x * 13.1), Math.floor(y * 7.7));
      const turn = r * 40;
      // Saguaros are the most of them: they are what reads as a desert from above.
      const shape = r < 0.42 ? 0 : r < 0.76 ? 1 : 2;
      const w = scale * width;
      poses[shape].push(x, 0, y, scale, Math.cos(turn) * w, Math.sin(turn) * w);
    };
    for (let i = 0; i < wild.length; i += 3)
      add(wild[i], wild[i + 1], Math.abs(wild[i + 2]) * 1.5, 1);
    // Slimmer by the road, so that no arm reaches into the traffic.
    for (const { x, y, scale } of street) add(x, y, scale * 0.75, 0.75);
    for (const [shape, list] of poses.entries()) {
      const buffer = uprightPoses(list.length / 6);
      buffer.set(list);
      this.shapes[shape].set(buffer);
      dropArrayOnUpload(buffer);
    }
  }
}
