// Biome palettes and foliage rules derived from a map's Climate (ADR 0102).
// Temperate (warmth 50, lushness 60, forest 45) reproduces the exact classic palette.
import type { Region } from '../building-kit/parts.ts';
import { GROUND, TREES } from '../palette.ts';
import { type Climate, TEMPERATE } from '../protocol-land.ts';

export interface BiomeGround {
  grass: number;
  grassLight: number;
  grassDark: number;
  meadow: number;
  dirt: number;
  woodsFloor: number;
  fieldWheat: number;
  fieldCrop: number;
  fieldPlough: number;
  cliff: number;
  cliffDark: number;
  /** Damp ground low between hills. */
  valley: number;
  snow: number;
}

export interface Biome {
  climate: Climate;
  /** Hot and arid (“Warm” or “Hot” and “Arid” on the sliders): cacti stand in for all trees. */
  desert: boolean;
  ground: BiomeGround;
  canopy: [number, number, number];
  conifer: number;
  /** Fraction of wild trees that are conifers (0..1). */
  coniferShare: number;
  /** `fbm` threshold above which wild woods grow. */
  woodsThreshold: number;
  /** Chance of a scattered meadow tree per 45 m cell. */
  scatterChance: number;
  /** `fbm` threshold above which crop fields appear (>1 disables fields). */
  fieldThreshold: number;
  /** Elevation in metres where snow begins, or null on warm maps. */
  snowLine: number | null;
  /** Bare rock (ADR 0107): the slope it begins at, the snow line as the shaders want it, and how strongly
   * its layers show. */
  rock: { from: number; snow: number; layers: number };
  /** What high ground is made of: red rock under desert tables, or null where grass covers it. */
  table: number | null;
}

/** Which climate's buildings join the ordinary ones: where cacti grow, or where tops have snow. */
export function regionOf(climate: Climate): Region {
  const { desert, snowLine } = biomeOf(climate);
  return desert ? 'desert' : snowLine === null ? 'temperate' : 'alpine';
}

function mixHex(a: number, b: number, t: number): number {
  const k = Math.max(0, Math.min(1, t));
  const ar = (a >> 16) & 255;
  const ag = (a >> 8) & 255;
  const ab = a & 255;
  const br = (b >> 16) & 255;
  const bg = (b >> 8) & 255;
  const bb = b & 255;
  return (
    (Math.round(ar + (br - ar) * k) << 16) |
    (Math.round(ag + (bg - ag) * k) << 8) |
    Math.round(ab + (bb - ab) * k)
  );
}

const ARID_WARM = {
  grass: 0xdcc592,
  grassLight: 0xe6d3a6,
  grassDark: 0xcbb27f,
  meadow: 0xd7b97e,
  dirt: 0xc49566,
  woodsFloor: 0xbda375,
  fieldWheat: 0xd9be7a,
  fieldCrop: 0xb8a86b,
  fieldPlough: 0xb88c68,
  cliff: 0xb98660,
  cliffDark: 0x94624a,
  valley: 0xc3bd7c,
  canopy: [0x8b9b56, 0x9aa65e, 0x75884a] as [number, number, number],
  conifer: 0x627a4d,
};

const ARID_COLD = {
  grass: 0xb8bfa8,
  grassLight: 0xc9cfc0,
  grassDark: 0x9ea894,
  meadow: 0xbfb999,
  dirt: 0x9a9384,
  woodsFloor: 0x839079,
  fieldWheat: 0xc8bb82,
  fieldCrop: 0x98ab78,
  fieldPlough: 0x9a8976,
  cliff: 0x8d9296,
  cliffDark: 0x6e757c,
  valley: 0x9fb087,
  canopy: [0x6d8764, 0x7d9570, 0x5a7356] as [number, number, number],
  conifer: 0x456654,
};

const LUSH_COLD = {
  grass: 0x84a178,
  grassLight: 0x96b088,
  grassDark: 0x708e68,
  meadow: 0xa2b380,
  dirt: 0x8f7e66,
  woodsFloor: 0x678260,
  fieldWheat: 0xccb878,
  fieldCrop: 0x88a86b,
  fieldPlough: 0x9a846b,
  cliff: 0x898f91,
  cliffDark: 0x6a7178,
  valley: 0x76a067,
  canopy: [0x588656, 0x6a9660, 0x47734d] as [number, number, number],
  conifer: 0x3b634d,
};

const LUSH_WARM = {
  grass: 0x8eb868,
  grassLight: 0xa2c976,
  grassDark: 0x76a156,
  meadow: 0xb4c46e,
  dirt: 0xb58d64,
  woodsFloor: 0x6c9252,
  fieldWheat: 0xdcc372,
  fieldCrop: 0x92bc5e,
  fieldPlough: 0xad8862,
  cliff: 0xa69f84,
  cliffDark: 0x89836c,
  valley: 0x7fb858,
  canopy: [0x5d9646, 0x72ab52, 0x49823f] as [number, number, number],
  conifer: 0x457848,
};

const BASE_CLIFF = 0xaeac98;
const BASE_CLIFF_DARK = 0x928f7f;
const BASE_VALLEY = 0x9cc070;
const SNOW = 0xeef3f6;

export function biomeOf(climate: Climate = TEMPERATE): Biome {
  const warmth = Math.max(0, Math.min(100, climate.warmth));
  const lushness = Math.max(0, Math.min(100, climate.lushness));
  const forest = Math.max(0, Math.min(100, climate.forest));

  // Blend weights away from temperate (50, 60): 0 at temperate so classic maps stay exact.
  const dry = Math.max(0, (60 - lushness) / 60);
  const wet = Math.max(0, (lushness - 60) / 40);
  const cold = Math.max(0, (50 - warmth) / 50);
  const hot = Math.max(0, (warmth - 50) / 50);
  const wRatio = warmth / 100;

  const tint = (base: number, k: keyof typeof ARID_WARM) => {
    let c = base;
    if (dry > 0) {
      const target = mixHex(ARID_COLD[k] as number, ARID_WARM[k] as number, wRatio);
      c = mixHex(c, target, dry);
    }
    if (wet > 0) {
      const target = mixHex(LUSH_COLD[k] as number, LUSH_WARM[k] as number, wRatio);
      c = mixHex(c, target, wet * 0.85);
    }
    if (cold > 0) {
      const target = mixHex(ARID_COLD[k] as number, LUSH_COLD[k] as number, lushness / 100);
      c = mixHex(c, target, cold * 0.75);
    }
    if (hot > 0) {
      const target = mixHex(ARID_WARM[k] as number, LUSH_WARM[k] as number, lushness / 100);
      c = mixHex(c, target, hot * 0.55);
    }
    return c;
  };

  const ground: BiomeGround = {
    grass: tint(GROUND.grass, 'grass'),
    grassLight: tint(GROUND.grassLight, 'grassLight'),
    grassDark: tint(GROUND.grassDark, 'grassDark'),
    meadow: tint(GROUND.meadow, 'meadow'),
    dirt: tint(GROUND.dirt, 'dirt'),
    woodsFloor: tint(GROUND.woodsFloor, 'woodsFloor'),
    fieldWheat: tint(GROUND.fieldWheat, 'fieldWheat'),
    fieldCrop: tint(GROUND.fieldCrop, 'fieldCrop'),
    fieldPlough: tint(GROUND.fieldPlough, 'fieldPlough'),
    cliff: tint(BASE_CLIFF, 'cliff'),
    cliffDark: tint(BASE_CLIFF_DARK, 'cliffDark'),
    valley: tint(BASE_VALLEY, 'valley'),
    snow: SNOW,
  };

  const canopy = [0, 1, 2].map((i) => {
    let c = TREES.canopy[i];
    if (dry > 0) c = mixHex(c, mixHex(ARID_COLD.canopy[i], ARID_WARM.canopy[i], wRatio), dry);
    if (wet > 0) c = mixHex(c, mixHex(LUSH_COLD.canopy[i], LUSH_WARM.canopy[i], wRatio), wet * 0.8);
    if (cold > 0)
      c = mixHex(c, mixHex(ARID_COLD.canopy[i], LUSH_COLD.canopy[i], lushness / 100), cold * 0.7);
    if (hot > 0)
      c = mixHex(c, mixHex(ARID_WARM.canopy[i], LUSH_WARM.canopy[i], lushness / 100), hot * 0.45);
    return c;
  }) as [number, number, number];

  const conifer = tint(TREES.conifer, 'conifer');
  const coniferShare =
    warmth <= 50 ? 0.3 + ((50 - warmth) / 50) * 0.55 : 0.3 - ((warmth - 50) / 50) * 0.22;

  // Forest threshold: 0 -> no woods (>1), 45 -> 0.68 (classic), 100 -> 0.36 (dense).
  const woodsThreshold =
    forest <= 0
      ? 1.1
      : forest <= 45
        ? 0.92 - (forest / 45) * 0.24
        : 0.68 - ((forest - 45) / 55) * 0.32;
  const desert = warmth > 62 && lushness < 22;
  // Cacti stand apart over open ground, rather than in woods.
  const cacti = forest <= 0 ? 0 : 0.5 + (forest / 100) * 0.5;
  const scatter =
    forest <= 0 ? 0 : forest <= 45 ? (forest / 45) * 0.14 : 0.14 + ((forest - 45) / 55) * 0.28;
  const fieldThreshold = lushness < 22 ? 1.1 : 0.55 + Math.max(0, (60 - lushness) / 60) * 0.22;

  // Snow caps on cold maps (warmth < 42): lower snowline on colder maps.
  const snowLine = warmth >= 42 ? null : 70 + (warmth / 42) * 70;

  return {
    climate: { warmth, lushness, forest },
    desert,
    ground,
    canopy,
    conifer,
    coniferShare,
    woodsThreshold,
    scatterChance: desert ? cacti : scatter,
    fieldThreshold,
    snowLine,
    rock: {
      // Grass holds on longer where nothing is dry or frozen.
      from: desert ? 0.24 : snowLine === null ? 0.5 : 0.27,
      snow: snowLine ?? 1e6,
      layers: desert ? 0.3 : 0.12,
    },
    table: desert ? 0xc58a5e : null,
  };
}
