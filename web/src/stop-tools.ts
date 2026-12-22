// The bus line tool (ADR 0069): each click sets the line's next stop. A click on a stop that
// stands there takes up its line, and a right click ends the line being drawn. Like the fire
// station tool, it asks the sim where a stop would stand; it never decides that itself.
import type { Spot } from './power-tools';
import type { FromWorker, Prices, ToWorker } from './protocol';
import { lineName, stopHelpText } from './ui/hints';

/** What the tool draws on; `Renderer` implements it. */
export interface StopView {
  setPlantPreview(outline: Float32Array, ok: boolean): void;
  transit: {
    set(stops: Float32Array, routes: Float32Array): void;
    /** Shows one line's way brighter than the rest; null for none. */
    setDrawing(line: number | null): void;
  };
}

export class StopTools {
  /** The tool is on. */
  active = false;
  /** The line being drawn; null before its first stop. */
  line: number | null = null;
  private at: Spot | null = null;
  private wanted = false;
  private inFlight = false;
  private placing = false;
  private revision = 0;
  private short = false;
  private joins: number | null = null;
  /** The sim's prices, for the hint; null until the first city starts. */
  prices: Prices | null = null;
  private readonly send: (msg: ToWorker) => void;
  private readonly draw: StopView;
  private readonly help: HTMLElement;
  private readonly stop: () => void;

  constructor(send: (msg: ToWorker) => void, draw: StopView, help: HTMLElement, stop: () => void) {
    this.send = send;
    this.draw = draw;
    this.help = help;
    this.stop = stop;
  }

  /** Switches the tool on or off; `Toolbox.use` puts the others away first. */
  set(on: boolean) {
    const was = this.active;
    this.active = on;
    this.inFlight = this.placing = this.short = false;
    this.joins = null;
    this.setLine(null);
    this.clearPreview();
    if (!on && was) this.help.textContent = '';
  }

  /** A pointer release on the canvas while the tool is on. */
  release(button: number, still: boolean, p: Spot | null) {
    if (button === 2) {
      if (this.line === null) return this.stop();
      this.setLine(null);
      this.revision++;
      this.inFlight = false;
      this.hover(p);
    } else if (button === 0 && still && p && this.active && !this.placing) {
      this.placing = true;
      this.send({ type: 'placeStop', line: this.line, x: p.x, y: p.z });
    }
  }

  /** The cursor is over `p`, or off the ground. */
  hover(p: Spot | null) {
    this.at = p;
    this.wanted = true;
    this.ask();
  }

  /** Handles the bus stop messages; true means `msg` was one of them. */
  receive(
    msg: FromWorker,
  ): msg is Extract<FromWorker, { type: 'transit' | 'stopPreview' | 'stopPlaced' }> {
    if (msg.type === 'transit') {
      this.draw.transit.set(msg.stops, msg.routes);
      return true;
    }
    if (msg.type === 'stopPlaced') {
      // Put away or started again meanwhile: the line drawn then is over.
      if (!this.placing) return true;
      this.placing = false;
      if (msg.line !== null) this.setLine(msg.line);
      this.revision++;
      this.inFlight = false;
      this.hover(this.at);
      return true;
    }
    if (msg.type !== 'stopPreview') return false;
    this.inFlight = false;
    if (msg.revision === this.revision && this.at && this.active) {
      this.draw.setPlantPreview(msg.outline, msg.ok);
      this.short = !msg.affordable;
      this.joins = msg.joins;
      this.showHelp();
    }
    this.ask();
    return true;
  }

  private setLine(line: number | null) {
    this.line = line;
    this.draw.transit.setDrawing(line);
    if (this.active) this.showHelp();
  }

  private ask() {
    if (!this.wanted || this.inFlight || !this.active) return;
    const p = this.at;
    if (!p) return this.clearPreview();
    this.wanted = false;
    this.inFlight = true;
    this.send({ type: 'previewStop', line: this.line, x: p.x, y: p.z, revision: this.revision });
  }

  private showHelp() {
    const joins = this.joins !== null && this.joins !== this.line ? lineName(this.joins) : null;
    const line = this.line === null ? null : lineName(this.line);
    const text = stopHelpText(line, joins, this.prices?.stop, !this.short);
    if (this.help.textContent !== text) this.help.textContent = text;
  }

  private clearPreview() {
    this.revision++;
    this.wanted = false;
    this.draw.setPlantPreview(new Float32Array(), true);
  }
}
