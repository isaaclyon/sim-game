// Where the driveways and garage aprons of the parking layer go, and the cars on them. They stop
// at the edge of the lot, where the sidewalk starts, however near the road the building stands.
import type { Edge, Pt } from './building-kit/polygon.ts';
import { reach } from './lot-scenery/placement.ts';

/** The middle of a building's front wall, the way it faces and its width, metres. */
export interface FrontWall {
  x: number;
  y: number;
  fx: number;
  fy: number;
  width: number;
}

/** Paving `width` wide, centred `side` metres right of the front's middle, out to `depth`. */
export interface Paving {
  side: number;
  width: number;
  depth: number;
}

/** Paving starts this far from the wall and ends this far inside the lot, metres. */
export const WALL_GAP = 0.1;
const EDGE_GAP = 0.05;
/** Paving shorter than this is not drawn. */
const SHORTEST = 0.5;
/** Clear ground a parked car keeps at each end, metres. */
const CAR_GAP = 0.3;

/** How far out from the wall a strip can go before any part of it leaves the lot. */
function depthOf(lot: Pt[], wall: FrontWall, side: number, width: number) {
  const right: Pt = [wall.fy, -wall.fx];
  const e: Edge = { a: [wall.x, wall.y], L: wall.width, u: right, n: [wall.fx, wall.fy] };
  // A corner of the lot can lie between the sides of the strip, so sample across it.
  let depth = Infinity;
  for (let k = 0; k <= 8; k++)
    depth = Math.min(depth, reach(lot, e, side + width * (k / 8 - 0.5), WALL_GAP));
  return depth - EDGE_GAP;
}

/** A house's driveway: two cars wide if it has the stalls and the lot has the room. */
export function driveway(lot: Pt[], wall: FrontWall, stalls: number): Paving | null {
  const single = { side: Math.min(wall.width * 0.28, 3), width: 2.8 };
  const double = { side: Math.min(wall.width * 0.2, 2), width: 4.8 };
  for (const at of stalls >= 2 ? [double, single] : [single]) {
    const depth = depthOf(lot, wall, at.side, at.width);
    if (depth - WALL_GAP >= SHORTEST) return { ...at, depth };
  }
  return null;
}

/** The short apron before the garage door of flats and townhouses. */
export function apron(lot: Pt[], wall: FrontWall, width: number): Paving | null {
  const depth = Math.min(depthOf(lot, wall, 0, width), 3.7);
  return depth - WALL_GAP >= SHORTEST ? { side: 0, width, depth } : null;
}

/** How many cars stand side by side on a driveway. */
export const carsAcross = (drive: Paving) => (drive.width > 4 ? 2 : 1);

/** Where car `k`, `length` long, stands: metres out from the wall and right of the front's
 * middle. Null if it would stick out over the sidewalk; it is in the garage then. */
export function carOn(drive: Paving, k: number, length: number) {
  if (length + 2 * CAR_GAP > drive.depth - WALL_GAP) return null;
  const across = carsAcross(drive) === 2 ? (k === 0 ? 1.15 : -1.15) : 0;
  return { out: WALL_GAP + CAR_GAP + length / 2, side: drive.side + across };
}
