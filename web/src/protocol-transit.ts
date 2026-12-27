// Buses (ADR 0069): stops, lines and the messages that carry them. Re-exported from
// `protocol.ts`.
import type { Budget } from './protocol-inspect.ts';
import type { PlacementPreview } from './protocol-services.ts';

/** Floats per stop in `transit.stops`. */
export const BUS_STOP_STRIDE = 5;

/** A bus line, counted from 0; signs call line 0 "Line 1". Its stops, buses and people are the
 * sim's. */
export interface BusLine {
  line: number;
  /** Its buses. */
  budget: Budget;
  stops: number;
  /** One call per stop per round; false for older out-and-back service. */
  looping: boolean;
  /** Whether its buses can go round: two stops, and roads joining them both ways. */
  runs: boolean;
  /** Clock minutes the round trip takes, as its buses have fared lately, and between buses. */
  round: number;
  every: number;
  waiting: number;
  aboard: number;
  /** People who got on today, and yesterday. */
  today: number;
  yesterday: number;
  /** What a ride costs on every line: an index of `fares`, dollars, free first. */
  fare: number;
  fares: number[];
  /** What this line's riders pay per clock hour, going by yesterday's. */
  fareIncome: number;
  /** Its first stop, which `setUnits` names it by. */
  at: [number, number];
}

/** Where a citizen is on a trip by bus; the walk from the last stop is an ordinary walk. */
export const BusLeg = { None: 0, ToStop: 1, Waiting: 2, Aboard: 3 } as const;
export type BusLeg = (typeof BusLeg)[keyof typeof BusLeg];

export type TransitCommand =
  /** Adds a stop to the end of `line`, or starts a new loop with it (null), beside the nearest
   * road. `via` adds a pass-through point instead. A stop click resumes its line, or finishes
   * the line in hand if this is its first stop. Answered with
   * `stopPlaced`. */
  | { type: 'placeStop'; via?: boolean; line: number | null; x: number; y: number }
  /** Asks where a stop asked for here would stand. Answered with `stopPreview`. */
  | {
      type: 'previewStop';
      via?: boolean;
      line: number | null;
      x: number;
      y: number;
      revision: number;
    }
  /** Sets what a ride costs on every line, by index of `BusLine.fares`. */
  | { type: 'setFare'; fare: number }
  /** Selects the line of the bus stop at the point, as `inspectStation` does. A bus is picked
   * with `inspect`. Both answered with `line`. */
  | { type: 'inspectStop'; x: number; y: number; selection: number };

export type TransitMessage =
  /**
   * Sent whole when stops, lines or roads change. `stops` is `[x, y, frontX, frontY, line]` per
   * stop (`BUS_STOP_STRIDE`): its place at the kerb and the unit direction to its road. `routes`
   * is `[line, n, x0, y0, …]` per round, including one still being drawn. `vias` is `[line,x,y]` per pass-through point.
   */
  | { type: 'transit'; stops: Float32Array; routes: Float32Array; vias: Float32Array }
  /** `line` is the line being drawn now; null when placement was refused. `finished` puts the line down. */
  | { type: 'stopPlaced'; finished: boolean; line: number | null }
  /** `outline`, `ok` and `affordable` as for `waterPreview`; `joins` is the line of the stop
   * under the cursor. `closes` if it's the first on this line. `way` is `[x,y]` around the
   * proposed loop; `start` and `end` bound the new leg in floats. `walk` is `[x,y]` of the way on
   * foot from the kerb to a platform, empty at the kerb; `uncrossed` if nothing leads there. */
  | (PlacementPreview<'stopPreview'> & {
      joins: number | null;
      closes: boolean;
      unreachable: boolean;
      uncrossed: boolean;
      way: Float32Array;
      walk: Float32Array;
      start: number;
      end: number;
    })
  /** The selected line, or null once it has no stops. Answers `inspectStop`, and `inspect` of a
   * bus. */
  | { type: 'line'; selection: number; line: BusLine | null };
