// What residents ask for (ADR 0116). Re-exported from `protocol.ts`.
import type { Citizen } from './protocol-inspect.ts';
import type { ParkKind } from './protocol-services.ts';

/** What can be asked for, matching the sim's `Ask`. A park is a wish, a school a shortage. */
export const Ask = { Park: 0, PrimarySchool: 1, HighSchool: 2 } as const;
export type Ask = (typeof Ask)[keyof typeof Ask];

export interface ResidentRequest {
  id: number;
  ask: Ask;
  /** The public space that suits them; means nothing for a school. */
  park: ParkKind;
  /** Everyone without it, and those it would help at `at`. */
  count: number;
  helped: number;
  /** The middle of the site they propose; null without room for one. */
  at: [number, number] | null;
  /** A full school close by that could take on classes, as a building ID. */
  full: number | null;
}

/** What came of something built on request. */
export interface RequestNews {
  building: number;
  ask: Ask;
  asked: number;
  /** Those who have been to the park, or had a seat at the school. */
  been: number;
}

/** What a piece would do at a spot. */
export interface RequestHelp {
  type: 'requestHelp';
  helped: number;
  /** Buildings it would take. */
  takes: number;
  /** `[reached, n, x0, y0, …]` per home of someone without it. */
  homes: Float32Array;
  /** The closed site; empty off the roads. */
  outline: Float32Array;
  /** As in `parkPreview`; 0 = it fits. */
  reason: number;
  revision: number;
}

export type RequestCommand =
  /** Asks what a piece at a spot would do. Answered with `requestHelp`; changes nothing. */
  | { type: 'previewRequest'; ask: Ask; park: ParkKind; x: number; y: number; revision: number }
  /** Asks who made a request. Answered with `requestPeople`. */
  | { type: 'previewRequestPeople'; id: number }
  /** Turns a request down for now. */
  | { type: 'notNow'; id: number };

export type RequestMessage =
  /** Whole, when it changes: at most once a real second while running, at once on edits and pause. */
  | { type: 'requests'; open: ResidentRequest[]; news: RequestNews[] }
  | { type: 'requestPeople'; id: number; people: Citizen[] }
  | RequestHelp;
