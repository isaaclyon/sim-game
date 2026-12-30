// Rock on the shore (ADR 0107): low cliffs, boulders and stacks where the sim says a stretch is rock and
// not sand, and the rocks a desert hides the ends of the road from outside behind. They give way to the
// town as trees do. Decoration only.
import * as THREE from 'three';
import { MeshBuilder, type V3 } from '../building-kit/mesh.ts';
import type { Pt } from '../building-kit/polygon.ts';
import { liftAt, wildLift } from '../relief.ts';
import type { Land } from './land.ts';
import { fbm, hash2, rng } from './noise.ts';
import { WATER_Y } from './river-bed.ts';

/** Metres from one place along the shore a cliff is shaped at to the next. */
const STEP = 9;
/** Stretches with less rock than the first have no cliff, with more than the second one of full height. */
const RISES = [0.3, 0.8] as const;
/** The least and the most a cliff stands above the ground behind it, metres. */
const TALL = [1.6, 6.5] as const;
/** Rocks keep this far from roads besides their own size, and streams come out between them, metres. */
const VERGE = 5;
const STREAM = 7;

/** Whether nothing of the town is within some metres of a point. */
type Open = (x: number, y: number, margin: number) => boolean;

interface Station {
  at: Pt;
  /** The way out to sea. */
  out: Pt;
  /** How tall the cliff is here, 0 = none. */
  tall: number;
  seed: number;
}
interface Rock {
  x: number;
  y: number;
  /** What it stands on. */
  ground: number;
  radius: number;
  height: number;
}

export class Crags {
  private readonly shores: Station[][] = [];
  private readonly rocks: Rock[] = [];
  private readonly colors: THREE.Color[];
  private readonly tops: THREE.Color[];
  private last = '';

  /** `ends` is `tails` in the `land` message. */
  constructor(land: Land, ends: Float32Array) {
    const { cliff, cliffDark, grass } = land.biome.ground;
    this.colors = [0, 0.35, 0.7].map((t) =>
      new THREE.Color(cliff).lerp(new THREE.Color(cliffDark), t),
    );
    this.tops = [0.1, 0.35].map((t) => new THREE.Color(cliff).lerp(new THREE.Color(grass), t));
    for (const bank of land.river?.outline() ?? []) this.shore(land, bank);
    if (land.biome.desert) this.hide(land, ends);
  }

  private shore(land: Land, bank: Pt[]) {
    const { river, streams } = land;
    if (!river || !bank.some((p) => river.rock(p) > RISES[0])) return;
    const random = rng(Math.floor(bank[0][0] * 7 + bank[0][1]));
    let run: Station[] = [];
    let left = 0;
    for (let i = 0; i + 1 < bank.length; i++) {
      const [a, b] = [bank[i], bank[i + 1]];
      const [ra, rb] = [river.rock(a), river.rock(b)];
      const long = Math.hypot(b[0] - a[0], b[1] - a[1]);
      if (Math.max(ra, rb) <= RISES[0]) {
        if (run.length > 1) this.shores.push(run);
        [run, left] = [[], 0];
        continue;
      }
      const [c, d] = [bank[Math.max(i - 2, 0)], bank[Math.min(i + 3, bank.length - 1)]];
      const l = Math.hypot(d[0] - c[0], d[1] - c[1]) || 1;
      const out: Pt = [-(d[1] - c[1]) / l, (d[0] - c[0]) / l];
      for (; left < long; left += STEP) {
        const t = left / long;
        const at: Pt = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        const rock = THREE.MathUtils.smoothstep(ra + (rb - ra) * t, ...RISES);
        const seed = random();
        // In bays and heads of their own along it, not one wall.
        const swell = THREE.MathUtils.smoothstep(fbm(at[0] / 70, at[1] / 70, 77), 0.25, 0.75);
        const dry = streams.distance(...at) > STREAM;
        const tall = dry ? rock * (TALL[0] + (TALL[1] - TALL[0]) * swell) * (0.75 + seed * 0.5) : 0;
        run.push({ at, out, tall, seed });
        if (rock > 0.5) this.scatter(land, at, out, random);
      }
      left -= long;
    }
    if (run.length > 1) this.shores.push(run);
  }

  /** Boulders at the foot of a cliff and behind it, and now and then a stack out in the water. */
  private scatter(land: Land, at: Pt, out: Pt, random: () => number) {
    const lay = (off: number, radius: number, height: number) => {
      const [x, y] = [at[0] + out[0] * off, at[1] + out[1] * off];
      const water = land.waterDistance(x, y);
      if (land.streams.distance(x, y) < STREAM || Math.abs(water) < radius * 0.3) return;
      this.rocks.push({
        x,
        y,
        radius,
        height,
        ground: water < 0 ? WATER_Y - 1 : liftAt(x, y) - 0.4,
      });
    };
    if (random() < 0.4) {
      const r = 1.6 + random() * 2.6;
      lay(5 + random() * 8, r, 2 + r * (0.7 + random() * 0.5));
    }
    if (random() < 0.13) lay(-13 - random() * 12, 1.2 + random() * 2, 1.2 + random() * 1.8);
    if (random() < 0.035) {
      const r = 3.5 + random() * 4;
      lay(24 + random() * 26, r, 5 + r * (0.8 + random() * 0.9));
    }
  }

  /** Where trees would look out of place, a heap of rock is what the road goes out of sight behind. */
  private hide(land: Land, ends: Float32Array) {
    for (let i = 0; i < ends.length; i += 1 + 2 * ends[i]) {
      const last = i + 2 * ends[i] - 1;
      if (ends[i] < 2) continue;
      const end: Pt = [ends[last], ends[last + 1]];
      const [dx, dy] = [end[0] - ends[last - 2], end[1] - ends[last - 1]];
      const l = Math.hypot(dx, dy) || 1;
      const [ahead, side] = [[dx / l, dy / l] as Pt, [-dy / l, dx / l] as Pt];
      const random = rng(i * 31 + 5);
      const lay = (on: number, off: number, radius: number) => {
        const x = end[0] + ahead[0] * on + side[0] * off;
        const y = end[1] + ahead[1] * on + side[1] * off;
        if (land.waterDistance(x, y) < radius) return;
        this.rocks.push({
          x,
          y,
          radius,
          height: radius * (0.65 + random() * 0.35),
          ground: wildLift(x, y) - 1.5,
        });
      };
      lay(46, 4, 38);
      lay(34, -44, 27);
      lay(30, 46, 31);
      for (let k = 0; k < 16; k++) {
        const r = 5 + random() * 13;
        const off = (random() < 0.5 ? -1 : 1) * (24 + r + random() * 60);
        lay(30 - random() * 170, off, r);
      }
    }
  }

  /** The rocks the town leaves room for, or null if they are the same as the last time. */
  geometry(open: Open): THREE.BufferGeometry | null {
    const stands = this.shores.map((run) =>
      run.map(
        ({ at, out, tall }) => tall > 0 && open(at[0] - out[0] * 6, at[1] - out[1] * 6, VERGE + 9),
      ),
    );
    const lie = this.rocks.map(({ x, y, radius }) => open(x, y, VERGE + radius));
    const now = [...stands.flat(), ...lie].map(Number).join('');
    if (now === this.last) return null;
    this.last = now;
    const mb = new MeshBuilder();
    this.shores.forEach((run, i) => {
      this.cliffs(mb, run, stands[i]);
    });
    this.rocks.forEach((rock, i) => {
      if (lie[i]) this.boulder(mb, rock);
    });
    return mb.geometry();
  }

  private pick(from: THREE.Color[], a: V3, b: V3): THREE.Color {
    return from[
      Math.floor(hash2(Math.round(a[0] * 3 + b[2]), Math.round(a[2] * 3 + b[0])) * from.length)
    ];
  }

  private cliffs(mb: MeshBuilder, run: Station[], stands: boolean[]) {
    /** Up from the water, over the top and down behind. */
    const profile = ({ at, out, tall, seed }: Station, on: boolean): V3[] => {
      const place = (off: number, y: (x: number, z: number) => number): V3 => {
        const [x, z] = [at[0] + out[0] * off, at[1] + out[1] * off];
        return [x, y(x, z), z];
      };
      const h = on ? tall : 0;
      const wide = 0.4 + h / TALL[1];
      const jut = (seed - 0.5) * 4 * wide;
      return [
        place(1 + 5 * wide + jut, () => WATER_Y - 1),
        place(0.5 + 2 * wide + jut, () => (h ? h * 0.45 : -0.6)),
        place(-1 - 2 * wide + jut, (x, z) => liftAt(x, z) + (h || -0.6)),
        place(-3 - 7 * wide + jut, (x, z) => liftAt(x, z) + (h ? h * 0.55 : -0.6)),
        place(-7 - 13 * wide - jut, (x, z) => liftAt(x, z) - 0.6),
      ];
    };
    const lines = run.map((s, i) => profile(s, stands[i]));
    for (let i = 0; i + 1 < run.length; i++) {
      if (!stands[i] && !stands[i + 1]) continue;
      const [a, b] = [lines[i], lines[i + 1]];
      const out = run[i].out;
      for (let k = 0; k + 1 < a.length; k++) {
        const dir: V3 = k < 2 ? [out[0], 0.6, out[1]] : [0, 1, 0];
        const from = k < 2 ? this.colors : this.tops;
        if (run[i].seed < 0.5) {
          mb.tri(a[k], b[k], b[k + 1], this.pick(from, a[k], b[k + 1]), dir);
          mb.tri(a[k], b[k + 1], a[k + 1], this.pick(from, a[k + 1], b[k + 1]), dir);
        } else {
          mb.tri(a[k], b[k], a[k + 1], this.pick(from, a[k + 1], b[k]), dir);
          mb.tri(b[k], b[k + 1], a[k + 1], this.pick(from, b[k + 1], b[k]), dir);
        }
      }
    }
  }

  private boulder(mb: MeshBuilder, { x, y, ground, radius, height }: Rock) {
    const random = rng(Math.floor(x * 13 + y * 7));
    const n = 6;
    const turn = random() * 7;
    const ring = (r: number, h: number): V3[] =>
      Array.from({ length: n }, (_, k) => {
        const a = turn + ((k + random() * 0.5) / n) * Math.PI * 2;
        const far = r * radius * (0.8 + random() * 0.35);
        return [
          x + Math.cos(a) * far,
          ground + h * height * (0.85 + random() * 0.3),
          y + Math.sin(a) * far,
        ];
      });
    const [low, high] = [ring(1, 0), ring(0.78, 0.78)];
    for (const p of low) p[1] = ground;
    const top: V3 = [
      x + (random() - 0.5) * radius * 0.5,
      ground + height,
      y + (random() - 0.5) * radius * 0.5,
    ];
    for (let k = 0; k < n; k++) {
      const j = (k + 1) % n;
      const dir: V3 = [low[k][0] + low[j][0] - 2 * x, radius * 0.3, low[k][2] + low[j][2] - 2 * y];
      mb.tri(low[k], low[j], high[j], this.pick(this.colors, low[k], high[j]), dir);
      mb.tri(low[k], high[j], high[k], this.pick(this.colors, high[k], high[j]), dir);
      mb.tri(high[k], high[j], top, this.pick(this.tops, high[k], top), [0, 1, 0]);
    }
  }
}
