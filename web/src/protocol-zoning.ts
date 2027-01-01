// Zoning by block, street side, lot or area (ADR 0083): the messages of the zone brushes.
import type { Zone } from './protocol.ts';

/** What a zoning click or drag picks. Mirrors `Pick` in `crates/sim/src/zone.rs`. */
export const ZonePick = {
  /** Whole blocks. */
  Block: 0,
  /** Every lot facing one street side of a block. */
  Side: 1,
  /** Single lots, or the strips lots will be cut from. */
  Lot: 2,
  /** Every cell of a rectangle, for land no streets enclose. */
  Area: 3,
} as const;
export type ZonePick = (typeof ZonePick)[keyof typeof ZonePick];

export type ZoningCommand =
  /** Zones all that a drag along `path`, `[x0, y0, x1, y1, …]`, passes over, in one step. One
   * point is a click; an area's corners are the path's ends. `Zone.None` unzones. `gone` is
   * the preview's list on screen: if any other building would be demolished, nothing is zoned
   * and the answer is `zoneRefused`. */
  | { type: 'sweepZone'; pick: ZonePick; path: number[]; zone: Zone; gone?: Float32Array }
  /** Asks what `sweepZone` would change. Answered with `zonePreview`. */
  | { type: 'previewZones'; pick: ZonePick; path: number[]; zone: Zone; revision: number };

export type ZoningMessage =
  /** [state (0 lost, 1 clearing, 2 prepared, 3 working), fertility, protected, barn, house, crop, stage, seconds left, four x/y pairs] per field. */
  | { type: 'fields'; fields: Float32Array }
  | ZonePreview
  /** A `sweepZone` zoned nothing: it would demolish this many buildings, not all of them shown. */
  | { type: 'zoneRefused'; demolished: number }
  /** What to colour as zoned, after `zones` or `lots` changed: a `Zone` per lot, in the order of
   * `lots`, and the `zones` cells to colour where no zoned lot is. */
  | { type: 'zoneColors'; loose: Uint8Array; lots: Uint8Array };

export type ZonePreview = {
  type: 'zonePreview';
  farm?: Float32Array;
  revision: number;
  /** `[n, x0, y0, …]` per block, strip, lot or area picked. */
  outlines: Float32Array;
  /** `[x0, y0, x1, y1, zone]` per run of cells that would change, with the zone they have. */
  changes: Float32Array;
  /** `[height, n, x0, y0, …]` per building that would empty and then close (ADR 0023). */
  closing: Float32Array;
  /** `[height, n, x0, y0, …]` per building an alley cut through its block would demolish at once. */
  gone: Float32Array;
  /** `[ax, ay, bx, by]` per road zoning would cut through a deep block (ADR 0016). */
  roads: Float32Array;
};
