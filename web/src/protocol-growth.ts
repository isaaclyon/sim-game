// Growth areas (ADR 0119): land on which developers ask to build a quarter a block at a time.
// Re-exported from `protocol.ts`.
import type { QuarterKind } from './protocol-quarter.ts';

/** What a proposal is for, by the sim's `Reason` codes. */
export const GrowthReason = { Homes: 0, Shops: 1, Industry: 2, Offices: 3, Streets: 4 } as const;
export type GrowthReason = (typeof GrowthReason)[keyof typeof GrowthReason];

/** Why an area asks for nothing, by the sim's `Wait` codes. */
export const GrowthWait = { None: 0, Demand: 1, Lots: 2, Pause: 3 } as const;
export type GrowthWait = (typeof GrowthWait)[keyof typeof GrowthWait];

/** What a proposal would be short of, bits of `strain`. */
export const Strain = { Power: 1, Water: 2, Seats: 4, Fire: 8 } as const;

export const GrowthAnswer = { Yes: 0, Later: 1, Drop: 2 } as const;
export type GrowthAnswer = (typeof GrowthAnswer)[keyof typeof GrowthAnswer];

export interface GrowthProposal {
  reason: GrowthReason;
  /** People or jobs the town wants of what would stand there. */
  wanted: number;
  /** Houses there is land for, about. */
  lots: number;
  cost: number;
  affordable: boolean;
  /** Metres of street. */
  length: number;
  strain: number;
  at: [number, number];
  /** `[class, n, x0, y0, …]` per street. */
  roads: Float32Array;
  /** `[x0, y0, x1, y1, zone]` per run of cells. */
  zones: Float32Array;
}

export interface GrowthArea {
  id: number;
  kind: QuarterKind;
  /** Which proposal this is; an answer names it. */
  phase: number;
  wait: GrowthWait;
  /** Blocks built, and all of them. */
  done: number;
  blocks: number;
  /** `[x0, y0, …]` per corner. */
  outline: Float32Array;
  /** The streets still to come, without those asked for, as `roads` of a proposal. */
  roads: Float32Array;
  proposal: GrowthProposal | null;
}

export type GrowthCommand = {
  type: 'answerArea';
  area: number;
  phase: number;
  answer: GrowthAnswer;
};

/** Whole, when it changes: at most once a real second while running, at once on edits and pause. */
export type GrowthMessage = { type: 'growth'; areas: GrowthArea[] };
