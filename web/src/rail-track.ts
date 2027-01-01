// The railway's track (ADR 0118): gravel, sleepers and rails along the sim's line, its platforms and
// bridges. Lies flat on the ground like the roads, which are drawn between the sleepers and the
// rails, so at a level crossing the rails run through the asphalt. Display only.
import * as THREE from 'three';
import { MeshBuilder } from './building-kit/mesh.ts';
import type { Pt } from './building-kit/polygon.ts';

/** Each way has its own track, this far from the middle, metres; as in the sim. */
export const TRACK = 2.1;
/** The line is straight and wider for this far to either side of its station's middle. */
export const PLATFORM_HALF = 46;
const PLATFORM = [3.85, 8.6] as const;
export const PLATFORM_TOP = 0.95;
const GRAVEL = 4.7;
const GAUGE = 0.75;
const RAIL = 0.09;
const SLEEPER = { step: 1.3, half: 1.3, wide: 0.3 };

const color = (c: number) => new THREE.Color(c);
const gravel = color(0x9c958a);
const sleeper = color(0x6a5d50);
const steel = color(0x565a60);
const concrete = color(0xcdc8bc);
const edging = color(0xefe9da);
const wall = color(0xa59f93);

/** Points along a line by metres, with the unit direction there. */
export class Way {
  readonly length: number;
  private readonly at: number[] = [0];
  private readonly line: Float32Array;
  constructor(line: Float32Array) {
    this.line = line;
    for (let i = 2; i < line.length; i += 2)
      this.at.push(
        this.at[this.at.length - 1] + Math.hypot(line[i] - line[i - 2], line[i + 1] - line[i - 1]),
      );
    this.length = this.at[this.at.length - 1];
  }

  /** Where each point of the line is, metres along it. */
  get stops(): readonly number[] {
    return this.at;
  }

  point(m: number): { p: Pt; u: Pt } {
    let [low, high] = [0, this.at.length - 1];
    while (high - low > 1) {
      const mid = (low + high) >> 1;
      if (this.at[mid] <= m) low = mid;
      else high = mid;
    }
    const k = 2 * low;
    const [ax, ay, bx, by] = this.line.subarray(k, k + 4);
    const length = this.at[high] - this.at[low] || 1;
    const u: Pt = [(bx - ax) / length, (by - ay) / length];
    const t = m - this.at[low];
    return { p: [ax + u[0] * t, ay + u[1] * t], u };
  }

  /** How far along the point nearest to `(x, y)` is. */
  nearest(x: number, y: number): number {
    let [best, at] = [Infinity, 0];
    for (let i = 0; i + 1 < this.at.length; i++) {
      const [ax, ay, bx, by] = this.line.subarray(2 * i, 2 * i + 4);
      const [dx, dy] = [bx - ax, by - ay];
      const t = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)));
      const away = Math.hypot(ax + dx * t - x, ay + dy * t - y);
      if (away < best) [best, at] = [away, this.at[i] + t * (this.at[i + 1] - this.at[i])];
    }
    return at;
  }
}

/** The point `side` metres to the left of `m` metres along. */
function beside(way: Way, m: number, side: number): Pt {
  const { p, u } = way.point(m);
  return [p[0] - u[1] * side, p[1] + u[0] * side];
}

/** A flat strip from `left` to `right` of the line, mitred at its points. */
function strip(mb: MeshBuilder, line: Float32Array, left: number, right: number, c: THREE.Color) {
  const n = line.length / 2;
  const at = (i: number, side: number): [number, number, number] => {
    const [a, b] = [Math.max(i - 1, 0), Math.min(i + 1, n - 1)];
    const [dx, dy] = [line[2 * b] - line[2 * a], line[2 * b + 1] - line[2 * a + 1]];
    const length = Math.hypot(dx, dy) || 1;
    return [line[2 * i] - (dy / length) * side, 0, line[2 * i + 1] + (dx / length) * side];
  };
  for (let i = 0; i + 1 < n; i++)
    mb.quad(at(i, left), at(i + 1, left), at(i + 1, right), at(i, right), c, [0, 1, 0]);
}

/** Gravel and sleepers, which roads are drawn over. */
export function bedGeometry(line: Float32Array): THREE.BufferGeometry {
  const mb = new MeshBuilder();
  if (line.length < 4) return mb.geometry();
  strip(mb, line, GRAVEL, -GRAVEL, gravel);
  const way = new Way(line);
  const { step, half, wide } = SLEEPER;
  for (let m = step; m < way.length; m += step) {
    const { p, u } = way.point(m);
    for (const side of [-TRACK, TRACK]) {
      const at = (along: number, across: number): [number, number, number] => [
        p[0] + u[0] * along - u[1] * (side + across),
        0,
        p[1] + u[1] * along + u[0] * (side + across),
      ];
      const w = wide / 2;
      mb.quad(at(-w, half), at(w, half), at(w, -half), at(-w, -half), sleeper, [0, 1, 0]);
    }
  }
  return mb.geometry();
}

/** The four rails, which are drawn over roads. */
export function railsGeometry(line: Float32Array): THREE.BufferGeometry {
  const mb = new MeshBuilder();
  for (const track of [-TRACK, TRACK])
    for (const rail of [-GAUGE, GAUGE])
      strip(mb, line, track + rail + RAIL, track + rail - RAIL, steel);
  return mb.geometry();
}

/** Both platforms, with a shelter and lamps, `middle` metres along the line. */
export function platformGeometry(way: Way, middle: number, far: number): THREE.BufferGeometry {
  const mb = new MeshBuilder();
  const [near, back] = PLATFORM;
  const up: [number, number, number] = [0, 1, 0];
  for (const side of [-1, 1]) {
    const pieces = 8;
    for (let i = 0; i < pieces; i++) {
      const [a, b] = [i, i + 1].map((k) => middle + PLATFORM_HALF * ((2 * k) / pieces - 1));
      const v = (m: number, s: number, y: number): [number, number, number] => {
        const [x, z] = beside(way, m, side * s);
        return [x, y, z];
      };
      const top = (from: number, to: number, c: THREE.Color) =>
        mb.quad(
          v(a, from, PLATFORM_TOP),
          v(b, from, PLATFORM_TOP),
          v(b, to, PLATFORM_TOP),
          v(a, to, PLATFORM_TOP),
          c,
          up,
        );
      top(near, near + 0.5, edging);
      top(near + 0.5, back, concrete);
      const { u } = way.point(a);
      const out: [number, number, number] = [-u[1] * side, 0, u[0] * side];
      for (const [s, sign] of [
        [near, -1],
        [back, 1],
      ])
        mb.quad(v(a, s, 0), v(b, s, 0), v(b, s, PLATFORM_TOP), v(a, s, PLATFORM_TOP), wall, [
          out[0] * sign,
          0,
          out[2] * sign,
        ]);
    }
    furnish(mb, way, middle, side, side === far);
  }
  return mb.geometry();
}

const wood = color(0x8a6a4c);
const roof = color(0x5c4a44);
const post = color(0x4c565c);
const sign = color(0x2f5d7c);
const lens = color(0xfff1d6);
const glow = color(0xffd08a);

/** Lamps and name boards, and a shelter on the platform that has no building behind it. */
function furnish(mb: MeshBuilder, way: Way, middle: number, side: number, shelter: boolean) {
  const put = (m: number, s: number) => {
    const { u } = way.point(middle + m);
    return { at: beside(way, middle + m, side * s), rot: -Math.atan2(u[1], u[0]) };
  };
  for (const m of [-36, -12, 12, 36]) {
    const { at, rot } = put(m, 8.1);
    mb.box(at, PLATFORM_TOP, 0.14, 3.6, 0.14, rot, post);
    mb.glow.copy(glow);
    mb.box(put(m, 7.7).at, PLATFORM_TOP + 3.5, 0.3, 0.16, 0.9, rot, lens);
    mb.glow.set(0x000000);
  }
  for (const m of [-26, 26]) {
    const { at, rot } = put(m, 8.1);
    mb.box(at, PLATFORM_TOP + 1, 3, 0.8, 0.08, rot, sign);
    for (const d of [-1.3, 1.3]) mb.box(put(m + d, 8.1).at, PLATFORM_TOP, 0.1, 1.1, 0.1, rot, post);
  }
  for (const m of shelter ? [-20, 5, 20] : [-20, 20]) {
    const { at, rot } = put(m, 7.6);
    mb.box(at, PLATFORM_TOP, 2, 0.45, 0.5, rot, wood);
  }
  if (!shelter) return;
  const { at, rot } = put(0, 8.2);
  mb.box(at, PLATFORM_TOP, 9, 2.5, 0.15, rot, wood);
  mb.box(put(0, 7.1).at, PLATFORM_TOP + 2.5, 9.8, 0.16, 3, rot, roof);
  for (const m of [-4.3, 4.3]) mb.box(put(m, 6.1).at, PLATFORM_TOP, 0.12, 2.5, 0.12, rot, post);
}
