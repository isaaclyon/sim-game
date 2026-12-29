// Where people stand, sit and lie in each public space (ADR 0082, 0101), in the metres of its model
// in `park-layer.ts`: +z toward the road, which on a beach leaves the sea at -z. Display only.
import { ParkKind } from './protocol.ts';
import { agentHash } from './vehicle-models.ts';

/** A public space on the map; `turn` is the model's about the vertical, radians. */
export interface Site {
  kind: ParkKind;
  x: number;
  y: number;
  scale: number;
  turn: number;
}

export const Pose = { Stand: 0, Sit: 1, Lie: 2 } as const;
export type Pose = (typeof Pose)[keyof typeof Pose];
export interface Spot {
  x: number;
  z: number;
  /** Metres above the ground of what they stand, sit or lie on. */
  y: number;
  /** Which way they face, radians about the vertical; 0 is +x, a quarter turn -z. */
  turn: number;
  pose: Pose;
}

/** The parasols of a beach, each with a lounger and a towel; `n` picks their colours. */
export const SHADES = [-13, -8.6, -4.4, 4.2, 8.8, 13].flatMap((x, i) =>
  [-10.5, -4, 3].flatMap((z, row) =>
    (i + 2 * row) % 5 === 4 ? [] : [{ x, z: z + ((i * 7 + row * 3) % 5) * 0.4, n: i + row }],
  ),
);

const SEA = Math.PI / 2;
const ROAD = -Math.PI / 2;
/** Half a lying adult: spots name their feet. */
const LYING = 0.85;

type Circle = [x: number, z: number, radius: number];
type Ground = {
  seats: Spot[];
  /** People stand within this half square, off these circles. */
  half: number;
  keepOff: Circle[];
  /** Whether a clear place is one people would stand on; anywhere if left out. */
  on?: (x: number, z: number) => boolean;
  room: number;
  y: number;
  /** Share of the free places taken sitting on the ground. */
  sitting: number;
};

const bench = (x: number, z: number): Spot[] =>
  [-0.55, 0.55].map((d) => ({ x: x + d, z: z + 0.05, y: 0.81, turn: ROAD, pose: Pose.Sit }));
const trees = (at: number[][], r = 1): Circle[] => at.map(([x, z]) => [x, z, r]);
const pairs = (xs: number[], zs: number[]) => xs.flatMap((x) => zs.map((z) => [x, z]));

function ground(kind: ParkKind): Ground {
  if (kind === ParkKind.Beach)
    return {
      seats: SHADES.flatMap(({ x, z, n }): Spot[] => [
        { x: x + 1.2, z: z - 0.6 - LYING, y: 0.4, turn: SEA, pose: Pose.Lie },
        n % 2
          ? { x: x - 1.1, z: z + 0.3 - LYING, y: 0.17, turn: SEA, pose: Pose.Lie }
          : { x: x - 1.1, z: z + 0.5, y: 0.17, turn: SEA, pose: Pose.Sit },
      ]),
      half: 15.2,
      keepOff: [[0, -12, 1.8], ...SHADES.map(({ x, z }): Circle => [x, z - 0.3, 2.1])],
      // Clear of the boards down from the road.
      on: (x, z) => Math.abs(x) > 1.8 || z < 0.8,
      room: 120,
      y: 0.06,
      sitting: 0.35,
    };
  if (kind === ParkKind.Park)
    return {
      seats: pairs([-4, 4], [-12, 13]).flatMap(([x, z]) => bench(x, z)),
      half: 21,
      keepOff: [[0, 0, 4], ...trees(pairs([-2, 2], [-12, 13]), 0.6)],
      on: (x, z) => {
        const path = (v: number) => Math.min(Math.abs(v), Math.abs(Math.abs(v) - 15));
        return path(x) < 1 || path(z) < 1 || Math.hypot(x, z) < 5.8;
      },
      room: 96,
      y: 0.28,
      sitting: 0,
    };
  if (kind === ParkKind.Plaza)
    return {
      seats: pairs([-9, 9], [-4, 3]).flatMap(([x, z]) => bench(x, z)),
      half: 13,
      keepOff: [
        [0, 0, 4.8],
        ...trees(pairs([-9, 9], [-9, 9]), 2.4),
        ...trees(pairs([-9, 9], [-4, 3, 0]), 1.6),
      ],
      room: 64,
      y: 0.26,
      sitting: 0,
    };
  if (kind === ParkKind.Pocket)
    return {
      seats: [...bench(0, -4), ...bench(-3, 1)],
      half: 5,
      keepOff: [
        [-4, -4, 1],
        [4, 2, 1],
        [0, -4, 1.6],
        [-3, 1, 1.6],
        [-1.5, 4, 0.6],
      ],
      room: 12,
      y: 0.27,
      sitting: 0,
    };
  return {
    seats: [
      ...[2, 4].map((x): Spot => ({ x, z: -1, y: 1, turn: ROAD, pose: Pose.Sit })),
      { x: -3, z: -2, y: 2.2, turn: ROAD, pose: Pose.Stand },
      ...bench(-4, 5),
    ],
    half: 6,
    keepOff: [
      [-3, -2, 2],
      [-3, 1.2, 2],
      [3, -1, 2.6],
      [-4, 5, 1.6],
      [-6, -6, 1],
      [6, 6, 1],
      [-6, 6, 0.8],
    ],
    room: 24,
    y: 0.29,
    sitting: 0,
  };
}

/** The places of one kind, seats first, at most as many as it has room for. */
export function spotsOf(kind: ParkKind): { spots: Spot[]; seats: number } {
  const g = ground(kind);
  const spots = g.seats.slice(0, g.room);
  const seats = spots.length;
  // Scattered by a hash, so every space of a kind has the same ones.
  for (let k = 0; k < 6000 && spots.length < g.room; k++) {
    const [x, z] = [11, 12].map((salt) => (agentHash(k, salt) * 2 - 1) * g.half);
    if (g.on && !g.on(x, z)) continue;
    if (g.keepOff.some(([cx, cz, r]) => Math.hypot(x - cx, z - cz) < r)) continue;
    if (spots.slice(seats).some((s) => Math.hypot(x - s.x, z - s.z) < 1)) continue;
    const sits = agentHash(k, 13) < g.sitting;
    const turn = sits ? SEA + agentHash(k, 14) - 0.5 : agentHash(k, 14) * Math.PI * 2;
    spots.push({ x, z, y: g.y, turn, pose: sits ? Pose.Sit : Pose.Stand });
  }
  return { spots, seats };
}

/** Most people take a seat or a towel if one is free. */
const SEATED = 0.7;

/**
 * The spot of each of `people`, null past the last one. Those in `before` keep theirs while they
 * stay; children take no notice of seats.
 */
export function settle(
  people: { id: number; child: boolean }[],
  { spots, seats }: { spots: Spot[]; seats: number },
  before: ReadonlyMap<number, number>,
): Map<number, number> {
  const out = new Map<number, number>();
  const taken = new Set<number>();
  for (const { id } of people) {
    const spot = before.get(id);
    if (spot === undefined) continue;
    out.set(id, spot);
    taken.add(spot);
  }
  for (const { id, child } of people) {
    if (out.has(id)) continue;
    const sits = agentHash(id, 15) < (child ? 0.2 : SEATED);
    const [from, n] = sits ? [0, seats] : [seats, spots.length - seats];
    let spot = from + Math.floor(agentHash(id, 16) * n);
    for (let k = 0; k < spots.length && taken.has(spot % spots.length); k++) spot++;
    spot %= spots.length;
    if (taken.has(spot)) break;
    out.set(id, spot);
    taken.add(spot);
  }
  return out;
}
