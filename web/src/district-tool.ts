// Drawing districts (ADR 0099): collects a drag's path and asks which blocks it picks, as the zone
// tool does. The sim decides; this only words it.
import type { Vector3 } from 'three';
import type { DistrictLayer } from './district-layer';
import {
  type DistrictMessage,
  type DistrictPreview,
  DistrictRefusal,
  type FromWorker,
  type ToWorker,
} from './protocol';
import type { HintLine } from './ui/hint-line';
import { ZonePath } from './zone-path';

/** `add` makes or extends a district, `erase` takes blocks out of theirs. */
export type DistrictMode = 'add' | 'erase';

/** A tool that works by dragging over the ground with the left button. */
export interface DragTool {
  press(point: Vector3 | null): void;
  release(end: Vector3 | null, moved: boolean): boolean;
  hover(point: Vector3 | null, moved: boolean): void;
  leave(): void;
  cancelDrag(): boolean;
  cameraMoved(): void;
}

interface Drawing {
  setLeftDragPans(pans: boolean): void;
  ground: { districts: DistrictLayer };
}

const HOW: Record<DistrictMode, string> = {
  add: 'Click or drag over blocks to make a district. Start inside one to add to it.',
  erase: 'Click or drag over blocks to take them out of their district.',
};
const REFUSALS: Partial<Record<DistrictRefusal, string>> = {
  [DistrictRefusal.Held]: 'This district keeps its borders while a decision for it stands.',
  [DistrictRefusal.TooMany]:
    'The town has as many districts as it can. Take one off the map first.',
};

export class DistrictTool implements DragTool {
  mode: DistrictMode | null = null;
  private path: ZonePath | null = null;
  private dropped = false;
  private panned = false;
  private cursor: Vector3 | null = null;
  // One question in flight, about the latest cursor position only.
  private wanted = false;
  private inFlight = false;
  private revision = 0;
  private names = new Map<number, string>();
  private readonly send: (msg: ToWorker) => void;
  private readonly draw: Drawing;
  private readonly hint: HintLine;
  /** Picks this tool up, wherever the player asked for it. */
  readonly start: (mode: DistrictMode) => void;

  constructor(
    send: (msg: ToWorker) => void,
    draw: Drawing,
    hint: HintLine,
    start: (mode: DistrictMode) => void,
  ) {
    this.send = send;
    this.draw = draw;
    this.hint = hint;
    this.start = start;
  }

  get active() {
    return this.mode !== null;
  }

  set(mode: DistrictMode | null) {
    if (mode === null && this.mode === null) return;
    this.mode = mode;
    this.path = null;
    this.draw.setLeftDragPans(mode === null);
    this.draw.ground.districts.show('tool', mode !== null);
    this.hide();
  }

  /** The districts show while the council board is open too. */
  showFor(board: boolean) {
    this.draw.ground.districts.show('board', board);
  }

  /** City replacement also releases the old city's pending request. */
  reset() {
    this.inFlight = false;
    this.set(null);
  }

  press(point: Vector3 | null) {
    this.path = point && new ZonePath(point.x, point.z);
    this.dropped = this.panned = false;
    this.cursor = point;
    this.revision++;
    this.refresh();
  }

  cancelDrag(): boolean {
    if (!this.path) return false;
    this.path = null;
    this.dropped = true;
    this.hide();
    return true;
  }

  release(end: Vector3 | null, moved: boolean): boolean {
    this.extend(end, moved);
    const { path, mode, dropped } = this;
    this.dropped = false;
    this.path = null;
    if (path && mode)
      this.send({ type: 'drawDistrict', path: path.flat(), erase: mode === 'erase' });
    this.hide();
    this.cursor = end;
    this.refresh();
    return path !== null || dropped;
  }

  hover(point: Vector3 | null, moved: boolean) {
    if (!this.mode || this.dropped) return;
    this.extend(point, moved);
    if (this.path && !point) return;
    this.cursor = point;
    if (point) this.refresh();
    else this.hide();
  }

  leave() {
    if (!this.path) this.hide();
  }

  cameraMoved() {
    this.panned = true;
  }

  receive(msg: FromWorker): msg is DistrictMessage {
    if (msg.type === 'districts') {
      this.names = new Map(msg.names.map((n) => [n.id, n.name]));
      this.draw.ground.districts.set(msg);
      this.refresh();
      return true;
    }
    // What a drag may do changes with the blocks, and with the terms of decisions.
    if (msg.type === 'roads' || msg.type === 'council') this.refresh();
    if (msg.type !== 'districtPreview') return false;
    this.inFlight = false;
    if (msg.revision === this.revision && this.mode && this.cursor) {
      this.draw.ground.districts.setPreview(msg);
      this.say(msg);
    }
    this.ask();
    return true;
  }

  private say(p: DistrictPreview | null) {
    if (!this.mode) return;
    const refusal = p && REFUSALS[p.refusal];
    if (refusal) return this.hint.say(refusal);
    let news = '';
    if (p && p.refusal === DistrictRefusal.None) {
      const n = countRings(p.outlines);
      const blocks = `${n} ${n === 1 ? 'block' : 'blocks'}`;
      if (this.mode === 'erase') news = `Takes ${blocks} out.`;
      else if (p.isNew) news = `New district: ${blocks}.`;
      else news = `${this.names.get(p.district) ?? 'District'}: ${blocks} more.`;
    }
    this.hint.say(news, HOW[this.mode]);
  }

  /** A click is about the point pressed, however much the hand shook. */
  private extend(point: Vector3 | null, moved: boolean) {
    if (point && (moved || this.panned)) this.path?.extend(point.x, point.z, false);
  }

  private refresh() {
    if (!this.cursor) return;
    this.wanted = true;
    this.ask();
  }

  private ask() {
    if (!this.wanted || this.inFlight || !this.cursor || !this.mode) return;
    this.wanted = false;
    this.inFlight = true;
    this.send({
      type: 'previewDistrict',
      path: this.path?.flat() ?? [this.cursor.x, this.cursor.z],
      erase: this.mode === 'erase',
      revision: this.revision,
    });
  }

  private hide() {
    this.revision++;
    this.cursor = null;
    this.wanted = false;
    this.draw.ground.districts.setPreview(null);
    this.say(null);
  }
}

function countRings(rings: Float32Array) {
  let n = 0;
  for (let i = 0; i < rings.length; i += 1 + 2 * rings[i]) n++;
  return n;
}
