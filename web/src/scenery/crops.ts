// What stands in the fields through the year: sown, green, ripe, cut with bales left about, and ploughed.
// Farms do not all work on the same day. Decoration only.
import * as THREE from 'three';
import { MeshBuilder } from '../building-kit/mesh.ts';
import type { Pt } from '../building-kit/polygon.ts';
import type { BiomeGround } from './biome.ts';
import type { Crop, Field } from './fields.ts';
import { hash2 } from './noise.ts';

type Stage = 'sown' | 'green' | 'ripe' | 'cut' | 'baled' | 'ploughed' | 'grass' | 'hay';
/** From when in the year, 0 to 4, a field is at each stage; the last goes on past new year. */
const YEARS: Record<Crop, [number, Stage][]> = {
  fieldWheat: [
    [0.1, 'green'],
    [1.15, 'ripe'],
    [1.95, 'baled'],
    [2.75, 'ploughed'],
    [3.1, 'sown'],
  ],
  fieldCrop: [
    [0.1, 'sown'],
    [0.5, 'green'],
    [2.05, 'cut'],
    [2.6, 'ploughed'],
  ],
  fieldPlough: [
    [0.45, 'sown'],
    [0.95, 'green'],
    [1.6, 'ripe'],
    [2.1, 'baled'],
    [2.6, 'ploughed'],
  ],
  meadow: [
    [0, 'grass'],
    [1.2, 'hay'],
    [1.6, 'grass'],
  ],
};
/** The last farm is this far behind the first, as a share of a season. */
const BEHIND = 0.45;
const STRAW = new THREE.Color(0xd9bb68);
const HAY = new THREE.Color(0xb9b06a);
/** Bales stand about this far apart, metres. */
const APART = 23;

const luck = ([[x, y]]: Field['corners']) => hash2(Math.round(x) + 9, Math.round(y));

/** How far along a field is at `year`, 0 to 4 from the start of spring. */
export function stageOf({ crop, corners }: Pick<Field, 'crop' | 'corners'>, year: number): Stage {
  const at = year - luck(corners) * BEHIND;
  const stages = YEARS[crop];
  return (stages.filter(([from]) => from <= at).at(-1) ?? stages[stages.length - 1])[1];
}

/** The colour of a field at `stage`, and how much darker every other row of it is. */
export function cropLook(stage: Stage, ground: BiomeGround): [THREE.Color, number] {
  const [plough, green, ripe, meadow] = [
    ground.fieldPlough,
    ground.fieldCrop,
    ground.fieldWheat,
    ground.meadow,
  ].map((c) => new THREE.Color(c));
  switch (stage) {
    case 'sown':
      return [plough.lerp(green, 0.4), 0.9];
    case 'green':
      return [green, 0.94];
    case 'ripe':
      return [ripe, 0.95];
    case 'ploughed':
      return [plough, 0.86];
    case 'grass':
    case 'hay':
      return [meadow, 0.95];
    default:
      // Stubble: dry, with the soil showing between.
      return [ripe.lerp(plough, 0.42), 0.87];
  }
}

/** Bales in the fields where they lie at `year`. */
export function balesGeometry(fields: Field[], year: number): THREE.BufferGeometry {
  const mb = new MeshBuilder();
  for (const f of fields) {
    const stage = stageOf(f, year);
    if (stage !== 'baled' && stage !== 'hay') continue;
    const [a, b, , d] = f.corners;
    const [w, l] = [Math.hypot(b[0] - a[0], b[1] - a[1]), Math.hypot(d[0] - a[0], d[1] - a[1])];
    const [cols, rows] = [Math.floor(w / APART), Math.floor(l / APART)];
    for (let i = 0; i < cols; i++)
      for (let k = 0; k < rows; k++) {
        const r = hash2(Math.round(a[0]) + i * 31, Math.round(a[1]) + k * 17);
        if (r > 0.62) continue;
        const [u, v] = [(i + 0.3 + r * 0.6) / cols, (k + 0.5) / rows];
        const at: Pt = [
          a[0] + (b[0] - a[0]) * u + (d[0] - a[0]) * v,
          a[1] + (b[1] - a[1]) * u + (d[1] - a[1]) * v,
        ];
        mb.cylinder(at, 0, 1.15, 1.6, 8, stage === 'hay' ? HAY : STRAW);
      }
  }
  return mb.geometry();
}
