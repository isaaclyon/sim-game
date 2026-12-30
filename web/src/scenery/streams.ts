// Streams (ADR 0105): narrow water the sim traced down the valleys, drawn on the ground. They are for
// looks only: a road crosses one as if on a culvert, and it runs under lots and zoned ground.
import * as THREE from 'three';
import { MeshBuilder } from '../building-kit/mesh.ts';
import type { Pt } from '../building-kit/polygon.ts';
import { WATER } from '../palette.ts';

/** Side of the squares streams are looked up by, and how far from one `distance` still knows it. */
const CELL = 128;
export const STREAM_REACH = 90;
/** The damp ground beside the water, metres. */
const BANK = 2.6;
/** Numbers per point of a stream in the sim's `[n, x0, y0, half0, …]`. */
const POINT = 3;

/** It ends this far out in the water it runs into, metres. */
const MEETS = 1;

/** Where the way from dry `a` to wet `b` meets the water. */
function shoreOf(a: Pt, b: Pt, river: (x: number, y: number) => number): Pt {
  let [dry, wet] = [0, 1];
  const at = (t: number): Pt => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
  for (let k = 0; k < 8; k++) {
    const t = (dry + wet) / 2;
    if (river(...at(t)) < -MEETS) wet = t;
    else dry = t;
  }
  return at(wet);
}

const key = (i: number, k: number) => (i + 32768) * 65536 + k + 32768;

export class Streams {
  private readonly data: Float32Array;
  /** Per square, where in `data` the pieces near it start. */
  private readonly near = new Map<number, number[]>();

  constructor(data: Float32Array = new Float32Array()) {
    this.data = data;
    for (const [i, last] of this.lines())
      for (let k = i; k < last; k += POINT) {
        const [ax, ay, , bx, by] = data.subarray(k, k + 5);
        const [x0, x1] = [Math.min(ax, bx) - STREAM_REACH, Math.max(ax, bx) + STREAM_REACH];
        const [y0, y1] = [Math.min(ay, by) - STREAM_REACH, Math.max(ay, by) + STREAM_REACH];
        for (let u = Math.floor(x0 / CELL); u <= Math.floor(x1 / CELL); u++)
          for (let v = Math.floor(y0 / CELL); v <= Math.floor(y1 / CELL); v++) {
            const list = this.near.get(key(u, v));
            if (list) list.push(k);
            else this.near.set(key(u, v), [k]);
          }
      }
  }

  /** The first and last point of each stream. */
  private *lines(): Generator<[number, number]> {
    for (let i = 0; i < this.data.length; i += 1 + POINT * this.data[i])
      yield [i + 1, i + 1 + POINT * (this.data[i] - 1)];
  }

  /** Metres from the water of the nearest stream, negative in it; Infinity past `STREAM_REACH`. */
  distance(x: number, y: number): number {
    const list = this.near.get(key(Math.floor(x / CELL), Math.floor(y / CELL)));
    if (!list) return Infinity;
    let best = Infinity;
    const d = this.data;
    for (const k of list) {
      const [ax, ay] = [d[k], d[k + 1]];
      const [dx, dy] = [d[k + 3] - ax, d[k + 4] - ay];
      const t = Math.min(
        Math.max(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1), 0),
        1,
      );
      best = Math.min(best, Math.hypot(ax + dx * t - x, ay + dy * t - y) - d[k + 2]);
    }
    return best < STREAM_REACH ? best : Infinity;
  }

  /** The water and its banks, where a point is `open`, and on to the very shore of what it ends in,
   * `river` metres away. */
  geometry(
    open: (x: number, y: number) => boolean,
    river: (x: number, y: number) => number,
    bank: number,
  ): THREE.BufferGeometry {
    const mb = new MeshBuilder();
    const parts: [Pt, number][][] = [];
    const d = this.data;
    for (const [i, last] of this.lines()) {
      let part: [Pt, number][] = [];
      for (let k = i; k <= last; k += POINT) {
        const at: Pt = [d[k], d[k + 1]];
        const wet = river(...at) < -MEETS;
        const before = part[part.length - 1];
        if (open(...at) && !wet) part.push([at, d[k + 2]]);
        else {
          if (wet && before) part.push([shoreOf(before[0], at, river), d[k + 2]]);
          if (part.length === 2 && wet && before) parts.push(part);
          part = [];
          continue;
        }
        if (part.length === 2) parts.push(part);
      }
    }
    const strip = (part: [Pt, number][], more: number, color: THREE.Color) => {
      const sides = part.map(([p, half], i): [Pt, Pt] => {
        const [a, b] = [part[Math.max(i - 1, 0)][0], part[Math.min(i + 1, part.length - 1)][0]];
        const l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
        const [x, y] = [(-(b[1] - a[1]) / l) * (half + more), ((b[0] - a[0]) / l) * (half + more)];
        return [
          [p[0] + x, p[1] + y],
          [p[0] - x, p[1] - y],
        ];
      });
      for (let i = 0; i + 1 < sides.length; i++) {
        const [[a, b], [c, e]] = [sides[i], sides[i + 1]];
        mb.quad(
          [a[0], 0, a[1]],
          [c[0], 0, c[1]],
          [e[0], 0, e[1]],
          [b[0], 0, b[1]],
          color,
          [0, 1, 0],
        );
      }
    };
    for (const part of parts) strip(part, BANK, new THREE.Color(bank));
    for (const part of parts) strip(part, 0, new THREE.Color(WATER.mid));
    return mb.geometry();
  }
}
