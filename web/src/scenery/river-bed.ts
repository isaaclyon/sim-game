// Draws the river below the ground (ADR 0074). The ground is one flat layer without depth, so
// the river's outline first marks the pixels where that ground is open; the banks, the water and
// whatever stands under a bridge draw only there. Layers over the ground may keep off the mark.
import * as THREE from 'three';
import { MeshBuilder, type V3 } from '../building-kit/mesh.ts';
import type { Pt } from '../building-kit/polygon.ts';
import { LEVEL } from '../drape.ts';
import { WATER } from '../palette.ts';
import { wildLift } from '../relief.ts';
import type { Bank } from './banks.ts';
import { biomeOf } from './biome.ts';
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

/** And where the shore is rock (ADR 0107), under the cliffs of `crags.ts`. */
const ROCK: Record<keyof typeof SEA, readonly [number, number]> = {
  ...SEA,
  sand: [-10, -5],
  wet: [-5, 0],
  run: [0, 4],
  surf: [5, 11],
};

/** How far the sand reaches inland at a point of the shore, and how far out the bank runs down to the
 * water, metres. */
export function shoreShape(river: River, x: number, y: number): { sand: number; run: number } {
  const [sea, rock] = river.shoreAt(x, y);
  const mix = (inland: number, coast: 'sand' | 'run', k: 0 | 1) =>
    inland + (SEA[coast][k] + (ROCK[coast][k] - SEA[coast][k]) * rock - inland) * sea;
  return { sand: -mix(SHORE[0], 'sand', 0), run: mix(BANK_RUN, 'run', 1) };
}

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
/** A bank, how much of the sea's shore each point of it is, and of what. */
interface Side {
  bank: Bank;
  sea: number[];
  /** How much of it is rock. */
  rock: number[];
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

/** The strip along a bank, `river` or by the sea `coast` metres from it into the water, at heights `y0` and
 * `y1`, or on the land. Stretches of rock may have a colour of their own. */
function band(
  mb: MeshBuilder,
  { bank, sea, rock }: Side,
  river: Across,
  coast: keyof typeof SEA,
  heights: [number, number] | null,
  color: THREE.Color,
  rocky = color,
) {
  const at = (k: 0 | 1) => {
    const by = (i: number) => {
      const shore = SEA[coast][k] + (ROCK[coast][k] - SEA[coast][k]) * rock[i];
      return river[k] + (shore - river[k]) * sea[i];
    };
    return inward(bank, by, sea).map(([x, y]): V3 => [x, heights ? heights[k] : wildLift(x, y), y]);
  };
  const [a, b] = [at(0), at(1)];
  for (let i = 0; i + 1 < bank.length; i++)
    mb.quad(a[i], a[i + 1], b[i + 1], b[i], rock[i] + rock[i + 1] > 1 ? rocky : color, [0, 1, 0]);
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

/** The whole river at height `y`, on the map and past it. */
function surface(mb: MeshBuilder, river: River, y: number, color: THREE.Color) {
  for (const { outer, islands } of river.waters()) mb.poly(outer, y, color, islands);
  for (const sea of river.seasBeyond()) mb.poly(sea, y, color);
  for (const [low, high] of river.arms())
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

/** For what lies below the ground in the river's opening. The opening was tested against the hills. */
export const wetMaterial = () =>
  new THREE.MeshLambertMaterial({
    userData: { season: 'bare' },
    vertexColors: true,
    depthWrite: false,
    ...IN_RIVER,
    depthTest: false,
  });

/** The river's layers in drawing order, from `order` up to `order + 1`: the sandy shore on the
 * ground, the opening, then water and banks in it. */
export function riverMeshes(
  river: River,
  order: number,
  hills = false,
  { cliff, cliffDark } = biomeOf().ground,
): THREE.Mesh[] {
  const banks = river.outline().map(
    (bank): Side => ({
      bank,
      sea: river.seaside(bank),
      rock: bank.map((p) => river.rock(p)),
    }),
  );
  const color = (hex: number) => new THREE.Color(hex);
  const shore = new MeshBuilder();
  // On steep coasts sand laid flat would go under the land behind it, a bite here and a bite there.
  for (const bank of banks)
    band(shore, bank, SHORE, 'sand', null, color(WATER.shore), color(cliff));
  for (const bank of banks)
    band(shore, bank, VERGE, 'wet', null, color(WATER.bank), color(cliffDark));
  const opening = new MeshBuilder();
  surface(opening, river, 0, color(0));
  const water = new MeshBuilder();
  surface(water, river, WATER_Y, color(WATER.deep));
  const level: [number, number] = [WATER_Y, WATER_Y];
  for (const bank of banks) {
    band(water, bank, [0, MID], 'mid', level, color(WATER.mid));
    rounds(water, bank, SEA.mid[1], WATER_Y, color(WATER.mid));
  }
  for (const bank of banks) {
    band(water, bank, [0, SHALLOW], 'shallow', level, color(WATER.shallow));
    rounds(water, bank, SEA.shallow[1], WATER_Y, color(WATER.shallow));
  }
  for (const bank of banks) band(water, bank, [5, 6], 'surf', level, color(WATER.surf));
  const wall = color(WATER.shore).multiplyScalar(0.86);
  for (const bank of banks)
    band(water, bank, [0, BANK_RUN], 'run', [0, WATER_Y], wall, color(cliffDark));
  const flat = { vertexColors: true, depthWrite: false };
  const mark = new THREE.MeshBasicMaterial({
    colorWrite: false,
    depthWrite: false,
    ...only,
    stencilFunc: THREE.AlwaysStencilFunc,
    stencilZPass: THREE.ReplaceStencilOp,
  });
  const open = opening.geometry();
  return [
    new THREE.Mesh(shore.geometry(), new THREE.MeshLambertMaterial(flat)),
    new THREE.Mesh(open, mark),
    ...(hills ? [new THREE.Mesh(open, deepest())] : []),
    new THREE.Mesh(water.geometry(), wetMaterial()),
  ].map((mesh, i) => {
    mesh.receiveShadow = true;
    mesh.frustumCulled = false;
    mesh.renderOrder = order + i * 0.1;
    mesh.userData = LEVEL;
    return mesh;
  });
}
