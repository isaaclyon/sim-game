// Citizen and building inspector: one selected subject, with sim-owned live counts and facts,
// shown as a card beside where it was picked and marked on the map (ADR 0022, 0029, 0061).
import type {
  Building,
  BusLine,
  Citizen,
  FromWorker,
  Outsider,
  Plant,
  Prices,
  Station,
  ToWorker,
} from './protocol';
import { CardView } from './ui/card-view';
import { buildingCard, type Card, citizenCard, lineCard, stationCard } from './ui/cards';
import { fmt } from './ui/figures';
import { outsiderCard } from './ui/outsider-card';
import { parkCard } from './ui/park-items';
import { plantCard } from './ui/plant-words';
import { railwayCard } from './ui/railway-card.ts';
import { worksCard } from './ui/works-card';

/** Hooks into the renderer the inspector needs: highlight, follow and zoom target. */
export interface InspectorView {
  farms?: { card(id: number, card: Card): Card };
  /** Camera follows car `agent`; false while it is not drawn. */
  follow(agent: number, seconds: number): boolean;
  /** Zoom toward the followed car instead of the cursor while following. */
  setFollowing(on: boolean): void;
  /** Outlines the ground of the building picked; empty clears it. */
  highlight(ground: Float32Array): void;
  /** A card goes up: another on that side goes away. */
  opened(): void;
  showPoint(x: number, y: number): void;
  /** Draws the way a bus line's buses drive; null draws none. */
  showLine(line: number | null): void;
}

type Subject =
  /** A car slot, which belongs to one citizen for good (ADR 0021). */
  | { kind: 'agent'; id: number }
  /** A citizen by ID, from a building's list. */
  | { kind: 'citizen'; id: number }
  /** `visit`: move the camera there once the sim says where it is. */
  | { kind: 'building'; id: number; visit: boolean }
  /** A fire station, by a point on its site. */
  | { kind: 'station'; x: number; y: number }
  /** A plant or battery, by a point on its footprint. */
  | { kind: 'plant'; x: number; y: number }
  /** A railway station. */
  | { kind: 'railway' }
  /** A bus line, and the bus it was picked by, if any. */
  | { kind: 'line'; agent: number | null };

/** The card opens this far right of the pointer, and stays this far from other signs. */
const BESIDE_PX = 70;
const EDGE_PX = 20;
const NONE = new Float32Array();

/** The mean of an outline's `[x, y]` points. */
function middle(ground: Float32Array): { x: number; y: number } {
  let [x, y] = [0, 0];
  for (let i = 0; i < ground.length; i += 2) {
    x += (2 * ground[i]) / ground.length;
    y += (2 * ground[i + 1]) / ground.length;
  }
  return { x, y };
}

export class Inspector {
  /** Bumped on every selection change, so replies to an older one are dropped. */
  private selection = 0;
  private subject: Subject | null = null;
  private citizen: Citizen | null = null;
  /** The car picked belongs to people who do not live in town. */
  private outsider = false;
  private following = false;
  /** The middle of the picked school's or station's ground, or a line's first stop, which its
   * budget is set by. */
  private middle: { x: number; y: number } | null = null;
  /** Where the pointer picked the subject; null keeps the card where it is. */
  private picked: { x: number; y: number } | null = null;
  /** The sim's prices and plant facts; null until the first city starts. */
  prices: Prices | null = null;
  private readonly send: (msg: ToWorker) => void;
  private readonly view: InspectorView;
  private readonly card: CardView;
  private readonly panel: HTMLElement;
  private readonly followButton: HTMLButtonElement;
  private readonly homeButton: HTMLElement;

  constructor(
    send: (msg: ToWorker) => void,
    view: InspectorView,
    byId: (id: string) => HTMLElement,
  ) {
    this.send = send;
    this.view = view;
    this.card = new CardView(byId, {
      pickCitizen: (id) => this.selectCitizen(id),
      setUnits: (units) => {
        if (this.middle) this.send({ type: 'setUnits', ...this.middle, units });
      },
      openCouncil: () => byId('council').click(),
    });
    this.panel = byId('inspector');
    this.followButton = byId('follow') as HTMLButtonElement;
    this.homeButton = byId('inspector-home');
    this.followButton.onclick = () => this.toggleFollow();
    this.homeButton.onclick = () => {
      const home = this.citizen?.home;
      if (home) this.selectBuilding(home.building, undefined, true);
    };
    byId('inspector-close').onclick = () => this.select(null);
  }

  /** The car, bus or walker to highlight, or null. */
  get selected(): number | null {
    const s = this.subject;
    return (
      this.citizen?.agent ?? (s?.kind === 'agent' ? s.id : s?.kind === 'line' ? s.agent : null)
    );
  }

  /** Something is selected, whether or not its card is up yet. */
  get open(): boolean {
    return this.subject !== null;
  }

  get isFollowing(): boolean {
    return this.following;
  }

  /** Selects the resident of car `agent`, or clears with null. Reselecting is a no-op. */
  select(agent: number | null, at?: { x: number; y: number }) {
    if (agent === null) {
      if (!this.subject) return;
      this.start(null);
    } else {
      if (agent === this.selected) return;
      this.start({ kind: 'agent', id: agent }, at);
    }
    this.send({ type: 'inspect', agent, selection: this.selection });
  }

  /** Selects someone listed on a building's card; the card stays where it is. */
  selectCitizen(citizen: number) {
    this.start({ kind: 'citizen', id: citizen });
    this.send({ type: 'inspectCitizen', citizen, selection: this.selection });
  }

  /** Selects a stable building ID, moving the camera there for `visit`. Citizen and building
   * inspection share one card. */
  selectBuilding(building: number, at?: { x: number; y: number }, visit = false) {
    const s = this.subject;
    if (s?.kind === 'building' && s.id === building) return;
    this.start({ kind: 'building', id: building, visit }, at);
    this.send({ type: 'inspectBuilding', building, selection: this.selection });
  }

  private start(subject: Subject | null, at?: { x: number; y: number }) {
    if (subject) this.view.opened();
    this.selection++;
    this.subject = subject;
    this.citizen = null;
    this.outsider = false;
    this.middle = null;
    this.picked = at ?? null;
    this.setFollow(false);
    this.followButton.hidden = this.homeButton.hidden =
      subject?.kind === 'building' || subject?.kind === 'station' || subject?.kind === 'plant';
    this.view.highlight(NONE);
    this.view.showLine(null);
    this.card.hide();
  }

  /** A `building` reply from the worker; null once it is gone. */
  receiveBuilding(selection: number, building: Building | null) {
    const s = this.subject;
    if (selection !== this.selection || s?.kind !== 'building') return;
    if (!building) return this.select(null);
    const { ground } = building;
    this.view.highlight(ground);
    this.middle = middle(ground);
    if (s.visit && ground.length) {
      s.visit = false;
      this.view.showPoint(this.middle.x, this.middle.y);
      // It lands in the middle of the view: the card goes beside it.
      this.picked = { x: innerWidth / 2 + BESIDE_PX, y: innerHeight / 2 };
    }
    const card =
      building.park !== undefined && this.prices
        ? parkCard(building, this.prices)
        : building.works
          ? worksCard(building, building.works)
          : (this.view.farms?.card(s.id, buildingCard(building)) ?? buildingCard(building));
    if (building.asked) {
      const [asked, been] = building.asked;
      const came = building.park === undefined ? 'have had a seat' : 'have been';
      card.facts.push(['Asked for by', `${fmt(asked)} people, ${fmt(been)} ${came}`]);
    }
    this.draw(card);
  }

  /** Selects the fire station whose site holds a ground point. */
  selectStation(x: number, y: number, at?: { x: number; y: number }) {
    this.start({ kind: 'station', x, y }, at);
    this.send({ type: 'inspectStation', x, y, selection: this.selection });
  }

  /** A `station` reply from the worker; null once it is gone. */
  receiveStation(selection: number, station: Station | null) {
    if (selection !== this.selection || this.subject?.kind !== 'station') return;
    if (!station) return this.select(null);
    this.view.highlight(station.ground);
    this.middle = middle(station.ground);
    this.draw(stationCard(station));
  }

  /** Selects the railway station at a ground point (ADR 0118). */
  selectRailway(x: number, y: number, at?: { x: number; y: number }) {
    this.start({ kind: 'railway' }, at);
    this.homeButton.hidden = this.followButton.hidden = true;
    this.send({ type: 'inspectRailway', x, y, selection: this.selection });
  }

  /** A `railway` reply from the worker; null once the station is gone. */
  receiveRailway(msg: FromWorker): msg is Extract<FromWorker, { type: 'railway' }> {
    if (msg.type !== 'railway') return false;
    const { selection, railway } = msg;
    if (selection !== this.selection || this.subject?.kind !== 'railway') return true;
    if (railway) {
      this.view.highlight(railway.ground);
      this.middle = middle(railway.ground);
      this.draw(railwayCard(railway));
    } else this.select(null);
    return true;
  }

  /** Selects the plant or battery whose footprint holds a ground point. */
  selectPlant(x: number, y: number, at?: { x: number; y: number }) {
    this.start({ kind: 'plant', x, y }, at);
    this.send({ type: 'inspectPlant', x, y, selection: this.selection });
  }

  /** A `plant` reply from the worker; null once it is gone. */
  receivePlant(selection: number, plant: Plant | null) {
    if (selection !== this.selection || this.subject?.kind !== 'plant') return;
    if (!plant) return this.select(null);
    this.view.highlight(plant.ground);
    if (this.prices) this.draw(plantCard(plant, this.prices.plants[plant.kind]));
  }

  /** Selects the bus line whose stop is at a ground point. */
  selectStop(x: number, y: number, at?: { x: number; y: number }) {
    this.start({ kind: 'line', agent: null }, at);
    this.homeButton.hidden = this.followButton.hidden = true;
    this.send({ type: 'inspectStop', x, y, selection: this.selection });
  }

  /** A `line` reply from the worker, for a stop or a bus; null once it has no stops. */
  receiveLine(selection: number, line: BusLine | null) {
    if (selection !== this.selection || !this.subject) return;
    if (!line) return this.select(null);
    if (this.subject.kind === 'agent') {
      this.subject = { kind: 'line', agent: this.subject.id };
      this.homeButton.hidden = true;
      this.followButton.disabled = false;
    }
    if (this.subject.kind !== 'line') return;
    const [x, y] = line.at;
    this.middle = { x, y };
    this.view.showLine(line.line);
    this.draw(lineCard(line));
  }

  /** A `citizen` reply from the worker; null for a car without a resident. */
  receive(selection: number, citizen: Citizen | null) {
    if (selection !== this.selection || !this.subject || this.subject.kind === 'building') return;
    if (['station', 'line', 'plant', 'railway'].includes(this.subject.kind)) return;
    if (!citizen) {
      this.subject = null;
      this.citizen = null;
      this.setFollow(false);
      this.card.hide();
      return;
    }
    this.citizen = citizen;
    if (!citizen.resident) this.setFollow(false);
    this.followButton.disabled = !citizen.resident || citizen.agent === null;
    this.homeButton.hidden = !citizen.home;
    this.draw(citizenCard(citizen));
  }

  /** An `outsider` reply from the worker; null once the car is gone. */
  receiveOutsider(selection: number, outsider: Outsider | null) {
    if (selection !== this.selection || this.subject?.kind !== 'agent') return;
    if (!outsider) return this.select(null);
    this.outsider = true;
    this.followButton.disabled = false;
    this.homeButton.hidden = true;
    this.draw(outsiderCard(outsider));
  }

  toggleFollow() {
    const s = this.subject;
    const bus = this.outsider || (s?.kind === 'line' && s.agent !== null);
    if (bus || (this.citizen?.resident && this.citizen.agent !== null))
      this.setFollow(!this.following);
  }

  setFollow(on: boolean) {
    if (on === this.following) return;
    this.following = on;
    this.view.setFollowing(on);
    this.followButton.setAttribute('aria-pressed', String(on));
  }

  /** Moves the camera with the followed car; it holds still while the car is hidden. */
  update(seconds: number) {
    const agent = this.selected;
    if (this.following && agent !== null) this.view.follow(agent, seconds);
  }

  private draw(card: Card) {
    this.card.draw(card);
    if (!this.picked) return;
    // Beside the pointer, on whichever side has room, clear of the signs above and below.
    const { x, y } = this.picked;
    const { offsetWidth: w, offsetHeight: hgt, style } = this.panel;
    const fits = x + BESIDE_PX + w <= innerWidth - EDGE_PX;
    const left = fits ? x + BESIDE_PX : x - BESIDE_PX - w;
    style.left = `${Math.max(EDGE_PX, Math.min(left, innerWidth - EDGE_PX - w))}px`;
    style.right = 'auto';
    const [top, bottom] = [100, innerHeight - 125 - hgt];
    style.top = `${Math.max(top, Math.min(y - hgt / 3, bottom))}px`;
  }
}
