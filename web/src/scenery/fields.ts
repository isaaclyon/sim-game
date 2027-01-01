// Farmland: patchworks of fields that share their edges, each farm turned its own way, on gentle
// open ground below the snow. Decoration only.
import type { Pt } from '../building-kit/polygon.ts';
import { hilly, liftAt } from '../relief.ts';
import type { Land } from './land.ts';
import { fbm, rng } from './noise.ts';

export type Crop = 'fieldWheat' | 'fieldCrop' | 'fieldPlough' | 'meadow';

export interface Field {
  /** Corners in order; strips run parallel to the first edge. */
  corners: [Pt, Pt, Pt, Pt];
  crop: Crop;
  /** The part of it that must stay clear for the field to stay; all of it if absent. */
  core?: [Pt, Pt, Pt, Pt];
  /** Points along the far edge where a hedgerow grows, or empty. */
  hedge: Pt[];
}

/** One place for a farm per square this wide, metres. */
const FARM_STEP = 560;
/** A field wider than this is split, metres. */
const FIELD = 150;
/** The track between two fields. */
const TRACK = 6;
/** Fewer fields than this look like litter, not a farm. */
const FEWEST = 3;
/** Nobody ploughs steeper ground than this, metres up per metre. */
const STEEPEST = 0.07;
const SLOPE_REACH = 12;
/** Fields end this far under the snow line, metres. */
const BELOW_SNOW = 3;

/** Points spread over a field, its corners included: what it must be clear of is checked there. */
export function samples({ corners: [a, b, , d] }: Pick<Field, 'corners'>): Pt[] {
  const steps = [0, 1 / 3, 2 / 3, 1];
  return steps.flatMap((u) =>
    steps.map(
      (v): Pt => [
        a[0] + (b[0] - a[0]) * u + (d[0] - a[0]) * v,
        a[1] + (b[1] - a[1]) * u + (d[1] - a[1]) * v,
      ],
    ),
  );
}

/** Whether crops could grow at a point, as far as the lie of the land goes. */
export function arable(x: number, y: number, snowLine: number | null): boolean {
  if (!hilly()) return true;
  if (snowLine !== null && liftAt(x, y) > snowLine - BELOW_SNOW) return false;
  const r = SLOPE_REACH;
  const [dx, dy] = [liftAt(x + r, y) - liftAt(x - r, y), liftAt(x, y + r) - liftAt(x, y - r)];
  return Math.hypot(dx, dy) / (2 * r) <= STEEPEST;
}

/** A rectangle in a farm's own axes: `[x, y, width, depth]`. */
type Box = [number, number, number, number];

/** Cuts a farm into fields, always across the longer side. */
function split([x, y, w, d]: Box, random: () => number): Box[] {
  if (Math.max(w, d) <= FIELD) return [[x, y, w, d]];
  const at = 0.38 + random() * 0.24;
  const halves: Box[] =
    w > d
      ? [
          [x, y, w * at - TRACK / 2, d],
          [x + w * at + TRACK / 2, y, w * (1 - at) - TRACK / 2, d],
        ]
      : [
          [x, y, w, d * at - TRACK / 2],
          [x, y + d * at + TRACK / 2, w, d * (1 - at) - TRACK / 2],
        ];
  return halves.flatMap((half) => split(half, random));
}

export function cropOf(t: number): Crop {
  return t < 0.35 ? 'fieldWheat' : t < 0.65 ? 'fieldCrop' : t < 0.85 ? 'fieldPlough' : 'meadow';
}

/** Farms where a farmland noise field is high, off water, woods, slopes and snow, and off a map whose
 * farms the sim knows (ADR 0113). */
export function placeFields(land: Land): Field[] {
  const [x0, y0, x1, y1] = land.extent;
  const { fieldThreshold, snowLine } = land.biome;
  const clear = ([x, y]: Pt) =>
    x > x0 &&
    x < x1 &&
    y > y0 &&
    y < y1 &&
    !land.past.owns(x, y) &&
    arable(x, y, snowLine) &&
    !land.woods(x, y) &&
    land.waterDistance(x, y) > 30 &&
    land.streams.distance(x, y) > 14;
  const random = rng(77);
  const out: Field[] = [];
  for (let gy = y0 + FARM_STEP / 2; gy < y1; gy += FARM_STEP)
    for (let gx = x0 + FARM_STEP / 2; gx < x1; gx += FARM_STEP) {
      const [cx, cy] = [gx + (random() - 0.5) * 130, gy + (random() - 0.5) * 130];
      if (fbm(cx / 900 + 21, cy / 900 - 13, 12) < fieldThreshold) continue;
      // Neighbours lie nearly the same way, as along one valley.
      const turn = fbm(cx / 3000 - 8, cy / 3000 + 5, 23) * Math.PI * 2;
      const [cos, sin] = [Math.cos(turn), Math.sin(turn)];
      const at = (x: number, y: number): Pt => [cx + x * cos - y * sin, cy + x * sin + y * cos];
      const [w, d] = [270 + random() * 150, 210 + random() * 130];
      const boxes = split([-w / 2, -d / 2, w, d], random);
      const farm: Field[] = [];
      for (const [x, y, fw, fd] of boxes) {
        const ring: [Pt, Pt, Pt, Pt] = [at(x, y), at(x + fw, y), at(x + fw, y + fd), at(x, y + fd)];
        // Rows run the long way, as a plough would.
        const corners: Field['corners'] = fw >= fd ? ring : [ring[1], ring[2], ring[3], ring[0]];
        const crop = cropOf(random());
        const hedged = random() < 0.4;
        if (!samples({ corners }).every(clear)) continue;
        farm.push({ corners, crop, hedge: hedged ? hedgerow(corners[3], corners[2], random) : [] });
      }
      if (farm.length >= FEWEST && farm.length * 2 >= boxes.length) out.push(...farm);
    }
  return out;
}

/** Bushes along the track from `a` to `b`, with a gap here and there. */
function hedgerow(a: Pt, b: Pt, random: () => number): Pt[] {
  const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
  const [ux, uy] = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
  const out: Pt[] = [];
  // The far edge has the field on its right, so the track is to its left.
  for (let s = 4; s < l; s += 9)
    if (random() < 0.75)
      out.push([a[0] + ux * s - (uy * TRACK) / 2, a[1] + uy * s + (ux * TRACK) / 2]);
  return out;
}

const BUCKET = 160;

/** Answers whether a point is in one of `fields`. */
export function fieldIndex(fields: Field[]): (x: number, y: number) => boolean {
  const buckets = new Map<string, Field[]>();
  for (const f of fields) {
    const [xs, ys] = [f.corners.map((p) => p[0]), f.corners.map((p) => p[1])];
    const [i1, k1] = [Math.max(...xs), Math.max(...ys)].map((v) => Math.floor(v / BUCKET));
    for (let i = Math.floor(Math.min(...xs) / BUCKET); i <= i1; i++)
      for (let k = Math.floor(Math.min(...ys) / BUCKET); k <= k1; k++) {
        const list = buckets.get(`${i},${k}`);
        if (list) list.push(f);
        else buckets.set(`${i},${k}`, [f]);
      }
  }
  const holds = ({ corners }: Field, x: number, y: number) =>
    corners.every((a, i) => {
      const b = corners[(i + 1) % 4];
      return (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]) >= 0;
    });
  return (x, y) =>
    !!buckets
      .get(`${Math.floor(x / BUCKET)},${Math.floor(y / BUCKET)}`)
      ?.some((f) => holds(f, x, y));
}
