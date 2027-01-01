// The town's name and its problem signs (ADR 0061). Re-exported from `protocol.ts`.

import type { RequestCommand, RequestMessage } from './protocol-requests.ts';

export * from './protocol-requests.ts';

/** Day clock from the sim (`sim::clock`). */
export interface Calendar {
  /** 1-based day and seconds since midnight. */
  day: number;
  secondOfDay: number;
  /** How far into the year (ADR 0115): 0 = the start of spring, 1 summer, 2 autumn, 3 winter, below 4. */
  year: number;
  /** Whether today is warm enough to fill the beaches. */
  warm: boolean;
}

/** What the city lacks, matching the sim's `Need`. */
export const Need = {
  Power: 0,
  PowerToGrow: 1,
  Water: 2,
  WaterToGrow: 3,
  FireStation: 4,
  PrimarySchool: 5,
  HighSchool: 6,
  Shops: 7,
  Jobs: 8,
  /** Buildings one-way streets leave without a way in or out by car (ADR 0066). */
  CarAccess: 9,
  /** `Power` and `PowerToGrow` where only batteries are missing (ADR 0073). */
  Batteries: 10,
  BatteriesToGrow: 11,
  /** The same where nothing is missing: the batteries only have to charge. */
  Charging: 12,
  ChargingToGrow: 13,
  /** Clock minutes a day people lose on the most crowded road's sidewalks (ADR 0096). */
  Sidewalk: 14,
  /** Homes standing empty because no road joins them to the one from outside (ADR 0104). */
  RoadOutside: 15,
  /** Shops without goods, and industry nobody fetches its goods from (ADR 0106). */
  Goods: 16,
} as const;
export type Need = (typeof Need)[keyof typeof Need];

/** One thing the city lacks: `count` people, children, buildings or lots, `here` of them
 * around `at`, the worst spot; null when it has no place. */
export interface Advice {
  need: Need;
  count: number;
  here: number;
  at: [number, number] | null;
}

export type TownCommand =
  | RequestCommand
  /** Names the town; the sim tidies and shortens it. Answered with `townName` if it changed. */
  | { type: 'renameTown'; name: string };

export type TownMessage =
  | RequestMessage
  /** Sent with each new or opened city and after a rename. */
  | { type: 'townName'; name: string }
  /** What the city lacks, most pressing first. Sent when it changes, at most once a real
   * second while running; start, edits and pause send at once. */
  | { type: 'advice'; signs: Advice[] };
