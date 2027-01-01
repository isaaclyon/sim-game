// Where the driveways, garage doors and garage aprons of buildings go, and the cars on them
// (ADR 0097). Paving stops at the edge of the lot, where the sidewalk starts, however near the
// road the building stands. All of it is measured along the front wall, clear of its door.
import { garageEnd } from './building-kit/houses.ts';
import type { Edge, Pt } from './building-kit/polygon.ts';
import { reach } from './lot-scenery/placement.ts';
import { Zone } from './protocol.ts';

/** Paving `width` wide, centred `s` metres along the front wall, out to `depth`. */
export interface Paving {
  s: number;
  width: number;
  depth: number;
}

export interface Driveway extends Paving {
  /** Width of the garage door it leads to; 0 = it lies beside the house. */
  door: number;
}

/** Paving starts this far from the wall and ends this far inside the lot, metres. */
export const WALL_GAP = 0.1;
const EDGE_GAP = 0.05;
/** Paving shorter than this is not drawn. */
const SHORTEST = 0.5;
/** Clear ground a parked car keeps at each end, metres. */
const CAR_GAP = 0.3;
const DRIVE_WIDTH = 2.8;

/** The front wall `width` wide around `(x, y)`, facing `(fx, fy)`, as an edge of its building. */
export function frontWall(x: number, y: number, fx: number, fy: number, width: number): Edge {
  const u: Pt = [-fy, fx];
  return { a: [x - (u[0] * width) / 2, y - (u[1] * width) / 2], L: width, u, n: [fx, fy] };
}

/** How far out from the wall a strip can go before any part of it leaves the lot. */
function depthOf(lot: Pt[], wall: Edge, s: number, width: number) {
  // A corner of the lot can lie between the sides of the strip, so sample across it.
  let depth = Infinity;
  for (let k = 0; k <= 8; k++)
    depth = Math.min(depth, reach(lot, wall, s + width * (k / 8 - 0.5), WALL_GAP));
  return depth - EDGE_GAP;
}

/** A house's driveway, to a garage door at one end of its front or past its side. */
export function driveway(lot: Pt[], wall: Edge): Driveway | null {
  const end = garageEnd(wall.L);
  const beside = end < DRIVE_WIDTH - 0.3;
  const width = beside ? DRIVE_WIDTH : Math.min(DRIVE_WIDTH, end - 0.2);
  const s = beside ? -width / 2 - 0.1 : end - width / 2;
  const depth = depthOf(lot, wall, s, width);
  if (depth - WALL_GAP < SHORTEST) return null;
  return { s, width, depth, door: beside ? 0 : width - 0.4 };
}

/** The garage door of flats and townhouses: `s` along the front and its width. Null if the
 * front has no room for one beside the stoop or the shops. */
export function portal(zone: number, wall: Edge): { s: number; width: number } | null {
  if (zone === Zone.ResidentialHigh || zone === Zone.WalkUp)
    return { s: wall.L / 2, width: Math.min(Math.max(wall.L * 0.48, 3.2), 5.6) };
  if (zone !== Zone.Townhouse && zone !== Zone.Mixed) return null;
  // Their own doors are at or past the middle, or at the far end.
  const width = Math.min(wall.L * 0.45 - 0.6, zone === Zone.Mixed ? 5 : 3);
  return width < 2 ? null : { s: 0.6 + width / 2, width };
}

/** The short apron before such a door. */
export function apron(lot: Pt[], wall: Edge, door: { s: number; width: number }): Paving | null {
  const width = door.width + 0.8;
  const depth = Math.min(depthOf(lot, wall, door.s, width), 3.7);
  return depth - WALL_GAP >= SHORTEST ? { s: door.s, width, depth } : null;
}

/** How far out from the wall each car stands, one behind the other from the garage door. Those
 * that would stick out over the sidewalk are left out; they are in the garage. */
export function carsOn(drive: Paving, lengths: number[]): number[] {
  const out: number[] = [];
  let from = WALL_GAP + CAR_GAP;
  for (const length of lengths) {
    if (from + length + CAR_GAP > drive.depth) break;
    out.push(from + length / 2);
    from += length + CAR_GAP;
  }
  return out;
}
