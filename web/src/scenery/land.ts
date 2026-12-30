// Decorative land around and under the city: ground patches, woods and fields, placed from the
// map extent alone; it never affects the sim (issue #27).
import { type Biome, biomeOf } from './biome.ts';
import { type Field, fieldIndex, placeFields } from './fields.ts';
import { fbm } from './noise.ts';
import type { River } from './river.ts';

export type Patch = 'grass' | 'grassLight' | 'grassDark' | 'meadow' | 'dirt' | 'woodsFloor';

/** Woods stand in clumps from about this far inside the countryside's border, metres. */
const CLUMPS = 700;

export class Land {
  readonly extent: [number, number, number, number];
  readonly fields: Field[];
  readonly inField: (x: number, y: number) => boolean;
  /** The sim's river, or null where there is no water. */
  readonly river: River | null;
  readonly biome: Biome;

  /** `extent` is `[x0, y0, x1, y1]` in sim metres, including any margin around the map. */
  constructor(
    extent: [number, number, number, number],
    river: River | null = null,
    biome: Biome = biomeOf(),
  ) {
    this.extent = extent;
    this.river = river;
    this.biome = biome;
    this.fields = placeFields(this);
    this.inField = fieldIndex(this.fields);
  }

  /** Metres from the nearest shore; negative in the water. */
  waterDistance(x: number, y: number): number {
    return this.river ? this.river.distance(x, y) : Infinity;
  }

  /** Metres outside the countryside, or as a negative number how far inside it. */
  outside(x: number, y: number): number {
    const [x0, y0, x1, y1] = this.extent;
    const [dx, dy] = [Math.max(x0 - x, x - x1), Math.max(y0 - y, y - y1)];
    return dx > 0 && dy > 0 ? Math.hypot(dx, dy) : Math.max(dx, dy);
  }

  /** Metres past where woods stop being drawn tree by tree and stand in clumps, which keeps a
   * ragged way inside the countryside: a straight edge would show from the air. */
  clumped(x: number, y: number): number {
    return this.outside(x, y) + CLUMPS * (0.25 + 1.5 * fbm(x / 620 + 7, y / 620 - 3, 41));
  }

  woods(x: number, y: number): boolean {
    return (
      this.waterDistance(x, y) > 14 && fbm(x / 330 + 11, y / 330 + 4, 9) > this.biome.woodsThreshold
    );
  }

  patch(x: number, y: number): Patch {
    if (this.woods(x, y)) return 'woodsFloor';
    if (fbm(x / 140, y / 140, 5) > 0.79) return 'dirt';
    const v = fbm(x / 380 + 3, y / 380 - 2, 3);
    return v < 0.36 ? 'grassDark' : v < 0.56 ? 'grass' : v < 0.68 ? 'grassLight' : 'meadow';
  }
}
