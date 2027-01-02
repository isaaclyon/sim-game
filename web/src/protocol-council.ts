// Protocol messages for the city council (ADR 0098). The sim decides what may be decided and when.

import type { DistrictCommand, DistrictMessage, DistrictState } from './protocol-districts.ts';

export * from './protocol-districts.ts';

/** By the sim's `Policy` codes. */
export const Policy = {
  BusFares: 0,
  ParkingFees: 1,
  RequiredParking: 2,
  HomeTaxes: 3,
  TradeTaxes: 4,
  IndustryTaxes: 5,
} as const;
export type Policy = (typeof Policy)[keyof typeof Policy];

export interface PolicyState {
  /** 0 to 2, or null for a mix that no level describes. */
  level: number | null;
  /** The day it may be decided again; null if it may be now. */
  heldUntil: number | null;
  /** False until the city's era has it. */
  unlocked: boolean;
}

export interface Council {
  /** Decisions this session has left, and how many it allows. */
  left: number;
  decisions: number;
  /** The day the next session opens, and the day a decision made now could be changed. */
  nextDay: number;
  termDay: number;
  /** Today's facts: money is in dollars per clock hour. */
  riders: number;
  busCost: number;
  fares: number;
  parked: number;
  /** Of the parked cars, those where a fee applies. */
  paying: number;
  workStalls: number;
  /** People with both a job and a car. */
  drivers: number;
  /** Taxes from homes, from shops and offices, and from industry. */
  taxes: number[];
  /** By `Policy` code. */
  policies: PolicyState[];
  districts: DistrictState[];
  /** Changes with the ground or rules of any district: a number may be used again. */
  districtsVersion: number;
}

/** Decides that a policy is at a level from now until day `until`, the `termDay` on screen. Refused if
 * its session or term says no, or that day has moved on; then `council` is sent afresh. */
export type CouncilCommand =
  | { type: 'enact'; policy: Policy; level: number; until: number }
  | DistrictCommand;

/** Sent when it changes, at most once a real second; at once on start, edits and pause. */
export type CouncilMessage = { type: 'council'; council: Council } | DistrictMessage;
