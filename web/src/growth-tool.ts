// The card of a growth area (ADR 0119): what its developers ask to build next, which the player allows
// or puts off. The sim picks and prices it; this shows it.
import type { GrowthLayer } from './growth-layer';
import {
  type FromWorker,
  GrowthAnswer,
  type GrowthArea,
  type GrowthMessage,
  type ToWorker,
} from './protocol';
import { h } from './ui/dom';
import { dollars } from './ui/figures';
import {
  againstTexts,
  areaText,
  builtText,
  costText,
  growthTitle,
  nextReserve,
  planText,
  reasonText,
  waitText,
} from './ui/growth-words';
import { put } from './ui/signs';

interface Actions {
  showPoint(x: number, y: number, within: number): void;
  /** The card goes up: whatever else is on that side goes away. */
  opened(): void;
  /** The areas changed. */
  changed(areas: GrowthArea[]): void;
}

export class GrowthTool {
  private areas: GrowthArea[] = [];
  private reserve = 0;
  private area: GrowthArea | null = null;
  /** The proposal last answered: its buttons wait for the next. */
  private answered: number | null = null;
  private readonly send: (msg: ToWorker) => void;
  private readonly layer: GrowthLayer;
  private readonly byId: (id: string) => HTMLElement;
  private readonly actions: Actions;

  constructor(
    send: (msg: ToWorker) => void,
    draw: { ground: { growth: GrowthLayer } },
    byId: (id: string) => HTMLElement,
    actions: Actions,
  ) {
    this.send = send;
    this.layer = draw.ground.growth;
    this.byId = byId;
    this.actions = actions;
    byId('growth-close').onclick = () => this.close();
    byId('growth-yes').onclick = () => this.answer(GrowthAnswer.Yes);
    byId('growth-later').onclick = () => this.answer(GrowthAnswer.Later);
    byId('growth-ask').onclick = () => this.letGrow(false);
    byId('growth-steady').onclick = () => this.letGrow(true);
    byId('reserve-less').onclick = () => this.keep(-1);
    byId('reserve-more').onclick = () => this.keep(1);
    byId('growth-drop').onclick = () => this.answer(GrowthAnswer.Drop);
  }

  get open() {
    return this.area !== null;
  }

  show(area: GrowthArea) {
    this.actions.opened();
    this.area = area;
    this.answered = null;
    this.layer.pick(area.id);
    this.byId('growth-card').hidden = false;
    const { outline, proposal } = area;
    this.actions.showPoint(...(proposal?.at ?? [outline[0], outline[1]]), 480);
    this.write();
  }

  close() {
    if (!this.area) return;
    this.area = null;
    this.layer.pick(null);
    this.byId('growth-card').hidden = true;
  }

  receive(msg: FromWorker): msg is GrowthMessage {
    if (msg.type !== 'growth') return false;
    this.areas = msg.areas;
    this.reserve = msg.reserve;
    this.layer.set(msg.areas);
    this.actions.changed(msg.areas);
    if (this.area) {
      const { id } = this.area;
      const now = this.areas.find((a) => a.id === id);
      if (!now) this.close();
      else {
        this.area = now;
        this.write();
      }
    }
    return true;
  }

  private letGrow(steady: boolean) {
    const { area } = this;
    if (area && (area.steady !== null) !== steady)
      this.send({ type: 'letGrow', area: area.id, steady });
  }

  private keep(way: -1 | 1) {
    const dollars = nextReserve(this.reserve, way);
    if (dollars !== this.reserve) this.send({ type: 'keepReserve', dollars });
  }

  private answer(answer: GrowthAnswer) {
    const { area } = this;
    if (!area) return;
    this.send({ type: 'answerArea', area: area.id, phase: area.phase, answer });
    this.answered = area.phase;
    this.write();
  }

  private write() {
    const { area, byId } = this;
    if (!area) return;
    const p = area.proposal;
    put(byId('growth-title'), growthTitle(area));
    put(byId('growth-sub'), areaText(area));
    put(byId('growth-why'), p ? reasonText(p) : waitText(area));
    put(byId('growth-plan'), p ? planText(p) : '');
    put(byId('growth-cost'), p ? costText(p) : '');
    const strains = againstTexts(area, this.reserve);
    byId('growth-strain').hidden = strains.length === 0;
    byId('growth-strain').replaceChildren(...strains.map((s) => h('li', {}, s)));
    byId('growth-ask').setAttribute('aria-pressed', String(!area.steady));
    byId('growth-steady').setAttribute('aria-pressed', String(area.steady !== null));
    byId('growth-own').hidden = !area.steady;
    put(byId('growth-built'), builtText(area));
    put(byId('reserve-words'), `Keeps ${dollars(this.reserve)} in the bank`);
    for (const [id, way] of [
      ['reserve-less', -1],
      ['reserve-more', 1],
    ] as const)
      (byId(id) as HTMLButtonElement).disabled = nextReserve(this.reserve, way) === this.reserve;
    const waiting = this.answered === area.phase;
    const yes = byId('growth-yes') as HTMLButtonElement;
    yes.hidden = byId('growth-later').hidden = !p;
    yes.disabled = waiting || !p?.affordable;
    (byId('growth-later') as HTMLButtonElement).disabled = waiting;
  }
}
