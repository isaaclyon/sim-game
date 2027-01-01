// Schools, crosswalks and public spaces share the roadside placement tool (ADRs 0055, 0082).
import type { Spot } from './power-tools';
import { type FromWorker, ParkKind, type Prices, type ToWorker } from './protocol.ts';
import type { Tool } from './ui/catalog';
import type { HintLine } from './ui/hint-line';
import { shortText } from './ui/hints';

type Site = Extract<Tool, { kind: 'park' | 'school' | 'crosswalk' | 'railStation' }>;
export const REASONS = [
  '',
  'Move closer to a road.',
  'Outside the map.',
  'The site is partly in the water.',
  'The site overlaps a road.',
  'Not enough money.',
  'Another public space or service is in the way.',
  'A beach goes on a sandy shore of the sea.',
];
const CROSSWALK = [
  '',
  'Move closer to a road.',
  'Pedestrian streets have no traffic.',
  'Too near a junction or road end.',
  'Not on a bridge.',
  'Too near another crosswalk.',
  'Too near a bus stop.',
  'Not enough money.',
  'Past the edge of the map.',
];
const RAIL_STATION = [
  '',
  'Move closer to the railway.',
  'Too near another station or the edge of the map.',
  'A road is in the way.',
  'The land is too rough or wet here.',
  'Something else the town built is in the way.',
  'Not enough money.',
];
const NAMES = ['Primary school', 'High school'];

/** What the tools draw on; `Renderer` implements it. */
export interface SchoolView {
  setPlantPreview(outline: Float32Array, ok: boolean, stripes?: boolean): void;
  setSchools(schools: Float32Array): void;
}

export class SchoolTools {
  /** The school or public space being placed; null while the tool is put away. */
  tool: Site | null = null;
  private at: Spot | null = null;
  private wanted = false;
  private inFlight = false;
  private revision = 0;
  /** The latest preview said the city cannot pay. */
  private short = false;
  /** The sim's prices, for the hint; null until the first city starts. */
  prices: Prices | null = null;
  private readonly send: (msg: ToWorker) => void;
  private readonly draw: SchoolView;
  private readonly help: HintLine;
  private readonly stop: () => void;

  constructor(send: (msg: ToWorker) => void, draw: SchoolView, help: HintLine, stop: () => void) {
    this.send = send;
    this.draw = draw;
    this.help = help;
    this.stop = stop;
  }

  get active() {
    return this.tool !== null;
  }

  /** Picks the school to place, or puts the tool away; `Toolbox.use` stops the others first. */
  set(kind: Site | null) {
    const was = this.active;
    this.tool = kind;
    this.inFlight = this.short = false;
    if (was || kind !== null) this.clearPreview();
    if (kind !== null) this.showHelp();
    else if (was) this.help.clear();
  }

  /** A pointer release on the canvas while the tool is on. */
  release(button: number, still: boolean, p: Spot | null) {
    if (button === 2) this.stop();
    else if (button === 0 && still && p && this.tool !== null) {
      if (this.tool.kind === 'railStation') this.send({ type: 'placeRailStation', x: p.x, y: p.z });
      else if (this.tool.kind === 'crosswalk')
        this.send({ type: 'placeCrosswalk', x: p.x, y: p.z });
      else if (this.tool.kind === 'park')
        this.send({ type: 'placePark', kind: this.tool.park, x: p.x, y: p.z });
      else this.send({ type: 'placeSchool', kind: this.tool.school, x: p.x, y: p.z });
      this.revision++;
      this.inFlight = false;
      this.hover(p);
    }
  }

  /** The cursor is over `p`, or off the ground. */
  hover(p: Spot | null) {
    this.at = p;
    this.wanted = true;
    this.ask();
  }

  /** Handles school messages and park previews; true means `msg` was one of them. */
  receive(msg: FromWorker): msg is Extract<
    FromWorker,
    {
      type: 'schools' | 'schoolPreview' | 'parkPreview' | 'crosswalkPreview' | 'railStationPreview';
    }
  > {
    if (msg.type === 'schools') {
      this.draw.setSchools(msg.schools);
      return true;
    }
    if (msg.type === 'railStationPreview') {
      this.inFlight = false;
      if (msg.revision === this.revision && this.at && this.tool?.kind === 'railStation') {
        this.draw.setPlantPreview(msg.outline, msg.reason === 0);
        this.showHelp(RAIL_STATION[msg.reason]);
      }
      this.ask();
      return true;
    }
    if (msg.type === 'parkPreview' || msg.type === 'crosswalkPreview') {
      this.inFlight = false;
      const expected = msg.type === 'parkPreview' ? 'park' : 'crosswalk';
      if (msg.revision === this.revision && this.at && this.tool?.kind === expected) {
        this.draw.setPlantPreview(msg.outline, msg.reason === 0, msg.type === 'crosswalkPreview');
        this.showHelp((msg.type === 'parkPreview' ? REASONS : CROSSWALK)[msg.reason]);
      }
      this.ask();
      return true;
    }
    if (msg.type !== 'schoolPreview') return false;
    this.inFlight = false;
    if (msg.revision === this.revision && this.at && this.tool?.kind === 'school') {
      this.draw.setPlantPreview(msg.outline, msg.ok);
      if (this.short === msg.affordable) {
        this.short = !msg.affordable;
        this.showHelp();
      }
    }
    this.ask();
    return true;
  }

  private ask() {
    if (!this.wanted || this.inFlight || this.tool === null) return;
    const p = this.at;
    if (!p) {
      if (this.tool.kind !== 'school') this.showHelp();
      return this.clearPreview();
    }
    this.wanted = false;
    this.inFlight = true;
    if (this.tool.kind === 'railStation')
      this.send({ type: 'previewRailStation', x: p.x, y: p.z, revision: this.revision });
    else if (this.tool.kind === 'crosswalk')
      this.send({ type: 'previewCrosswalk', x: p.x, y: p.z, revision: this.revision });
    else if (this.tool.kind === 'park')
      this.send({
        type: 'previewPark',
        kind: this.tool.park,
        x: p.x,
        y: p.z,
        revision: this.revision,
      });
    else
      this.send({
        type: 'previewSchool',
        kind: this.tool.school,
        x: p.x,
        y: p.z,
        revision: this.revision,
      });
  }

  private showHelp(reason = '') {
    if (this.tool === null) return;
    if (this.tool.kind === 'railStation')
      return this.help.say(
        reason,
        reason ? '' : 'Click beside the railway. Then lead a street to its door.',
      );
    if (this.tool.kind === 'crosswalk')
      return this.help.say(
        reason,
        reason ? '' : 'Click a road between junctions. People press the button to cross.',
      );
    if (this.tool.kind === 'park')
      return this.help.say(
        reason,
        reason
          ? ''
          : this.tool.park === ParkKind.Beach
            ? 'Click by the sea, near a road.'
            : 'Click beside a road. Clears buildings.',
      );
    const short = shortText(
      NAMES[this.tool.school],
      this.prices?.schools[this.tool.school],
      !this.short,
    );
    this.help.say(short, 'Click beside a road.');
  }

  private clearPreview() {
    this.revision++;
    this.wanted = false;
    this.draw.setPlantPreview(new Float32Array(), true);
  }
}
