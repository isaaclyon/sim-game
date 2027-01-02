// The signs on the left: what the town lacks (ADR 0061), pointing the way to the worst spot.
// The sim decides what and where; this shows the most pressing few.
import {
  type Advice,
  Ask,
  FIRE_STRIDE,
  type GrowthArea,
  Need,
  type RequestNews,
  type ResidentRequest,
} from '../protocol';
import { press } from './dom';
import { askText, builtText, growthTitle, REASON_ICONS, waitText } from './growth-words';
import type { IconName } from './icons';
import { newsText, newsTitle, requestIcon, requestText, requestTitle } from './request-words';
import { ArrowSign, type Bearing, NEED_SIGNS, needText } from './signs';

const MOST = 3;
/** Signs of needs and requests together, so the column ends above the build bar. */
const COLUMN = 6;
const SETTING = 'sim-game-signs';
/** A sign's key: a need, a building on fire with no truck coming, a request or its news. */
type Key = Need | 'fire' | `ask-${number}` | `news-${number}` | `area-${string}`;
/** Requests that stand in for a sign of old (ADR 0116). */
const SHORTAGES: [Ask, Need][] = [
  [Ask.PrimarySchool, Need.PrimarySchool],
  [Ask.HighSchool, Need.HighSchool],
];

export interface NoticeActions {
  /** Where a sim point is from the middle of the view. */
  bearing(x: number, y: number): Bearing;
  showPoint(x: number, y: number): void;
  openCategory(id: string, focus: boolean): void;
  /** The items that answer what the town lacks, for marking them in the build menu. */
  mark(items: Set<string>): void;
  showRequest(request: ResidentRequest): void;
  showBuilding(id: number): void;
  showArea(area: GrowthArea): void;
}

export class Notices {
  private advice: Advice[] = [];
  /** Shortages first. */
  private requests: ResidentRequest[] = [];
  private news: RequestNews[] = [];
  /** Growth areas (ADR 0119), those that ask for something first. */
  private areas: GrowthArea[] = [];
  private fires: Float32Array = new Float32Array();
  private readonly signs = new Map<Key, ArrowSign>();
  private readonly root: HTMLElement;
  private readonly setting: HTMLElement;
  private readonly actions: NoticeActions;
  private on = readSetting();

  constructor(root: HTMLElement, setting: HTMLElement, actions: NoticeActions) {
    this.root = root;
    this.setting = setting;
    this.actions = actions;
    press(setting, this.on);
    setting.onclick = () => {
      this.on = !this.on;
      try {
        localStorage.setItem(SETTING, this.on ? 'on' : 'off');
      } catch {
        // Without storage the choice lasts until the page closes.
      }
      press(this.setting, this.on);
    };
  }

  set(advice: Advice[]) {
    this.advice = advice;
    this.mark();
  }

  setRequests(open: ResidentRequest[], news: RequestNews[]) {
    const wish = (r: ResidentRequest) => Number(r.ask === Ask.Park);
    this.requests = [...open].sort((a, b) => wish(a) - wish(b));
    this.news = news;
    this.mark();
  }

  setAreas(areas: GrowthArea[]) {
    this.areas = [...areas].sort((a, b) => Number(!a.proposal) - Number(!b.proposal));
  }

  private mark() {
    const short = SHORTAGES.flatMap(([, need]) => this.find(need) ?? []);
    const needs = [...this.advice, ...short].flatMap((a) => NEED_SIGNS[a.need].items);
    this.actions.mark(new Set(needs));
  }

  /** `fires` as in the `fire` message. */
  setFires(fires: Float32Array) {
    this.fires = fires;
  }

  /** The sign for `need`, or null when the town does not lack it. */
  find(...needs: Need[]): Advice | null {
    const sign = this.advice.find((a) => needs.includes(a.need));
    if (sign) return sign;
    const r = this.requests.find((q) => needs.includes(needOf(q) as Need));
    return r ? { need: needOf(r) as Need, count: r.count, here: r.helped, at: r.at } : null;
  }

  /** Each frame: the first `most` signs, and the way to each; `elsewhere` is already up in a
   * view's key. */
  draw(most = MOST, elsewhere: Need | null = null) {
    const shown: Key[] = [];
    const fire = this.on ? this.unattended() : null;
    if (fire) {
      shown.push('fire');
      const show = () => this.actions.showPoint(...fire);
      const sign = this.sign('fire', show, 'flame', 'stop');
      sign.say('House on fire', 'No truck is on its way');
      sign.point(this.actions.bearing(...fire));
    }
    const there = (r: ResidentRequest) => elsewhere !== null && needOf(r) === elsewhere;
    const all = this.on ? this.requests.filter((r) => !there(r)) : [];
    const needs = Math.min(most, COLUMN - all.length);
    for (const a of this.on ? this.advice : []) {
      if (shown.length >= needs) break;
      if (a.need === elsewhere) continue;
      shown.push(a.need);
      const go = (focus: boolean) => this.go(a.need, focus);
      const sign = this.sign(a.need, go, NEED_SIGNS[a.need].icon);
      sign.say(NEED_SIGNS[a.need].title, needText(a));
      sign.point(a.at && this.actions.bearing(...a.at));
    }
    // While the welcome sign is up there is room for one.
    for (const r of most < MOST ? all.slice(0, most - shown.length) : all) {
      const key = `ask-${r.id}` as const;
      shown.push(key);
      const sign = this.sign(
        key,
        () => this.actions.showRequest(r),
        requestIcon(r.ask),
        mark(r.ask),
      );
      sign.say(requestTitle(r), requestText(r));
      sign.point(r.at && this.actions.bearing(...r.at));
    }
    // Shown with signs off too: the player started these, and answers them here.
    for (const a of this.areas) {
      if (shown.length >= COLUMN) break;
      const icon = a.proposal ? REASON_ICONS[a.proposal.reason] : 'crane';
      const key = `area-${a.id}-${icon}` as const;
      shown.push(key);
      const sign = this.sign(key, () => this.actions.showArea(a), icon, 'choice');
      sign.say(
        growthTitle(a),
        a.proposal ? askText(a, a.proposal) : a.steady ? builtText(a) : waitText(a),
      );
      sign.point(a.proposal && this.actions.bearing(...a.proposal.at));
    }
    const room = this.on && most >= MOST ? Math.max(0, COLUMN - shown.length) : 0;
    for (const n of this.news.slice(0, room)) {
      const key = `news-${n.building}` as const;
      shown.push(key);
      const show = () => this.actions.showBuilding(n.building);
      const sign = this.sign(key, show, requestIcon(n.ask), 'choice');
      sign.say(newsTitle(n.ask), newsText(n));
    }
    for (const [key, sign] of this.signs)
      if (!shown.includes(key)) {
        sign.el.remove();
        this.signs.delete(key);
      }
    // In order, moving nothing that is already in place.
    const els = shown.map((key) => this.signs.get(key)?.el as HTMLElement);
    if (els.some((el, i) => this.root.children[i] !== el)) this.root.append(...els);
  }

  /** Flies to the worst spot and opens the board that answers it. */
  go(need: Need, focus = false) {
    const r = this.requests.find((q) => needOf(q) === need);
    if (r) return this.actions.showRequest(r);
    const a = this.find(need);
    if (a?.at) this.actions.showPoint(...a.at);
    this.actions.openCategory(NEED_SIGNS[need].category, focus);
  }

  /** The first building on fire with no truck on its way. */
  private unattended(): [number, number] | null {
    const f = this.fires;
    for (let i = 0; i < f.length; i += FIRE_STRIDE) if (!f[i + 3]) return [f[i], f[i + 1]];
    return null;
  }

  private sign(
    key: Key,
    click: (focus: boolean) => void,
    icon: IconName,
    look: '' | 'stop' | 'choice' = '',
  ): ArrowSign {
    let sign = this.signs.get(key);
    if (!sign) {
      sign = new ArrowSign(icon, look);
      this.signs.set(key, sign);
    }
    sign.el.onclick = (e?: MouseEvent) => click(e?.detail === 0);
    return sign;
  }
}

/** A shortage is a problem, as its sign was; a wish is a choice. */
const mark = (ask: Ask) => (ask === Ask.Park ? 'choice' : '');

/** The sign a request stands in for; null for a wish. */
function needOf(r: ResidentRequest): Need | null {
  return SHORTAGES.find(([ask]) => ask === r.ask)?.[1] ?? null;
}

function readSetting(): boolean {
  try {
    return localStorage.getItem(SETTING) !== 'off';
  } catch {
    return true;
  }
}
