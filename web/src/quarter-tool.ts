// Laying out a quarter (ADR 0108): the player clicks round some land, then looks at what the sim would
// build there as the kind picked, asks for other versions or kinds, and builds one. This module keeps
// the corners and draws the answers; it plans nothing.
import {
  type FromWorker,
  type QuarterKind,
  type QuarterMessage,
  type QuarterPreview,
  QuarterRefusal,
  type ToWorker,
} from './protocol';
import type { Corner, QuarterLayer } from './quarter-layer';
import { dollars } from './ui/figures';
import type { HintLine } from './ui/hint-line';
import { Readout, type Screen } from './ui/readout';

interface Drawing {
  metresPerPixel(clientX: number, clientY: number): number;
  setZoningVisible(visible: boolean): void;
  ground: { quarters: QuarterLayer };
}

/** A click this near the first corner closes the outline, in screen pixels. */
const CLOSE_PX = 14;
/** While the town grows, the plan is made again at most this often. */
const AGAIN_MS = 2000;

const DRAW =
  'Click round the land to fill. Click the first corner again, or press Enter, to close.';
const PLANNED =
  'Enter builds it all now. G lets developers build it block by block as the town needs it. K makes another version.';
const REFUSALS: Record<QuarterRefusal, string> = {
  [QuarterRefusal.None]: '',
  [QuarterRefusal.Outline]: 'That outline encloses no land.',
  [QuarterRefusal.Small]: 'Too small: leave room for a block or two.',
  [QuarterRefusal.Large]: 'Too large to lay out in one go.',
  [QuarterRefusal.Era]: 'The town does not know how to build this yet.',
  [QuarterRefusal.Room]: 'No room here for a block between what stands, water and steep ground.',
  [QuarterRefusal.Shore]: 'This belongs on a shore. Outline land beside a river or the sea.',
  [QuarterRefusal.Apart]: 'To grow bit by bit it needs a street that leads to it.',
  [QuarterRefusal.Taken]: 'This meets another growing area, or the town has eight already.',
};

export class QuarterTool {
  kind: QuarterKind | null = null;
  private corners: Corner[] = [];
  private closed = false;
  private seed = 0;
  private plan: QuarterPreview | null = null;
  private cursor: Corner | null = null;
  private screen: Screen = { clientX: 0, clientY: 0 };
  /** What the last click came to, if there is something to say about it. */
  private news = '';
  // One question in flight, about the latest outline, kind and version only.
  private revision = 0;
  private wanted = false;
  private inFlight = false;
  private building = false;
  /** Another kind or version is asked for and not yet on screen: not what the player would build. */
  private unseen = false;
  private askedAt = 0;
  private readonly send: (msg: ToWorker) => void;
  private readonly draw: Drawing;
  private readonly hint: HintLine;
  private readonly readout: Readout;
  /** Hears whenever there is a plan to build, or no longer. */
  private readonly changed: () => void;

  constructor(
    send: (msg: ToWorker) => void,
    draw: Drawing,
    el: { hint: HintLine; readout: HTMLElement },
    changed: () => void,
  ) {
    this.send = send;
    this.draw = draw;
    this.hint = el.hint;
    this.readout = new Readout(el.readout);
    this.changed = changed;
  }

  get active() {
    return this.kind !== null;
  }

  /** Whether an outline is closed, so that there are versions of it to look at. */
  get planned() {
    return this.closed;
  }

  /** Another kind keeps the outline; none drops it. */
  set(kind: QuarterKind | null) {
    if (kind === this.kind) return;
    const was = this.kind;
    this.kind = kind;
    this.news = '';
    if (kind === null) this.drop();
    if (was === null || kind === null) this.draw.setZoningVisible(kind !== null);
    if (this.closed) this.askNew();
    if (kind !== null) this.show();
  }

  /** City replacement also releases the old city's pending request. */
  reset() {
    this.inFlight = false;
    this.set(null);
  }

  hover(point: Corner | null, at: Screen) {
    this.cursor = point;
    this.screen = at;
    this.show();
  }

  click(point: Corner) {
    if (this.closed || this.building) return;
    this.news = '';
    const { corners } = this;
    const near = (c?: Corner) => !!c && this.near(c, point);
    // Clicking the last corner twice closes it as well, as a double click does.
    if (corners.length > 2 && (near(corners[0]) || near(corners.at(-1)))) return this.close();
    if (!near(corners.at(-1))) corners.push({ x: point.x, z: point.z });
    this.show();
  }

  /** Enter: closes the outline, then builds what is shown. */
  enter() {
    if (this.closed) this.build();
    else if (this.corners.length > 2) this.close();
  }

  another() {
    if (!this.closed || this.building) return;
    this.seed = (this.seed + 1) >>> 0;
    this.news = '';
    this.askNew();
  }

  build() {
    const { plan } = this;
    if (plan?.refusal !== 0 || !plan.affordable || this.unseen || this.building) return;
    this.building = true;
    this.send({ type: 'layOut', ...this.question(), cost: plan.cost });
  }

  /** G: leaves the land to developers, who build the plan shown a block at a time (ADR 0119). */
  grow() {
    const { plan } = this;
    if (plan?.refusal !== 0 || this.unseen || this.building) return;
    if (plan.growth !== 0) {
      this.news = REFUSALS[plan.growth];
      return this.show();
    }
    this.building = true;
    this.send({ type: 'growArea', ...this.question() });
  }

  /** Esc: drops the plan, or takes back the last corner; false if there is neither. */
  back(): boolean {
    if (this.kind === null || this.corners.length === 0) return false;
    if (this.closed) this.drop();
    else this.corners.pop();
    this.news = '';
    this.show();
    return true;
  }

  receive(msg: FromWorker): msg is QuarterMessage {
    if (msg.type === 'roads') this.again(true);
    else if (msg.type === 'buildings' && !msg.paintOnly) this.again(false);
    if (msg.type === 'quarterBuilt') {
      this.building = false;
      if (msg.revision !== this.revision) return true;
      this.drop();
      if (this.kind !== null) this.show();
      return true;
    }
    if (msg.type !== 'quarterPreview') return false;
    if (msg.retry) this.building = false;
    else this.inFlight = false;
    if (msg.revision === this.revision && this.closed) {
      this.plan = msg;
      this.unseen = false;
      this.news = msg.retry ? 'The town changed under this plan. Here it is made again.' : '';
      this.draw.ground.quarters.setPlan(msg);
      this.show();
    }
    this.askNow();
    return true;
  }

  private near(a: Corner, b: Corner) {
    const { clientX, clientY } = this.screen;
    const reach = Math.max(6, CLOSE_PX * this.draw.metresPerPixel(clientX, clientY));
    return Math.hypot(a.x - b.x, a.z - b.z) < reach;
  }

  private close() {
    this.closed = true;
    this.seed = Math.floor(Math.random() * 2 ** 32);
    this.askNew();
    this.changed();
    this.show();
  }

  private drop() {
    const was = this.closed;
    this.revision++;
    this.corners = [];
    this.closed = this.wanted = this.building = false;
    this.plan = null;
    this.draw.ground.quarters.setPlan(null);
    this.draw.ground.quarters.setOutline([], null, false, false);
    this.readout.hide();
    if (was) this.changed();
  }

  /** The city changed under the plan. */
  private again(now: boolean) {
    if (!this.closed || this.building) return;
    if (now || performance.now() - this.askedAt > AGAIN_MS) this.ask();
  }

  private askNew() {
    this.unseen = true;
    this.ask();
  }

  private ask() {
    this.revision++;
    this.wanted = true;
    this.askNow();
  }

  private askNow() {
    if (!this.wanted || this.inFlight || this.kind === null) return;
    this.wanted = false;
    this.inFlight = true;
    this.askedAt = performance.now();
    this.send({ type: 'previewQuarter', ...this.question() });
  }

  private question() {
    const { seed, revision } = this;
    const outline = this.corners.flatMap((c) => [c.x, c.z]);
    return { kind: this.kind ?? 0, outline, seed, revision };
  }

  private show() {
    if (this.kind === null) return;
    const { plan, closed, corners } = this;
    const why = plan ? REFUSALS[plan.refusal] : '';
    this.draw.ground.quarters.setOutline(corners, this.cursor, closed, why !== '');
    this.hint.say(why || this.news, closed ? (why ? '' : PLANNED) : DRAW);
    if (!closed || !plan) return this.readout.hide();
    if (why) return this.readout.refuse(this.screen, why);
    const { cost, affordable } = plan;
    const streets = `${(plan.length / 1000).toFixed(1)} km of streets`;
    const title = affordable ? dollars(cost) : `Not enough money: ${dollars(cost)}`;
    this.readout.show(this.screen, title, streets, { cost, affordable });
  }
}
