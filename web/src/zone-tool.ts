// Zoning interactions only (ADR 0083): collects a drag's path and asks what it would change. The
// sim picks the blocks, sides and lots. The build menu owns the buttons.
import type { Vector3 } from 'three';
import { type FromWorker, type ToWorker, type Zone, ZonePick } from './protocol';

export type ZonePreview = Extract<FromWorker, { type: 'zonePreview' }>;

interface Drawing {
  setZonePreview(preview: ZonePreview | null, zone: Zone): void;
  setLeftDragPans(pans: boolean): void;
  setZoningVisible(visible: boolean): void;
}

/** Metres the cursor moves before a drag's path gets another point. */
const PATH_STEP = 2;
const PICKS = [ZonePick.Block, ZonePick.Side, ZonePick.Lot, ZonePick.Area];

export class ZoneTool {
  /** What a click or drag picks; kept while other tools are in use. */
  pick: ZonePick = ZonePick.Block;
  /** Hears each new answer about what a click or release would do; null when there is none. */
  onPreview: (preview: ZonePreview | null) => void = () => {};
  private brush: Zone | null = null;
  /** `[x, y, …]` of the drag under way. */
  private path: number[] | null = null;
  /** The drag was dropped, but its button is still down. */
  private dropped = false;
  private cursor: Vector3 | null = null;
  private keyPanned = false;
  // One question in flight, about the latest cursor position only.
  private wanted = false;
  private inFlight = false;
  private revision = 0;
  private readonly send: (msg: ToWorker) => void;
  private readonly draw: Drawing;

  constructor(send: (msg: ToWorker) => void, draw: Drawing) {
    this.send = send;
    this.draw = draw;
  }

  get zone() {
    return this.brush;
  }

  set(zone: Zone | null) {
    this.brush = zone;
    this.path = null;
    this.hide();
    this.draw.setLeftDragPans(zone === null);
    this.draw.setZoningVisible(zone !== null);
  }

  /** Picks by `pick` from here on, a drag under way included. */
  setPick(pick: ZonePick) {
    this.pick = pick;
    this.revision++;
    this.refresh();
  }

  nextPick() {
    this.setPick(PICKS[(this.pick + 1) % PICKS.length]);
  }

  /** City replacement also releases the old city's pending request. */
  reset() {
    this.inFlight = false;
    this.set(null);
  }

  press(point: Vector3 | null) {
    this.path = point && [point.x, point.z];
    this.dropped = false;
    this.keyPanned = false;
    this.cursor = point;
    this.revision++;
    this.refresh();
  }

  /** Drops the drag under way, changing nothing; false if there is none. */
  cancelDrag(): boolean {
    if (!this.path) return false;
    this.path = null;
    this.dropped = true;
    this.hide();
    return true;
  }

  /** The button came up. Returns whether it belonged to a drag, dropped or not. */
  release(still: boolean, end: Vector3 | null): boolean {
    const { path, brush: zone, dropped } = this;
    this.dropped = false;
    this.path = null;
    if (path && zone !== null) {
      // A click is about the point pressed, however much the hand shook.
      if (still && !this.keyPanned) path.length = 2;
      else if (end) path.push(end.x, end.z);
      if (this.pick !== ZonePick.Area || path.length > 2)
        this.send({ type: 'sweepZone', pick: this.pick, path, zone });
    }
    this.hide();
    // The preview returns once the edit has been answered.
    this.cursor = end;
    this.refresh();
    return path !== null || dropped;
  }

  hover(point: Vector3 | null) {
    if (this.brush === null || this.dropped) return;
    const { path } = this;
    if (path && point) {
      const n = path.length;
      if (Math.hypot(point.x - path[n - 2], point.z - path[n - 1]) < PATH_STEP) return;
      // An area needs only its corners.
      if (this.pick === ZonePick.Area) path.length = 2;
      path.push(point.x, point.z);
    }
    if (path && !point) return;
    this.cursor = point;
    if (point) this.refresh();
    else this.hide();
  }

  leave() {
    if (!this.path) this.hide();
  }

  cameraMoved() {
    if (this.path) this.keyPanned = true;
  }

  /** Road edits can change blocks, including alleys added after zoning. */
  roadsChanged() {
    this.refresh();
  }

  receive(msg: ZonePreview) {
    this.inFlight = false;
    if (msg.revision === this.revision && this.brush !== null && this.cursor) {
      this.draw.setZonePreview(msg, this.brush);
      this.onPreview(msg);
    }
    this.ask();
  }

  private refresh() {
    if (!this.cursor) return;
    this.wanted = true;
    this.ask();
  }

  private ask() {
    if (!this.wanted || this.inFlight || !this.cursor || this.brush === null) return;
    this.wanted = false;
    this.inFlight = true;
    this.send({
      type: 'previewZones',
      pick: this.pick,
      path: this.path ? [...this.path] : [this.cursor.x, this.cursor.z],
      zone: this.brush,
      revision: this.revision,
    });
  }

  private hide() {
    this.revision++;
    this.cursor = null;
    this.wanted = false;
    this.draw.setZonePreview(null, 0);
    this.onPreview(null);
  }
}
