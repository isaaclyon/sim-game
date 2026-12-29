// The road, grid, upgrade and bulldoze tools: clicked points, sim-owned previews and drawing
// guides (ADR 0038). Grid lays whole blocks from a first edge and an area (ADR 0049); upgrade
// clicks a road to give it the chosen class (ADR 0050).
// The sim guides and plans every point; this module only keeps the clicks, asks one question at
// a time about the latest cursor position, and draws the answers.

import {
  type FromWorker,
  LandRefusal,
  type PresetKind,
  RoadClass,
  Snap,
  type ToWorker,
} from './protocol';
import type { Drawing, Ground } from './road-drawing';
import { stageOf } from './road-grade';
import { showBulldoze, showGrid, showPreset, showRoad, showUpgrade } from './road-preview';
import type { HintLine } from './ui/hint-line';
import { blocked, type Quote, roadHelp } from './ui/hints';
import { Readout } from './ui/readout';

export type RoadMode =
  | 'straight'
  | 'curve'
  | 'continuous'
  | 'parallel'
  | 'culdesac'
  | 'crescent'
  | 'grid'
  | 'upgrade'
  | 'bulldoze'
  | null;
/** A clicked point with the snap flags it was clicked with. */
type Clicked = Ground & { snap: number };
type Screen = { clientX: number; clientY: number };

interface Elements {
  /** The build menu's hint line, shared by every tool. */
  help: HintLine;
  readout: HTMLElement;
}

const SNAP_ALL = Snap.Angle | Snap.Guides | Snap.Length;
/** Guide lines, junctions and angle steps capture the cursor within this many screen pixels,
 * so snapping feels the same at any zoom; the sim sets a floor in metres (ADR 0038). */
const SNAP_REACH_PX = 10;
/** The grid's starting block size in metres, one of the menu's (ADR 0049). */
const GRID_CELL = 80;

export class RoadTool {
  mode: RoadMode = null;
  roadClass: RoadClass = RoadClass.Street;
  /** The grid's block size in metres. */
  cell = GRID_CELL;
  private clicked: Clicked[] = [];
  private previousControl: Ground | null = null;
  private refused = false;
  /** Why the land refuses the road, if it is the land that does (ADR 0074). */
  private land: LandRefusal = LandRefusal.None;
  private shown?: Float32Array;
  private retryAt: Ground | null = null;
  private pendingBuild: number | null = null;
  /** The sim's price for the previewed road, and for the build in flight (ADR 0036). */
  private quote: Quote = null;
  private pendingQuote: Quote = null;
  private snap = SNAP_ALL;
  private village = false;
  private shift = false;
  // One sim-owned preview in flight, using only the latest cursor position.
  private revision = 0;
  private cursor: Ground | null = null;
  private screen: Screen | null = null;
  private wanted = false;
  private inFlight = false;
  /** Whether the question in flight plans a road, or only guides a curve's control point. */
  private planAsked = true;

  private send: (msg: ToWorker) => void;
  private draw: Drawing;
  private el: Elements;
  private readonly readout: Readout;

  constructor(send: (msg: ToWorker) => void, draw: Drawing, el: Elements) {
    this.send = send;
    this.draw = draw;
    this.el = el;
    this.readout = new Readout(el.readout);
  }

  /** Turns one drawing guide (`Snap` flag) on or off; the preview follows at once. */
  toggleSnap(flag: number) {
    this.snap ^= flag;
    this.ask();
  }

  /** The drawing guides that are on, as `Snap` flags. */
  get snaps() {
    return this.snap;
  }

  /** A tool that uses the road class: drawing roads, or upgrading them. */
  get roadMode() {
    return this.mode !== null && this.mode !== 'bulldoze';
  }

  /** Switches tool, dropping any road being drawn. */
  setMode(mode: RoadMode) {
    const was = this.mode;
    this.mode = mode;
    this.clicked = [];
    this.previousControl = null;
    this.pendingBuild = null;
    this.refused = false;
    this.draw.setContours?.(this.roadMode);
    this.invalidate();
    // The hint line is shared: clear it only if this tool was the one using it.
    if (mode) this.updateHelp();
    else if (was) this.el.help.clear();
  }

  /** A fresh city: nothing is in flight any more. */
  reset() {
    this.inFlight = false;
    this.setMode(null);
  }

  setRoadClass(cls: RoadClass) {
    this.roadClass = cls;
    // The price depends on the class: ask again for the same cursor.
    this.quote = null;
    this.roadsChanged();
    this.updateHelp();
  }

  /** The grid's block size; the preview follows at once. */
  setCell(cell: number) {
    this.cell = cell;
    this.roadsChanged();
  }

  /** In the village era, roads starting on open ground skip global map-axis angle lock. */
  setVillage(on: boolean) {
    this.village = on;
  }

  /** Holding Shift places points freely; the preview follows at once. */
  setShift(on: boolean) {
    if (on === this.shift) return;
    this.shift = on;
    this.ask();
  }

  hover(p: Ground | null, screen: Screen) {
    if (!this.mode || this.pendingBuild !== null) return;
    // Keep the latest completed preview visible during movement. Only a change of tool or
    // construction stage invalidates an in-flight response; cursor updates queue the next one.
    this.cursor = p;
    this.screen = screen;
    this.ask();
  }

  /** The cursor left the canvas. */
  leave() {
    this.invalidate();
  }

  click(p: Ground, shift: boolean, screen: Screen) {
    if (this.pendingBuild !== null || !this.mode) return;
    this.shift = shift;
    this.screen = screen;
    // A refused click returns the preview for the new revision, even if the mouse stays put.
    const id = this.revision + 1;
    const warning = this.shown ? { shown: this.shown } : {};
    if (this.mode === 'bulldoze') this.send({ type: 'deleteRoad', id, ...warning, x: p.x, y: p.z });
    else if (this.mode === 'upgrade')
      this.send({ type: 'setRoadClass', id, ...warning, x: p.x, y: p.z, class: this.roadClass });
    else if (this.mode === 'parallel') {
      this.pendingBuild = id;
      this.pendingQuote = this.quote;
      this.send({
        type: 'buildParallel',
        id,
        ...warning,
        x: p.x,
        y: p.z,
        offset: this.cell,
        class: this.roadClass,
      });
    } else if (this.clicked.length < (this.needsControl() || this.mode === 'grid' ? 2 : 1))
      this.clicked.push({ ...p, snap: this.flags() });
    else if (this.mode === 'grid') {
      this.pendingBuild = id;
      this.pendingQuote = this.quote;
      this.send({ type: 'buildGrid', id, ...warning, ...this.gridQuestion(p) });
    } else if (this.presetKind() !== null) {
      this.pendingBuild = id;
      this.pendingQuote = this.quote;
      this.send({
        type: 'buildPreset',
        id,
        kind: this.presetKind() as PresetKind,
        points: this.points(p),
        reach: this.reach(),
        class: this.roadClass,
      });
    } else {
      this.pendingBuild = id;
      this.pendingQuote = this.quote;
      this.send({
        type: 'buildRoad',
        ...warning,
        id,
        points: this.points(p),
        reach: this.reach(),
        class: this.roadClass,
        ...(this.mode === 'continuous' ? { chain: true } : {}),
      });
    }
    this.refused = false;
    this.draw.setContours?.(this.roadMode);
    this.invalidate();
    this.retryAt = p;
    this.updateHelp();
  }

  /** A building can grow or go while the cursor stays still. */
  buildingsChanged() {
    if (this.cursor) this.ask();
  }

  /** Roads changed: ask again about the cursor, which may now be over something else. */
  roadsChanged() {
    if (!this.cursor) return;
    this.revision++;
    this.ask();
  }

  receive(msg: FromWorker) {
    if (
      msg.type === 'roadPreview' ||
      msg.type === 'bulldozePreview' ||
      msg.type === 'roadClassPreview' ||
      msg.type === 'gridPreview' ||
      msg.type === 'presetPreview'
    ) {
      this.inFlight = false;
      if (msg.revision === this.revision && this.cursor) {
        const lost =
          msg.type === 'gridPreview'
            ? msg.lost
            : msg.type === 'presetPreview'
              ? undefined
              : msg.clearance;
        this.shown = lost && lost[0] > 0 ? lost : undefined;
        if (msg.type === 'roadPreview' && this.drawing) {
          ({
            refused: this.refused,
            land: this.land,
            quote: this.quote,
          } = showRoad(this.draw, this.readout, this.screen, this.roadClass, this.planAsked, msg));
          this.updateHelp();
        }
        if (msg.type === 'bulldozePreview' && this.mode === 'bulldoze')
          showBulldoze(this.draw, this.readout, this.screen, msg);
        if (msg.type === 'roadClassPreview' && this.mode === 'upgrade') {
          this.quote = showUpgrade(this.draw, this.readout, this.screen, this.roadClass, msg);
          this.updateHelp();
        }
        if (msg.type === 'gridPreview' && this.mode === 'grid') {
          ({
            refused: this.refused,
            land: this.land,
            quote: this.quote,
          } = showGrid(this.draw, this.readout, this.screen, this.roadClass, msg));
          this.updateHelp();
        }
        if (msg.type === 'presetPreview' && this.presetKind() !== null) {
          const title = this.mode === 'culdesac' ? 'Cul-de-sac' : 'Crescent';
          ({
            refused: this.refused,
            land: this.land,
            quote: this.quote,
          } = showPreset(this.draw, this.readout, this.screen, this.roadClass, title, msg));
          this.updateHelp();
        }
      }
      this.sendPreview();
    } else if (msg.type === 'buildResult') {
      if (msg.retry) {
        if (this.pendingBuild === msg.id) this.pendingBuild = null;
        if (msg.id === this.revision && this.retryAt) {
          this.cursor ??= this.retryAt;
          this.planAsked = true;
        }
        return;
      }
      if (this.pendingBuild !== msg.id) return;
      if ((this.mode === 'grid' || this.presetKind() !== null) && msg.success) this.clicked = [];
      // The guided end is already on the network, so it keeps its place without snapping.
      else if (msg.end) {
        this.previousControl = msg.control ? { x: msg.control[0], z: msg.control[1] } : null;
        this.clicked =
          this.mode === 'continuous' && !this.previousControl
            ? []
            : [
                {
                  x: msg.end[0],
                  z: msg.end[1],
                  snap: this.mode === 'continuous' ? Snap.Continue : 0,
                },
              ];
      }
      // A road the city could not pay for was refused for money, not for its shape.
      const q = this.pendingQuote;
      const barred = !msg.success && blocked(q) ? q : null;
      const unpaid = !msg.success && !barred && q?.affordable === false ? q : null;
      this.pendingBuild = null;
      this.refused = !msg.success && !unpaid;
      this.invalidate();
      this.quote = unpaid ?? barred;
      this.updateHelp();
    }
  }

  /** A tool that draws roads from clicked points. */
  private get drawing() {
    return this.roadMode && this.mode !== 'upgrade';
  }

  private presetKind(): PresetKind | null {
    return this.mode === 'culdesac' ? 0 : this.mode === 'crescent' ? 1 : null;
  }

  private needsControl() {
    return (
      this.mode === 'curve' ||
      (this.mode === 'continuous' && this.clicked[0]?.snap !== Snap.Continue)
    );
  }

  private flags() {
    if (this.shift) return 0;
    return this.village && this.mode !== 'grid' ? this.snap | Snap.FreeAxis : this.snap;
  }

  /** `[x, y, snap]` per clicked point, then `end` with the current flags. */
  private points(end: Ground) {
    const points = [...this.clicked, { ...end, snap: this.flags() }].flatMap((p) => [
      p.x,
      p.z,
      p.snap,
    ]);
    if (this.mode === 'continuous' && this.previousControl)
      points.push(this.previousControl.x, this.previousControl.z, 0);
    return points;
  }

  /** The snap reach in metres at the cursor: `SNAP_REACH_PX` at the current zoom. */
  private reach() {
    const s = this.screen;
    return s ? SNAP_REACH_PX * this.draw.metresPerPixel(s.clientX, s.clientY) : 0;
  }

  /** The grid question for the cursor `b`: the first edge's two raw records, then the area
   * cursor once the edge is clicked. */
  private gridQuestion(b: Ground) {
    const edge = this.clicked.length === 2;
    return {
      class: this.roadClass,
      cell: this.cell,
      points: edge ? this.clicked.flatMap((p) => [p.x, p.z, p.snap]) : this.points(b),
      reach: this.reach(),
      ...(edge ? { cursor: [b.x, b.z] as [number, number] } : {}),
    };
  }

  private ask() {
    this.wanted = true;
    this.sendPreview();
  }

  private sendPreview() {
    if (!this.wanted || !this.mode || !this.cursor || this.pendingBuild !== null) return;
    if (this.inFlight) return;
    this.wanted = false;
    this.inFlight = true;
    const revision = this.revision;
    const b = this.cursor;
    if (this.mode === 'bulldoze') {
      this.send({ type: 'previewBulldoze', revision, x: b.x, y: b.z });
      return;
    }
    if (this.mode === 'upgrade') {
      this.send({ type: 'previewRoadClass', revision, x: b.x, y: b.z, class: this.roadClass });
      return;
    }
    if (this.mode === 'parallel') {
      this.planAsked = true;
      this.send({
        type: 'previewParallel',
        revision,
        x: b.x,
        y: b.z,
        offset: this.cell,
        class: this.roadClass,
      });
      return;
    }
    if (this.presetKind() !== null && this.clicked.length > 0) {
      this.send({
        type: 'previewPreset',
        revision,
        kind: this.presetKind() as PresetKind,
        points: this.points(b),
        reach: this.reach(),
        class: this.roadClass,
      });
      return;
    }
    if (this.mode === 'grid' && this.clicked.length > 0) {
      this.send({ type: 'previewGrid', revision, ...this.gridQuestion(b) });
      return;
    }
    this.planAsked = !(this.needsControl() && this.clicked.length === 1);
    this.send({
      type: 'previewRoad',
      revision,
      class: this.roadClass,
      points: this.points(b),
      reach: this.reach(),
      plan: this.planAsked,
    });
  }

  private invalidate() {
    this.revision++;
    this.shown = undefined;
    this.retryAt = null;
    this.cursor = null;
    this.land = this.refused ? this.land : LandRefusal.None;
    this.wanted = false;
    this.quote = null;
    this.draw.setPreview(null, null, null);
    this.draw.setGuides(null);
    this.draw.setAngles(null);
    this.readout.hide();
  }

  private updateHelp() {
    if (!this.mode) return;
    const stage = stageOf(this.mode, this.clicked.length, this.needsControl());
    const unpaid = !this.cursor && this.quote?.affordable === false;
    const refused = this.refused ? 'shape' : unpaid ? 'money' : null;
    this.el.help.say(...roadHelp(this.mode, stage, this.roadClass, refused, this.quote, this.land));
  }
}
