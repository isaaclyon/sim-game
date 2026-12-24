// Rendered segments approximate bends. Use their direction and offset to make space
// for the sim's striped crossing, never to decide where a crossing is allowed.
import { StripKind } from './protocol-designs.ts';
import { oneWay } from './road-arrows.ts';
import { lookOf } from './road-designs.ts';

export const STRIPES = 3.6;

/** Which end of a crossing over lanes that all go one way faces traffic, in its local
 * coordinates; 0 where they come from both. `half` is its half width. */
export function approach(
  segments: Float32Array,
  x: number,
  y: number,
  heading: number,
  half: number,
) {
  let best = Infinity,
    way = 0;
  for (let i = 0; i < segments.length; i += 5) {
    const ax = segments[i],
      ay = segments[i + 1];
    const dx = segments[i + 2] - ax,
      dy = segments[i + 3] - ay;
    const t = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)));
    const d = (x - ax - dx * t) ** 2 + (y - ay - dy * t) ** 2;
    if (d < best) {
      best = d;
      way =
        oneWay(segments[i + 4]) ||
        lanesUnder(segments[i + 4], (dy * (x - ax) - dx * (y - ay)) / Math.hypot(dx, dy), half);
      if (way && dx * Math.cos(heading) + dy * Math.sin(heading) < 0) way = -way;
    }
  }
  return way;
}

/** 1 if all lanes within `half` of `right` metres right of a road's middle go along it, -1 if all
 * come back, else 0. */
function lanesUnder(cls: number, right: number, half: number): number {
  const under = (lookOf(cls)?.strips ?? []).filter(
    (s) => s.kind <= StripKind.Bike && Math.abs((s.left + s.right) / 2 + right) < half,
  );
  if (!under.length || under.some((s) => s.back !== under[0].back)) return 0;
  return under[0].back ? -1 : 1;
}

/** Tree canopies and roadside furniture must leave both buttons clear too. */
export function nearCrosswalk(sites: Float32Array, x: number, y: number) {
  for (let i = 0; i < sites.length; i += 6) {
    if (Math.hypot(x - sites[i], y - sites[i + 1]) < sites[i + 3] + 2) return true;
  }
  return false;
}

/** Missing intervals along a divider of a road `road` metres wide from its middle. Cut both pieces
 * where a crossing spans a bend. Each stage of a crossing is a site of its own beside the middle. */
export function openings(
  sites: Float32Array,
  ax: number,
  ay: number,
  ux: number,
  uy: number,
  length: number,
  road = 0,
) {
  const gaps: number[][] = [];
  for (let i = 0; i < sites.length; i += 6) {
    const dx = sites[i] - ax,
      dy = sites[i + 1] - ay;
    if (Math.abs(dx * uy - dy * ux) > 1 + Math.max(road - sites[i + 3], 0)) continue;
    const at = dx * ux + dy * uy;
    if (at < -3 || at > length + 3) continue;
    const half =
      STRIPES / 2 +
      0.25 +
      sites[i + 3] * Math.abs(ux * Math.sin(sites[i + 2]) - uy * Math.cos(sites[i + 2]));
    gaps.push([at - half, at + half]);
  }
  return gaps.sort(([a], [b]) => a - b);
}
