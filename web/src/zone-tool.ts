// Zoning interactions only (ADR 0083): collects a drag's path and asks what it would change. The
// sim picks the blocks, sides and lots. The build menu owns the buttons.
import type { Vector3 } from 'three';
import type { DragTool } from './district-tool';
import { type ToWorker, Zone, ZonePick, type ZonePreview } from './protocol';
import { ZonePath } from './zone-path';

interface Drawing {
  setZonePreview(preview: ZonePreview | null, zone: Zone): void;
  setLeftDragPans(pans: boolean): void;
  setZoningVisible(visible: boolean): void;
}

const PICKS = [ZonePick.Block, ZonePick.Side, ZonePick.Lot, ZonePick.Area];

export class ZoneTool implements DragTool {
  /** What a click or drag picks; kept while other tools are in use. */
  pick: ZonePick = ZonePick.Block;
  /** Hears each new answer about what a click or release would do; null when there is none. */
  onPreview: (preview: ZonePreview | null) => void = () => {};
  private brush: Zone | null = null;
  /** The drag under way. */
  private path: ZonePath | null = null;
  /** What is on screen. */
  private shown: ZonePreview | null = null;
  /** Buildings the last release would have demolished without having shown them; 0 if none. */
  refused = 0;
  /** The drag was dropped, but its button is still down. */
  private dropped = false;
  private cursor: Vector3 | null = null;
  /** The camera moved under a held drag, so the ground did too. */
  private panned = false;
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
    if (zone === Zone.Agriculture) this.pick = ZonePick.Block;
    this.brush = zone;
    this.path = null;
    this.refused = 0;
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

  /** The drag has gone on as long as it can. */
  get full() {
    return this.path?.full ?? false;
  }

  press(point: Vector3 | null) {
    this.path = point && new ZonePath(point.x, point.z);
    this.dropped = false;
    this.panned = false;
    this.refused = 0;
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

  /** The button came up. Returns whether it belonged to a drag, dropped or not. `moved`: the
   * hand has moved more than a click's worth since the press. */
  release(end: Vector3 | null, moved: boolean): boolean {
    this.extend(end, moved);
    const { path, brush: zone, dropped } = this;
    this.dropped = false;
    this.path = null;
    if (
      path &&
      zone !== null &&
      (zone === Zone.Agriculture || this.pick !== ZonePick.Area || path.length > 1)
    ) {
      const gone = this.shown?.gone;
      this.send({ type: 'sweepZone', pick: this.pick, path: path.flat(), zone, gone });
    }
    this.hide();
    // The preview returns once the edit has been answered.
    this.cursor = end;
    this.refresh();
    return path !== null || dropped;
  }

  hover(point: Vector3 | null, moved: boolean) {
    if (this.brush === null || this.dropped) return;
    this.extend(point, moved);
    if (this.path && !point) return;
    this.cursor = point;
    if (point) this.refresh();
    else this.hide();
  }

  /** A click is about the point pressed, however much the hand shook. */
  private extend(point: Vector3 | null, moved: boolean) {
    if (point && (moved || this.panned))
      this.path?.extend(
        point.x,
        point.z,
        this.brush !== Zone.Agriculture && this.pick === ZonePick.Area,
      );
  }

  cameraMoved() {
    this.panned = true;
  }

  leave() {
    if (!this.path) this.hide();
  }

  /** Growth and edits change what the highlighted ground, or a held drag, would do. */
  cityChanged() {
    this.refresh();
  }

  /** The release would have demolished buildings it had not shown, so it zoned nothing. */
  refuse(demolished: number) {
    this.refused = demolished;
    this.onPreview(this.shown);
  }

  receive(msg: ZonePreview) {
    this.inFlight = false;
    if (msg.revision === this.revision && this.brush !== null && this.cursor) {
      this.shown = msg;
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
      path: this.path?.flat() ?? [this.cursor.x, this.cursor.z],
      zone: this.brush,
      revision: this.revision,
    });
  }

  private hide() {
    this.revision++;
    this.cursor = null;
    this.wanted = false;
    this.shown = null;
    this.draw.setZonePreview(null, 0);
    this.onPreview(null);
  }
}
