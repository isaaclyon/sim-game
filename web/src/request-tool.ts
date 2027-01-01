// A request from residents (ADR 0116): its card, the homes it is about, and the piece they propose,
// which the player can drag to a better spot, build or turn down. The sim counts who it would help.
import type { DragTool } from './district-tool';
import {
  Ask,
  type Citizen,
  type FromWorker,
  ParkKind,
  type Prices,
  type RequestHelp,
  type RequestMessage,
  type ResidentRequest,
  type ToWorker,
} from './protocol';
import type { RequestLayer } from './request-layer';
import { REASONS } from './school-tools';
import { h, press } from './ui/dom';
import { iconSvg } from './ui/icons';
import { helpText, requestText, requestTitle, thing } from './ui/request-words';
import { put } from './ui/signs';

interface Spot {
  x: number;
  z: number;
}
interface Drawing {
  setLeftDragPans(pans: boolean): void;
  ground: { requests: RequestLayer };
  renderer: { domElement: HTMLElement };
}
interface Actions {
  showPoint(x: number, y: number, within: number): void;
  pickCitizen(id: number): void;
  pickBuilding(id: number): void;
  /** The card goes up: whatever else is on that side goes away. */
  opened(): void;
}

const KINDS = [ParkKind.Pocket, ParkKind.Park, ParkKind.Plaza, ParkKind.Playground];
/** Metres outside the site that still take hold of it. */
const GRAB_M = 6;

export class RequestTool implements DragTool {
  prices: Prices | null = null;
  private request: ResidentRequest | null = null;
  private park: ParkKind = ParkKind.Pocket;
  private at: Spot | null = null;
  private help: RequestHelp | null = null;
  /** From the cursor to the middle of the site, while it is held. */
  private hold: Spot | null = null;
  private before: Spot | null = null;
  private over = false;
  // One question in flight, about the latest spot only.
  private wanted = false;
  private inFlight = false;
  private revision = 0;
  private readonly send: (msg: ToWorker) => void;
  private readonly draw: Drawing;
  private readonly byId: (id: string) => HTMLElement;
  private readonly actions: Actions;
  private readonly kinds: HTMLButtonElement[];

  constructor(
    send: (msg: ToWorker) => void,
    draw: Drawing,
    byId: (id: string) => HTMLElement,
    actions: Actions,
  ) {
    this.send = send;
    this.draw = draw;
    this.byId = byId;
    this.actions = actions;
    this.kinds = KINDS.map((park) => {
      const name = thing(Ask.Park, park);
      const button = h('button', { type: 'button' }, name[0].toUpperCase() + name.slice(1));
      button.onclick = () => this.pick(park);
      return button;
    });
    byId('request-kinds').append(...this.kinds);
    byId('request-close').onclick = () => this.close();
    byId('request-build').onclick = () => this.build();
    byId('request-later').onclick = () => {
      if (this.request) this.send({ type: 'notNow', id: this.request.id });
      this.close();
    };
    byId('request-full').onclick = () => {
      if (this.request?.full != null) this.actions.pickBuilding(this.request.full);
    };
  }

  get open() {
    return this.request !== null;
  }

  /** The cursor is on the site, or holds it: a press belongs to this tool. */
  get grabs() {
    return this.over || this.hold !== null;
  }

  show(r: ResidentRequest) {
    this.actions.opened();
    this.close();
    this.request = r;
    this.park = r.park;
    this.at = r.at && { x: r.at[0], z: r.at[1] };
    this.byId('request-people').replaceChildren();
    this.byId('request-card').hidden = false;
    this.send({ type: 'previewRequestPeople', id: r.id });
    if (r.at) this.actions.showPoint(...r.at, 480);
    this.write();
    this.refresh();
  }

  close() {
    if (!this.request) return;
    this.request = this.at = this.help = this.hold = null;
    this.revision++;
    this.wanted = false;
    this.setOver(false);
    this.byId('request-card').hidden = true;
    this.draw.ground.requests.set(null);
  }

  /** Another city: what the old one was asked is no longer awaited. */
  reset() {
    this.close();
    this.inFlight = false;
  }

  /** Each move of the cursor with no button down: whether it is on the site. */
  look(p: Spot | null) {
    if (!this.request || this.hold) return;
    this.setOver(!!p && !!this.help && within(p, this.help.outline));
  }

  press(p: Spot | null) {
    if (!p || !this.at) return;
    this.before = this.at;
    this.hold = { x: this.at.x - p.x, z: this.at.z - p.z };
    this.draw.renderer.domElement.style.cursor = 'grabbing';
  }

  hover(p: Spot | null, moved: boolean) {
    if (!this.hold || !p || !moved) return;
    this.at = { x: p.x + this.hold.x, z: p.z + this.hold.z };
    this.refresh();
  }

  release(p: Spot | null, moved: boolean): boolean {
    if (!this.hold) return true;
    this.hover(p, moved);
    this.hold = null;
    this.draw.renderer.domElement.style.cursor = 'grab';
    return true;
  }

  leave() {
    if (!this.hold) this.setOver(false);
  }

  /** Esc mid-drag puts it back where it was. */
  cancelDrag(): boolean {
    if (!this.hold) return false;
    this.hold = null;
    this.at = this.before;
    this.setOver(false);
    this.refresh();
    return true;
  }

  cameraMoved() {}

  receive(msg: FromWorker): msg is Exclude<RequestMessage, { type: 'requests' }> {
    if (msg.type === 'requests' && this.request) {
      const now = msg.open.find((r) => r.id === this.request?.id);
      // Met, or no longer wanted.
      if (!now) this.close();
      else {
        this.request = now;
        this.at ??= now.at && { x: now.at[0], z: now.at[1] };
        this.write();
        this.refresh();
      }
    } else if (msg.type === 'buildings' && this.request) this.refresh();
    else if (msg.type === 'requestPeople') {
      if (msg.id === this.request?.id) this.writePeople(msg.people);
      return true;
    } else if (msg.type === 'requestHelp') {
      this.inFlight = false;
      if (msg.revision === this.revision && this.request) {
        this.help = msg;
        this.draw.ground.requests.set(msg);
        this.write();
      }
      this.ask();
      return true;
    }
    return false;
  }

  private setOver(over: boolean) {
    if (over === this.over) return;
    this.over = over;
    this.draw.setLeftDragPans(!over);
    this.draw.renderer.domElement.style.cursor = over ? 'grab' : '';
  }

  private pick(park: ParkKind) {
    this.park = park;
    this.write();
    this.refresh();
  }

  private build() {
    const { request, at } = this;
    if (!request || !at) return;
    const [x, y] = [at.x, at.z];
    if (request.ask === Ask.Park) this.send({ type: 'placePark', kind: this.park, x, y });
    else this.send({ type: 'placeSchool', kind: request.ask === Ask.PrimarySchool ? 0 : 1, x, y });
    this.close();
  }

  private refresh() {
    this.wanted = true;
    this.ask();
  }

  private ask() {
    if (!this.wanted || this.inFlight || !this.request || !this.at) return;
    this.wanted = false;
    this.inFlight = true;
    const { park, at, revision } = this;
    const { ask } = this.request;
    this.send({ type: 'previewRequest', ask, park, x: at.x, y: at.z, revision });
  }

  private cost() {
    const { request, prices } = this;
    if (!request || !prices) return null;
    return request.ask === Ask.Park ? prices.parks[this.park] : prices.schools[request.ask - 1];
  }

  private write() {
    const { request: r, help, byId } = this;
    if (!r) return;
    const { ask, count } = r;
    put(byId('request-title'), requestTitle({ ask, park: this.park }));
    put(byId('request-sub'), requestText(r));
    byId('request-kinds').hidden = ask !== Ask.Park;
    for (const [i, button] of this.kinds.entries()) press(button, KINDS[i] === this.park);
    byId('request-full').hidden = r.full === null;
    const name = thing(ask, this.park);
    const reason = help?.reason ? REASONS[help.reason] : '';
    const taken = help?.takes ?? 0;
    const lost = taken ? `Takes ${taken} ${taken === 1 ? 'building' : 'buildings'}` : '';
    const alert = this.at ? reason || lost : 'There is no room for one near them yet.';
    byId('request-alert').hidden = !alert;
    put(byId('request-alert'), alert);
    byId('request-spot').hidden = !this.at;
    if (help) put(byId('request-help'), helpText(ask, help.helped, count));
    put(byId('request-hint'), `Drag the ${name} to try another spot.`);
    const cost = this.cost();
    const build = byId('request-build') as HTMLButtonElement;
    build.hidden = !this.at;
    build.disabled = help?.reason !== 0;
    put(build, cost ? `Build, $${cost.cost.toLocaleString('en-US')}` : 'Build');
    if (cost) put(byId('request-upkeep'), `Upkeep $${cost.upkeep} an hour`);
  }

  private writePeople(people: Citizen[]) {
    const rows = people.map((c) => {
      const face = h('span', { class: 'face', 'aria-hidden': 'true' });
      face.innerHTML = iconSvg(c.child ? 'school' : 'person');
      const button = h(
        'button',
        { type: 'button' },
        face,
        h('span', {}, h('strong', {}, `${c.name}, ${c.age}`)),
      );
      button.onclick = () => this.actions.pickCitizen(c.id);
      return button;
    });
    this.byId('request-people').replaceChildren(...rows);
  }
}

/** Whether `p` is in the box round `outline`, or nearly. */
function within(p: Spot, outline: Float32Array): boolean {
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let i = 0; i < outline.length; i += 2) {
    x0 = Math.min(x0, outline[i]);
    x1 = Math.max(x1, outline[i]);
    y0 = Math.min(y0, outline[i + 1]);
    y1 = Math.max(y1, outline[i + 1]);
  }
  return p.x > x0 - GRAB_M && p.x < x1 + GRAB_M && p.z > y0 - GRAB_M && p.z < y1 + GRAB_M;
}
