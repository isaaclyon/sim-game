// The road, grid, upgrade and bulldoze tools: clicked points, sim-owned previews and drawing
// guides (ADR 0038). Grid lays whole blocks from a first edge and an area (ADR 0049); upgrade
// clicks a road to give it the chosen class (ADR 0050).
// The sim guides and plans every point; this module only keeps the clicks, asks one question at
// a time about the latest cursor position, and draws the answers.

import { type FromWorker, LandRefusal, RoadClass, Snap, type ToWorker } from './protocol';
import type { Drawing, Ground } from './road-drawing';
import type { HintLine } from './ui/hint-line';
import {
  aroundText,
  blocked,
  LAND_REFUSALS,
  losses,
  type Quote,
  quoteText,
  roadCount,
  roadHelp,
} from './ui/hints';
import { Readout } from './ui/readout';

export type RoadMode = 'straight' | 'curve' | 'continuous' | 'grid' | 'upgrade' | 'bulldoze' | null;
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
    else if (this.clicked.length < (this.needsControl() || this.mode === 'grid' ? 2 : 1))
      this.clicked.push({ ...p, snap: this.flags() });
    else if (this.mode === 'grid') {
      this.pendingBuild = id;
      this.pendingQuote = this.quote;
      this.send({ type: 'buildGrid', id, ...warning, ...this.gridQuestion(p) });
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
      msg.type === 'gridPreview'
    ) {
      this.inFlight = false;
      if (msg.revision === this.revision && this.cursor) {
        const lost = msg.type === 'gridPreview' ? msg.lost : msg.clearance;
        this.shown = lost && lost[0] > 0 ? lost : undefined;
        if (msg.type === 'roadPreview' && this.drawing) this.showRoad(msg);
        if (msg.type === 'bulldozePreview' && this.mode === 'bulldoze') this.showBulldoze(msg);
        if (msg.type === 'roadClassPreview' && this.mode === 'upgrade') this.showUpgrade(msg);
        if (msg.type === 'gridPreview' && this.mode === 'grid') this.showGrid(msg);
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
      if (this.mode === 'grid' && msg.success) this.clicked = [];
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

  /** What a click would remove; a sign only if a road takes buildings or crossings with it. */
  private showBulldoze(msg: Extract<FromWorker, { type: 'bulldozePreview' }>) {
    const { clearance, crosswalksLost } = losses(msg.clearance);
    this.draw.setBulldozePreview(msg.segment);
    this.draw.setCutOff(undefined, msg.clearance);
    if (!msg.clearance?.length || !this.screen) return this.readout.hide();
    const direct =
      crosswalksLost &&
      msg.segment.length === 10 &&
      msg.segment[0] === msg.segment[8] &&
      msg.segment[1] === msg.segment[9];
    if (direct) return this.readout.hide();
    this.readout.show(this.screen, 'Remove this road', '', {
      cost: null,
      affordable: true,
      clearance,
      crosswalksLost,
    });
  }

  /** The road a click would change, at its new class's width, and its price. */
  private showUpgrade(msg: Extract<FromWorker, { type: 'roadClassPreview' }>) {
    const barred = (msg.clearance?.[0] ?? 0) < 0;
    this.draw.setUpgradePreview(msg.segment, msg.affordable && !barred, this.roadClass);
    this.draw.setCutOff(msg.cutOff, msg.clearance, barred);
    this.quote =
      msg.segment.length > 0
        ? {
            cost: msg.cost,
            affordable: msg.affordable,
            ...losses(msg.clearance),
            cutOff: msg.cutOff?.[0],
          }
        : null;
    if (msg.from === null || !this.screen) this.readout.hide();
    else this.readout.upgrade(this.screen, msg.from, this.roadClass, this.quote);
    this.updateHelp();
  }

  /** A tool that draws roads from clicked points. */
  private get drawing() {
    return this.roadMode && this.mode !== 'upgrade';
  }

  private showRoad(msg: Extract<FromWorker, { type: 'roadPreview' }>) {
    const pts = msg.points;
    const at = (i: number): Ground => ({ x: pts[2 * i], z: pts[2 * i + 1] });
    const n = pts.length / 2;
    if (n === 0) {
      this.draw.setPreview(null, null, null);
      this.draw.setGuides(null);
      this.draw.setAngles(null);
      this.refused = true;
      this.land = LandRefusal.None;
      this.quote = null;
      this.readout.hide();
      this.updateHelp();
      return;
    }
    if (!this.planAsked && n === 2) {
      // A curve's control guide, not a road. Only the sim evaluates the actual Bézier curve.
      this.draw.setPreview(new Float32Array([pts[0], pts[1], 0, pts[2], pts[3], -1]), at(0), at(1));
    } else
      this.draw.setPreview(
        msg.stops,
        n > 1 ? at(0) : null,
        at(n - 1),
        this.roadClass,
        msg.reclass,
        msg.land.bridges,
      );
    this.draw.setCutOff(msg.cutOff, msg.clearance, (msg.clearance?.[0] ?? 0) < 0);
    this.draw.setGuides(msg.guides);
    this.draw.setAngles(msg.angles);
    this.land = msg.land.refusal;
    this.refused = this.planAsked && msg.stops.length === 0 && (n > 1 || this.land > 0);
    this.quote =
      this.planAsked && n > 1 && !this.refused
        ? {
            cost: msg.cost,
            affordable: msg.affordable,
            changes: roadCount(msg.reclass),
            ...losses(msg.clearance),
            cutOff: msg.cutOff?.[0],
            bridge: msg.land.cost,
          }
        : null;
    this.showReadout(this.planAsked && (n > 1 || this.land) ? '' : null, msg.length, msg.angle);
    this.updateHelp();
  }

  /** The grid the sim would build: its new legs, the edges it leaves out, guides and price. */
  private showGrid(msg: Extract<FromWorker, { type: 'gridPreview' }>) {
    const edge = msg.points;
    const planned = msg.roads.length > 0;
    this.draw.setGridPreview(msg.roads, msg.dropped, edge, msg.affordable, this.roadClass);
    this.draw.setCutOff(undefined, joined(msg.lost, msg.clearance));
    this.draw.setGuides(msg.guides);
    this.draw.setAngles(msg.angles);
    this.refused = !planned;
    this.land = LandRefusal.None;
    const { clearance } = msg;
    if (planned)
      this.quote = {
        cost: msg.cost,
        affordable: msg.affordable,
        ...losses(msg.lost),
        ...(clearance ? { around: aroundText(clearance) } : {}),
      };
    // Pieces are in the way of every road the grid would add.
    else this.quote = clearance ? { cost: null, affordable: true, clearance: clearance[0] } : null;
    const blocks = `${Math.abs(msg.cols)} × ${Math.abs(msg.rows)} blocks`;
    this.showReadout(edge.length === 4 ? (msg.cols ? blocks : '') : null, msg.length, msg.angle);
    this.updateHelp();
  }

  /** A sign by the cursor: `title`, or the length for an empty one, then price and angle. Null
   * hides it. */
  private showReadout(title: string | null, length: number, angle: number) {
    if (title === null || !this.screen) return this.readout.hide();
    if (this.refused && this.land)
      return this.readout.refuse(this.screen, LAND_REFUSALS[this.land]);
    const metres = `${Math.round(length)} m`;
    const degrees = Number.isNaN(angle) ? '' : `${Math.round(angle)}°`;
    const about = [quoteText(this.quote), title ? metres : '', degrees].filter(Boolean).join(', ');
    this.readout.show(this.screen, title || metres, about, this.quote);
  }

  private needsControl() {
    return (
      this.mode === 'curve' ||
      (this.mode === 'continuous' && this.clicked[0]?.snap !== Snap.Continue)
    );
  }

  private flags() {
    return this.shift ? 0 : this.snap;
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
    const n = this.clicked.length;
    const stage =
      this.mode === 'grid'
        ? (['gridStart', 'edge', 'area'] as const)[n]
        : !n
          ? 'start'
          : this.needsControl() && n === 1
            ? 'control'
            : 'end';
    // The sign by the cursor says what is too dear, until the click that is refused for it.
    const unpaid = !this.cursor && this.quote?.affordable === false;
    const refused = this.refused ? 'shape' : unpaid ? 'money' : null;
    this.el.help.say(...roadHelp(this.mode, stage, this.roadClass, refused, this.quote, this.land));
  }
}

/** Both lists of `[count, n, x0, y0, …]` as one, counted as the first there is. */
function joined(a?: Float32Array, b?: Float32Array) {
  return a && b ? new Float32Array([...a, ...b.subarray(1)]) : (a ?? b);
}
