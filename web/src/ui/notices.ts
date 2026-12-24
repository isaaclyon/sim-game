// The signs on the left: what the town lacks (ADR 0061), pointing the way to the worst spot.
// The sim decides what and where; this shows the most pressing few.
import { type Advice, FIRE_STRIDE, type Need } from '../protocol';
import { press } from './dom';
import { ArrowSign, type Bearing, NEED_SIGNS, needText } from './signs';

const MOST = 3;
const SETTING = 'sim-game-signs';
/** A sign's key: a need, a building on fire with no truck coming, or news of a rule. */
type Key = Need | 'fire' | 'news';
const ICONS = { fire: 'flame', news: 'car' } as const;

export interface NoticeActions {
  /** Where a sim point is from the middle of the view. */
  bearing(x: number, y: number): Bearing;
  showPoint(x: number, y: number): void;
  openCategory(id: string, focus: boolean): void;
  /** The items that answer what the town lacks, for marking them in the build menu. */
  mark(items: Set<string>): void;
}

export class Notices {
  private advice: Advice[] = [];
  private fires: Float32Array = new Float32Array();
  private readonly signs = new Map<Key, ArrowSign>();
  private readonly root: HTMLElement;
  private readonly setting: HTMLElement;
  private readonly actions: NoticeActions;
  private on = readSetting();
  /** What changed in the game for this town, until the player clicks it away. */
  private news: [string, string] | null = null;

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
    this.actions.mark(new Set(advice.flatMap((a) => NEED_SIGNS[a.need].items)));
  }

  /** `fires` as in the `fire` message. */
  setFires(fires: Float32Array) {
    this.fires = fires;
  }

  /** Tells the player once of a rule that is new to this town; null = nothing new. */
  setNews(news: [string, string] | null) {
    this.news = news;
  }

  /** The sign for `need`, or null when the town does not lack it. */
  find(...needs: Need[]): Advice | null {
    return this.advice.find((a) => needs.includes(a.need)) ?? null;
  }

  /** Each frame: the first `most` signs, and the way to each; `elsewhere` is already up in a
   * view's key. */
  draw(most = MOST, elsewhere: Need | null = null) {
    const shown: Key[] = [];
    const fire = this.on ? this.unattended() : null;
    if (fire) {
      shown.push('fire');
      const sign = this.sign('fire', () => this.actions.showPoint(...fire));
      sign.say('House on fire', 'No truck is on its way');
      sign.point(this.actions.bearing(...fire));
    }
    if (this.news) {
      shown.push('news');
      const sign = this.sign('news', () => this.setNews(null));
      sign.say(...this.news);
    }
    for (const a of this.on ? this.advice : []) {
      if (shown.length >= most) break;
      if (a.need === elsewhere) continue;
      shown.push(a.need);
      const sign = this.sign(a.need, (focus) => this.go(a.need, focus));
      sign.say(NEED_SIGNS[a.need].title, needText(a));
      sign.point(a.at && this.actions.bearing(...a.at));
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

  private sign(key: Key, click: (focus: boolean) => void): ArrowSign {
    let sign = this.signs.get(key);
    if (!sign) {
      const icon = typeof key === 'string' ? ICONS[key] : NEED_SIGNS[key].icon;
      sign = new ArrowSign(icon, key === 'fire');
      this.signs.set(key, sign);
    }
    sign.el.onclick = (e?: MouseEvent) => click(e?.detail === 0);
    return sign;
  }
}

function readSetting(): boolean {
  try {
    return localStorage.getItem(SETTING) !== 'off';
  } catch {
    return true;
  }
}
