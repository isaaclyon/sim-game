// Draws streams (ADR 0105): the water and its damp banks on the ground, stone where it goes into a
// culvert, and its mouth, which widens over the sand and runs down the river's bank into the water.
import * as THREE from 'three';
import { MeshBuilder, type V3 } from '../building-kit/mesh.ts';
import type { Pt } from '../building-kit/polygon.ts';
import { STONE, WATER } from '../palette.ts';
import type { River } from './river.ts';
import { shoreShape, WATER_Y } from './river-bed.ts';

/** A point of a stream and half its width there, metres. */
export interface Station {
  p: Pt;
  half: number;
}

/** A stretch of a stream that is drawn, from its source down. */
export interface Run {
  at: Station[];
  /** Whether it comes out of a culvert, and whether it goes into one. */
  walls: [boolean, boolean];
  mouth: Mouth | null;
}

/** Where a stream meets the shore. */
interface Mouth {
  river: River;
  /** The way it runs on, metres of it down the bank to the water, and how far the sand reaches inland. */
  on: Pt;
  down: number;
  sand: number;
}

export interface Brooks {
  /** On the ground. */
  water: THREE.BufferGeometry;
  /** Down the banks, in the river's opening. */
  mouths: THREE.BufferGeometry;
  culverts: THREE.BufferGeometry;
}

/** The damp ground beside the water, metres; less where hardly any runs. */
const BANK = 2.6;
const FULL = 1.1;
/** Less than this is no water to lead through a pipe. */
const LEAST = 0.4;
/** It is this many times as wide at the shore, and at the foot of the bank. */
const WIDER = [1.35, 1.9];
/** Its last piece overlaps the shore and the river's water by this much, metres. */
const PAST = 1.5;

const apart = (a: Pt, b: Pt) => Math.hypot(b[0] - a[0], b[1] - a[1]);
const unit = ([x, y]: Pt): Pt => {
  const l = Math.hypot(x, y) || 1;
  return [x / l, y / l];
};
const plus = (p: Pt, way: Pt, by: number): Pt => [p[0] + way[0] * by, p[1] + way[1] * by];

export const length = (at: Station[]): number =>
  at.reduce((sum, { p }, i) => sum + (i ? apart(at[i - 1].p, p) : 0), 0);

/** The mouth of a run that ends at the shore. */
export function mouthAt(run: Run, river: River): Mouth {
  const { p } = run.at[run.at.length - 1];
  const [x, y] = p;
  const e = 2;
  const out = unit([
    river.distance(x - e, y) - river.distance(x + e, y),
    river.distance(x, y - e) - river.distance(x, y + e),
  ]);
  const { sand, run: wide } = shoreShape(river, x, y);
  const way = heading(run.at, run.at.length - 1);
  // Mostly straight down the bank, however it comes to it.
  const on = unit([out[0] + way[0] * 0.5, out[1] + way[1] * 0.5]);
  const down = wide / Math.max(on[0] * out[0] + on[1] * out[1], 0.5);
  return { river, on, down, sand };
}

function heading(at: Station[], i: number): Pt {
  const [a, b] = [at[Math.max(i - 1, 0)].p, at[Math.min(i + 1, at.length - 1)].p];
  return unit([b[0] - a[0], b[1] - a[1]]);
}

/** A run with a point where it comes onto the sand, widening from there; and that point's index. */
function overSand(run: Run): [Station[], number] {
  if (!run.mouth) return [run.at, run.at.length];
  const { river, sand } = run.mouth;
  const out: Station[] = [];
  let from = -1;
  for (const [i, s] of run.at.entries()) {
    const far = river.distance(...s.p);
    const before = run.at[i - 1];
    if (far >= sand) from = -1;
    else if (from < 0) {
      if (before) {
        const was = river.distance(...before.p);
        const t = Math.min(Math.max((was - sand) / (was - far || 1), 0), 1);
        const p = plus(before.p, [s.p[0] - before.p[0], s.p[1] - before.p[1]], t);
        out.push({ p, half: before.half + (s.half - before.half) * t });
      }
      from = Math.max(out.length - 1, 0);
    }
    const wide = 1 + (WIDER[0] - 1) * Math.min(Math.max(1 - far / sand, 0), 1);
    out.push({ p: s.p, half: s.half * wide });
  }
  return [out, from < 0 ? out.length : from];
}

export function brooks(runs: Run[], bank: number): Brooks {
  const [water, mouths, culverts] = [new MeshBuilder(), new MeshBuilder(), new MeshBuilder()];
  const color = (hex: number) => new THREE.Color(hex);
  const [grass, damp, wet] = [color(bank), color(WATER.bank), color(WATER.mid)];
  const flat = ([x, y]: Pt): V3 => [x, 0, y];
  const drawn = runs.map((run) => ({ run, line: overSand(run) }));
  // All the banks first: where two streams meet, neither's crosses the other's water.
  for (const banks of [true, false])
    for (const { run, line } of drawn) {
      const [at, sand] = line;
      const { mouth } = run;
      const sides = at.map(({ p, half }, i): [Pt, Pt] => {
        const [x, y] = heading(at, i);
        const wide = half + (banks ? BANK * Math.min(half / FULL, 1) : 0);
        // Its end lies nearly along the shore, whatever way it comes.
        const [u, v] = mouth && i === at.length - 1 ? mouth.on : [x, y];
        return [plus(p, [-v, u], wide), plus(p, [v, -u], wide)];
      });
      for (let i = 0; i + 1 < sides.length; i++) {
        const [[a, b], [c, e]] = [sides[i], sides[i + 1]];
        const tone = banks ? (i >= sand ? damp : grass) : wet;
        water.quad(flat(a), flat(c), flat(e), flat(b), tone, [0, 1, 0]);
      }
      if (!mouth) continue;
      const [a, b] = sides[sides.length - 1];
      const spread = (apart(a, b) / 2) * (WIDER[1] / WIDER[0] - 1);
      const [x, y] = mouth.on;
      const foot = (q: Pt, side: number): V3 => {
        const [u, v] = plus(plus(q, mouth.on, mouth.down + PAST), [-y * side, x * side], spread);
        return [u, WATER_Y, v];
      };
      mouths.quad(flat(a), foot(a, 1), foot(b, -1), flat(b), banks ? damp : wet, [0, 1, 0]);
      // The river's opening is cut out where the shore is drawn, to a metre or so: hide the seam.
      const over = (q: Pt) => flat(plus(q, mouth.on, PAST));
      water.quad(flat(a), over(a), over(b), flat(b), banks ? damp : wet, [0, 1, 0]);
    }
  for (const { at, walls } of runs) {
    if (walls[0]) culvert(culverts, at[0], heading(at, 0));
    const last = at.length - 1;
    const [x, y] = heading(at, last);
    if (walls[1]) culvert(culverts, at[last], [-x, -y]);
  }
  const down = mouths.geometry();
  // Lit as the water it comes from and goes to is.
  const lit = down.getAttribute('normal');
  for (let i = 0; i < lit.count; i++) lit.setXYZ(i, 0, 1, 0);
  return {
    water: water.geometry(),
    mouths: down,
    culverts: culverts.geometry(),
  };
}

/** A low wall with the end of a pipe in it, facing `way`. */
function culvert(mb: MeshBuilder, { p, half }: Station, way: Pt) {
  if (half < LEAST) return;
  const turn = Math.atan2(-way[0], -way[1]);
  mb.box(p, 0, 2 * half + 2.6, 0.9, 0.8, turn, new THREE.Color(STONE.wall));
  mb.box(plus(p, way, 0.42), 0, 1.7 * half, 0.6, 0.1, turn, new THREE.Color(STONE.pipe));
}
