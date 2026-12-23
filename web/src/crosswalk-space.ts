// Rendered segments approximate bends. Use their direction and offset to make space
// for the sim's striped crossing, never to decide where a crossing is allowed.
import { oneWay } from './road-arrows.ts';

export const STRIPES = 3.6;

/** Which end of a one-way road faces traffic, in the crossing's local coordinates. */
export function approach(segments: Float32Array, x: number, y: number, heading: number) {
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
      way = oneWay(segments[i + 4]);
      if (way && dx * Math.cos(heading) + dy * Math.sin(heading) < 0) way = -way;
    }
  }
  return way;
}

/** Tree canopies and roadside furniture must leave both buttons clear too. */
export function nearCrosswalk(sites: Float32Array, x: number, y: number) {
  for (let i = 0; i < sites.length; i += 6) {
    if (Math.hypot(x - sites[i], y - sites[i + 1]) < sites[i + 3] + 2) return true;
  }
  return false;
}

/** Missing intervals along a divider. Cut both pieces where a crossing spans a bend. */
export function openings(
  sites: Float32Array,
  ax: number,
  ay: number,
  ux: number,
  uy: number,
  length: number,
) {
  const gaps: number[][] = [];
  for (let i = 0; i < sites.length; i += 6) {
    const dx = sites[i] - ax,
      dy = sites[i + 1] - ay;
    if (Math.abs(dx * uy - dy * ux) > 1) continue;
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
