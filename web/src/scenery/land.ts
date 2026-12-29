// Decorative land around and under the city: ground patches, woods and fields, placed from the
// map extent alone; it never affects the sim (issue #27). On a flat map so are a river and a lake;
// on a river map the sim owns the river (ADR 0074) and it takes their place.
import type { Pt } from '../building-kit/polygon.ts';
import { type Biome, biomeOf } from './biome.ts';
import { type Field, fieldIndex, placeFields } from './fields.ts';
import { fbm } from './noise.ts';
import type { River } from './river.ts';

export type Patch = 'grass' | 'grassLight' | 'grassDark' | 'meadow' | 'dirt' | 'woodsFloor';
/** Half the width of a flat map's drawn river. */
export const RIVER_HALF = 19;

export class Land {
  readonly extent: [number, number, number, number];
  readonly fields: Field[];
  readonly inField: (x: number, y: number) => boolean;
  /** The sim's river, or null on a flat map. */
  readonly river: River | null;
  readonly biome: Biome;
  private readonly lakeCentre: Pt;
  private readonly lakeRadius: number;

  /** `extent` is `[x0, y0, x1, y1]` in sim metres, including any margin around the map. */
  constructor(
    extent: [number, number, number, number],
    river: River | null = null,
    biome: Biome = biomeOf(),
  ) {
    this.extent = extent;
    this.river = river;
    this.biome = biome;
    const [x0, y0, x1, y1] = extent;
    this.lakeCentre = [x1 - (x1 - x0) * 0.14, y0 + (y1 - y0) * 0.16];
    this.lakeRadius = Math.max(140, Math.min(x1 - x0, y1 - y0) * 0.03);
    this.fields = placeFields(this);
    this.inField = fieldIndex(this.fields);
  }

  /** A flat map's river, its centre line: a meander running across the map's west side. */
  riverX(y: number): number {
    const [x0, , x1] = this.extent;
    return x0 + (x1 - x0) * 0.2 + 70 * Math.sin(y / 260) + 30 * Math.sin(y / 90 + 1);
  }

  lakeR(angle: number): number {
    const r = this.lakeRadius;
    return r + r * 0.14 * Math.sin(angle * 3 + 1) + r * 0.13 * Math.sin(angle * 5 + 2);
  }

  /** The lake's shore pushed out by `d` metres, as a closed ring. */
  lakeRing(d = 0, sides = 64): Pt[] {
    return Array.from({ length: sides }, (_, k) => {
      const a = (k / sides) * Math.PI * 2;
      const r = this.lakeR(a) + d;
      return [this.lakeCentre[0] + Math.cos(a) * r, this.lakeCentre[1] + Math.sin(a) * r];
    });
  }

  /** Metres from the river's bank; negative in the river. */
  riverDistance(x: number, y: number): number {
    return this.river ? this.river.distance(x, y) : Math.abs(x - this.riverX(y)) - RIVER_HALF;
  }

  /** Metres from the nearest shore; negative in the water. */
  waterDistance(x: number, y: number): number {
    const river = this.riverDistance(x, y);
    if (this.river) return river;
    const [dx, dy] = [x - this.lakeCentre[0], y - this.lakeCentre[1]];
    const lake = Math.hypot(dx, dy) - this.lakeR(Math.atan2(dy, dx));
    return Math.min(river, lake);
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
