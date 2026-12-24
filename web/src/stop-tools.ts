// Bus lines (ADR 0078). The sim plans a closed route after each click.
import type { Spot } from './power-tools';
import type { FromWorker, Prices, ToWorker } from './protocol';
import { BUS_HINT, VIA_BUTTON } from './ui/bus-buttons';
import type { HintLine } from './ui/hint-line';
import { lineName, stopHelp } from './ui/hints';

/** What the tool draws on; `Renderer` implements it. */
export interface StopView {
  setPlantPreview(outline: Float32Array, ok: boolean): void;
  transit: {
    set(stops: Float32Array, routes: Float32Array, vias: Float32Array): void;
    preview(way?: Float32Array, start?: number, end?: number, walk?: Float32Array): void;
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
  private refused = false;
  private held = false;
  private short = false;
  private joins: number | null = null;
  /** The sim's prices, for the hint; null until the first city starts. */
  prices: Prices | null = null;
  private readonly send: (msg: ToWorker) => void;
  private readonly draw: StopView;
  private readonly help: HintLine;
  private readonly stop: () => void;

  constructor(send: (msg: ToWorker) => void, draw: StopView, help: HintLine, stop: () => void) {
    this.send = send;
    this.draw = draw;
    this.help = help;
    this.stop = stop;
  }

  /** Switches the tool on or off; `Toolbox.use` puts the others away first. */
  set(on: boolean) {
    const was = this.active;
    this.active = on;
    this.refused = this.held = this.inFlight = this.placing = this.short = false;
    this.joins = null;
    this.setLine(null);
    this.clearPreview();
    if (!on && was) this.help.clear();
  }

  finish() {
    if (this.line === null) return false;
    this.set(true);
    this.hover(this.at);
    return true;
  }

  press(button: number, p: Spot | null) {
    if (this.line !== null && button === VIA_BUTTON) {
      this.held = true;
      this.revision++;
      this.hover(p);
    }
  }

  release(button: number, still: boolean, p: Spot | null) {
    if (this.held) {
      this.held = false;
      this.revision++;
      this.hover(p);
    }
    if (!still || !this.active || this.placing || (button !== 0 && button !== 2)) return;
    if (this.line === null && button === 2) return this.stop();
    if (!p) return;
    this.placing = true;
    const via = this.line !== null && button === VIA_BUTTON;
    this.send({ type: 'placeStop', line: this.line, x: p.x, y: p.z, ...(via ? { via } : {}) });
  }

  /** The cursor is over `p`, or off the ground. */
  hover(p: Spot | null) {
    this.refused = false;
    this.at = p;
    this.wanted = true;
    this.ask();
  }

  /** Handles the bus stop messages; true means `msg` was one of them. */
  receive(
    msg: FromWorker,
  ): msg is Extract<FromWorker, { type: 'transit' | 'stopPreview' | 'stopPlaced' }> {
    if (msg.type === 'transit') {
      this.draw.transit.set(msg.stops, msg.routes, msg.vias);
      if (this.active) {
        this.revision++;
        this.hover(this.at);
      }
      return true;
    }
    if (msg.type === 'stopPlaced') {
      // Put away or started again meanwhile: the line drawn then is over.
      if (!this.placing) return true;
      this.placing = false;
      if (msg.finished) {
        this.finish();
        return true;
      }
      if (msg.line !== null) this.setLine(msg.line);
      this.revision++;
      this.inFlight = false;
      this.hover(this.at);
      this.refused = msg.line === null;
      return true;
    }
    if (msg.type !== 'stopPreview') return false;
    this.inFlight = false;
    if (msg.revision === this.revision && this.at && this.active) {
      this.draw.setPlantPreview(msg.outline, msg.ok);
      this.draw.transit.preview(msg.way, msg.start, msg.end, msg.walk);
      this.short = !msg.affordable;
      this.joins = msg.joins;
      if (msg.closes) this.help.say('Click to finish the line.', BUS_HINT);
      else if (msg.uncrossed)
        this.help.say('Add a crosswalk within 100 m, so people can reach this platform.');
      else if (msg.unreachable) this.help.say('No bus route there and back.');
      else if (msg.affordable && (this.refused || (!msg.ok && this.held)))
        this.help.say('Choose a road buses can use, away from other points.');
      else this.showHelp();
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
    this.send({
      type: 'previewStop',
      via: this.held,
      line: this.line,
      x: p.x,
      y: p.z,
      revision: this.revision,
    });
  }

  private showHelp() {
    const joins = this.joins !== null && this.joins !== this.line ? lineName(this.joins) : null;
    const line = this.line === null ? null : lineName(this.line);
    this.help.say(...stopHelp(line, joins, this.prices?.stop, !this.short));
  }

  private clearPreview() {
    this.revision++;
    this.wanted = false;
    this.draw.transit.preview();
    this.draw.setPlantPreview(new Float32Array(), true);
  }
}
