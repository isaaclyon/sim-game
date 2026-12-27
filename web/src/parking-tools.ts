// Roadside placement tool for public surface parking lots and multi-storey garages (ADR 0097).
import type { Spot } from './power-tools';
import type { FromWorker, GarageKind, ToWorker } from './protocol';
import type { HintLine } from './ui/hint-line';

export interface GaragePreviewTarget {
  setPlantPreview(outline: Float32Array, ok: boolean): void;
}

const COSTS = [800, 6000];
const NAMES = ['Surface parking lot', 'Parking garage'];

export class ParkingTools {
  tool: GarageKind | null = null;
  private at: Spot | null = null;
  private wanted = false;
  private inFlight = false;
  private revision = 0;
  private readonly send: (msg: ToWorker) => void;
  private readonly draw: GaragePreviewTarget;
  private readonly help: HintLine;
  private readonly stop: () => void;

  constructor(
    send: (msg: ToWorker) => void,
    draw: GaragePreviewTarget,
    help: HintLine,
    stop: () => void,
  ) {
    this.send = send;
    this.draw = draw;
    this.help = help;
    this.stop = stop;
  }

  get active() {
    return this.tool !== null;
  }

  set(kind: GarageKind | null) {
    const was = this.active;
    this.tool = kind;
    this.inFlight = false;
    if (was || kind !== null) this.draw.setPlantPreview(new Float32Array(0), true);
    if (kind !== null)
      this.help.say(
        '',
        `Click beside a road to place a ${NAMES[kind].toLowerCase()} ($${COSTS[kind].toLocaleString()}).`,
      );
    else if (was) this.help.clear();
  }

  hover(p: Spot | null) {
    this.at = p;
    this.wanted = true;
    this.ask();
  }

  release(button: number, still: boolean, p: Spot | null) {
    if (button === 2) this.stop();
    else if (button === 0 && still && p && this.tool !== null) {
      this.send({ type: 'placeGarage', kind: this.tool, x: p.x, y: p.z });
      this.revision++;
      this.inFlight = false;
      this.hover(p);
    }
  }

  receive(msg: FromWorker): msg is Extract<FromWorker, { type: 'garagePreview' }> {
    if (msg.type !== 'garagePreview') return false;
    if (msg.revision !== this.revision || this.tool !== msg.kind) return true;
    this.inFlight = false;
    this.draw.setPlantPreview(msg.points, msg.ok);
    if (!msg.affordable && msg.points.length > 0) {
      this.help.say(`Need $${COSTS[msg.kind].toLocaleString()} to build.`);
    } else if (!msg.ok && msg.points.length > 0) {
      this.help.say('Move beside a clear road.');
    } else {
      this.help.say('', `Click beside a road to place a ${NAMES[msg.kind].toLowerCase()}.`);
    }
    this.ask();
    return true;
  }

  private ask() {
    if (this.tool === null || !this.wanted || this.inFlight) return;
    this.wanted = false;
    if (!this.at) {
      this.draw.setPlantPreview(new Float32Array(0), true);
      return;
    }
    this.inFlight = true;
    this.revision++;
    this.send({
      type: 'previewGarage',
      kind: this.tool,
      x: this.at.x,
      y: this.at.z,
      revision: this.revision,
    });
  }
}
