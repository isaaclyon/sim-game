// Draws the river below the ground (ADR 0074). The ground is one flat layer without depth, so
// the river's outline first marks the pixels where that ground is open; the banks, the water and
// whatever stands under a bridge draw only there. Layers over the ground may keep off the mark.
import * as THREE from 'three';
import { MeshBuilder } from '../building-kit/mesh.ts';
import type { Pt } from '../building-kit/polygon.ts';
import { LEVEL } from '../drape.ts';
import { WATER } from '../palette.ts';
import type { Bank } from './banks.ts';
import type { River } from './river.ts';

/** The water's surface, metres below the ground. */
export const WATER_Y = -4;
/** How far the bank reaches in from its edge down to the water. */
const BANK_RUN = 6;
/** Bands beside the outline: from and to, metres into the river. */
const SHORE = [-9, -3] as const;
const VERGE = [-3, 0] as const;
const SHALLOW = 16;
const MID = 30;
/** The same by the sea: a sandy beach, then shallows a long way out, lightest where waves break. */
const SEA = {
  sand: [-34, -8],
  wet: [-8, 0],
  run: [0, 16],
  surf: [13, 22],
  shallow: [16, 60],
  mid: [16, 150],
} as const;

const MARK = 1;
const only = {
  stencilWrite: true,
  stencilRef: MARK,
  stencilFunc: THREE.EqualStencilFunc,
} as const;
/** Material settings to draw only where the ground is open. */
export const IN_RIVER = only;
/** Material settings to draw only on the ground: colours of land stop at the bank. */
export const ON_LAND = {
  ...only,
  stencilFunc: THREE.NotEqualStencilFunc,
  stencilFuncMask: MARK,
} as const;
const LOTS = 2;
/** As `ON_LAND`, marking what it draws for `OFF_LOTS`. */
export const MARK_LOTS = {
  ...ON_LAND,
  stencilRef: MARK | LOTS,
  stencilWriteMask: LOTS,
  stencilZPass: THREE.ReplaceStencilOp,
} as const;
/** As `ON_LAND`, but not over what `MARK_LOTS` drew before. */
export const OFF_LOTS = {
  ...only,
  stencilRef: 0,
  stencilFunc: THREE.EqualStencilFunc,
} as const;

type Across = readonly [number, number];
/** A bank, and how much of the sea's shore each point of it is. */
interface Side {
  bank: Bank;
  sea: number[];
}

/** Each point pushed into the river by `by`, keeping the band's width round bends. The way out to
 * `sea` is evened out over as much of the shore, or its small bends would fray a wide band. */
function inward(bank: Bank, by: (i: number) => number, sea: number[]): Pt[] {
  const evenly = (i: number, reach: number): Pt => {
    const walk = (step: 1 | -1): Pt => {
      let left = reach;
      let k = i;
      while (left > 0) {
        // An island's shore goes all the way round.
        if (!bank[k + step] && bank[0] === bank[bank.length - 1])
          k = step > 0 ? 0 : bank.length - 1;
        if (!bank[k + step]) break;
        left -= Math.hypot(bank[k + step][0] - bank[k][0], bank[k + step][1] - bank[k][1]);
        k += step;
      }
      return bank[k];
    };
    return side(walk(-1), walk(1));
  };
  const side = (a: Pt, b: Pt): Pt => {
    const l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
    return [-(b[1] - a[1]) / l, (b[0] - a[0]) / l];
  };
  return bank.map((p, i) => {
    if (sea[i] > 0.5) {
      const [x, y] = evenly(i, Math.max(Math.abs(by(i)), 24));
      return [p[0] + x * by(i), p[1] + y * by(i)];
    }
    const before = side(bank[Math.max(i - 1, 0)], bank[Math.max(i, 1)]);
    const after = side(bank[Math.min(i, bank.length - 2)], bank[Math.min(i + 1, bank.length - 1)]);
    const [x, y] = [before[0] + after[0], before[1] + after[1]];
    // Sharp corners would throw the point far off.
    const scale = by(i) / Math.max((x * x + y * y) / 2, 0.7);
    return [p[0] + x * scale, p[1] + y * scale];
  });
}

/** The strip along a bank, `river` or by the sea `coast` metres from it into the water, at heights `y0` and `y1`. */
function band(
  mb: MeshBuilder,
  { bank, sea }: Side,
  river: Across,
  coast: Across,
  [y0, y1]: [number, number],
  color: THREE.Color,
) {
  const at = (k: 0 | 1) => inward(bank, (i) => river[k] + (coast[k] - river[k]) * sea[i], sea);
  const [a, b] = [at(0), at(1)];
  for (let i = 0; i + 1 < bank.length; i++)
    mb.quad(
      [a[i][0], y0, a[i][1]],
      [a[i + 1][0], y0, a[i + 1][1]],
      [b[i + 1][0], y1, b[i + 1][1]],
      [b[i][0], y1, b[i][1]],
      color,
      [0, 1, 0],
    );
}

/** Fans round the points of a rugged shore, so that everywhere within `reach` metres of the sea's
 * shore has the colour: at sharp capes and coves a wide `band` alone would end in frayed edges. */
function rounds(
  mb: MeshBuilder,
  { bank, sea }: Side,
  reach: number,
  y: number,
  color: THREE.Color,
) {
  if (!sea.some((v) => v > 0.5)) return;
  const by = (i: number) => reach * sea[i];
  const out = inward(bank, by, sea);
  let since = Infinity;
  for (const [i, [px, py]] of bank.entries()) {
    since += i ? Math.hypot(px - bank[i - 1][0], py - bank[i - 1][1]) : 0;
    if (sea[i] <= 0.5 || since < by(i) / 5) continue;
    since = 0;
    const middle = Math.atan2(out[i][1] - py, out[i][0] - px);
    const rim = (k: number): [number, number, number] => {
      const a = middle + (k * Math.PI) / 15;
      return [px + Math.cos(a) * by(i), y, py + Math.sin(a) * by(i)];
    };
    for (let k = -8; k < 8; k++) mb.tri([px, y, py], rim(k), rim(k + 1), color, [0, 1, 0]);
  }
}

/** The whole river at height `y`, for `reach` metres past the map. */
function surface(mb: MeshBuilder, river: River, reach: number, y: number, color: THREE.Color) {
  for (const { outer, islands } of river.waters()) mb.poly(outer, y, color, islands);
  for (const sea of river.seasBeyond(reach)) mb.poly(sea, y, color);
  for (const [low, high] of river.beyond(reach))
    for (let i = 0; i + 1 < low.length; i++)
      mb.quad(
        [low[i][0], y, low[i][1]],
        [low[i + 1][0], y, low[i + 1][1]],
        [high[i + 1][0], y, high[i + 1][1]],
        [high[i][0], y, high[i][1]],
        color,
        [0, 1, 0],
      );
}

/** Ground among hills hides what is behind it; this opens it over the river, for the piers. */
const deepest = () =>
  new THREE.ShaderMaterial({
    ...IN_RIVER,
    colorWrite: false,
    depthFunc: THREE.AlwaysDepth,
    vertexShader: `void main() {
      gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    }`,
    fragmentShader: 'void main() { gl_FragColor = vec4(0.0); gl_FragDepth = 1.0; }',
  });

/** The river's layers in drawing order, from `order` up to `order + 1`: the sandy shore on the
 * ground, the opening, then water and banks in it. */
export function riverMeshes(
  river: River,
  reach: number,
  order: number,
  hills = false,
): THREE.Mesh[] {
  const banks = river.outline(reach).map((bank): Side => ({ bank, sea: river.seaside(bank) }));
  const color = (hex: number) => new THREE.Color(hex);
  const shore = new MeshBuilder();
  const ground: [number, number] = [0, 0];
  for (const bank of banks) band(shore, bank, SHORE, SEA.sand, ground, color(WATER.shore));
  for (const bank of banks) band(shore, bank, VERGE, SEA.wet, ground, color(WATER.bank));
  const opening = new MeshBuilder();
  surface(opening, river, reach, 0, color(0));
  const water = new MeshBuilder();
  surface(water, river, reach, WATER_Y, color(WATER.deep));
  const level: [number, number] = [WATER_Y, WATER_Y];
  for (const bank of banks) {
    band(water, bank, [0, MID], SEA.mid, level, color(WATER.mid));
    rounds(water, bank, SEA.mid[1], WATER_Y, color(WATER.mid));
  }
  for (const bank of banks) {
    band(water, bank, [0, SHALLOW], SEA.shallow, level, color(WATER.shallow));
    rounds(water, bank, SEA.shallow[1], WATER_Y, color(WATER.shallow));
  }
  for (const bank of banks) band(water, bank, [5, 6], SEA.surf, level, color(WATER.surf));
  const wall = color(WATER.shore).multiplyScalar(0.86);
  for (const bank of banks) band(water, bank, [0, BANK_RUN], SEA.run, [0, WATER_Y], wall);
  const flat = { vertexColors: true, depthWrite: false };
  const mark = new THREE.MeshBasicMaterial({
    colorWrite: false,
    depthWrite: false,
    ...only,
    stencilFunc: THREE.AlwaysStencilFunc,
    stencilZPass: THREE.ReplaceStencilOp,
  });
  // The opening was tested against the hills; what is in it lies below them.
  const wet = new THREE.MeshLambertMaterial({ ...flat, ...IN_RIVER, depthTest: false });
  const open = opening.geometry();
  return [
    new THREE.Mesh(shore.geometry(), new THREE.MeshLambertMaterial(flat)),
    new THREE.Mesh(open, mark),
    ...(hills ? [new THREE.Mesh(open, deepest())] : []),
    new THREE.Mesh(water.geometry(), wet),
  ].map((mesh, i) => {
    mesh.receiveShadow = true;
    mesh.frustumCulled = false;
    mesh.renderOrder = order + i * 0.1;
    mesh.userData = LEVEL;
    return mesh;
  });
}
