// Starting a new town (ADR 0074): a picture of each map to choose from, and another river for
// the asking. The sim makes every river; this draws what it answers.
import { GROUND, TREES, WATER } from '../palette';
import type { FromWorker, ToWorker } from '../protocol';
import { h, press } from './dom';

type Preview = Extract<FromWorker, { type: 'riverPreview' }>;

/** Each map in the picture is this many metres across, the town's site in the middle. */
const VIEW = [2400, 1600];
/** Every so many of the outline's points are enough for a picture. */
const SKIP = 3;

export const randomSeed = () => Math.floor(Math.random() * 2 ** 32);

const hex = (c: number) => `#${c.toString(16).padStart(6, '0')}`;
/** Woods in both pictures, as shares of the view: x, y and size. */
const WOODS = [
  [0.09, 0.16, 70],
  [0.14, 0.24, 90],
  [0.06, 0.29, 55],
  [0.9, 0.8, 85],
  [0.84, 0.88, 60],
  [0.94, 0.9, 65],
  [0.3, 0.9, 60],
  [0.72, 0.1, 65],
  [0.78, 0.15, 50],
];

/** A picture of a map: `river` rings as in the `land` message, around the middle `(cx, cy)`. */
export function mapPicture(river: ArrayLike<number>, cx: number, cy: number): string {
  const [w, d] = VIEW;
  const [x0, y0] = [cx - w / 2, cy - d / 2];
  let path = '';
  for (let i = 0; i < river.length; i += 1 + 2 * river[i]) {
    const points: string[] = [];
    for (let k = i + 1; k < i + 1 + 2 * river[i]; k += 2 * SKIP) {
      const [x, y] = [river[k] - x0, d - (river[k + 1] - y0)];
      // Points far outside only pull the line; keep them near so the picture stays small.
      if (x > -w && x < 2 * w && y > -d && y < 2 * d) points.push(`${x | 0} ${y | 0}`);
    }
    if (points.length > 2) path += `M${points.join('L')}Z`;
  }
  const woods = WOODS.map(
    ([x, y, r]) => `<circle cx="${x * w}" cy="${y * d}" r="${r}" fill="${hex(TREES.canopy[0])}"/>`,
  ).join('');
  const shore = `stroke="${hex(WATER.shore)}" stroke-width="26" stroke-linejoin="round"`;
  return `<svg viewBox="0 0 ${w} ${d}" aria-hidden="true" preserveAspectRatio="xMidYMid slice">
    <rect width="${w}" height="${d}" fill="${hex(GROUND.grass)}"/>${woods}
    <path d="${path}" fill="${hex(WATER.mid)}" ${shore}/></svg>`;
}

export class NewTown {
  private readonly send: (msg: ToWorker) => void;
  private readonly panel: HTMLElement;
  private readonly cards: { river: HTMLButtonElement; flat: HTMLButtonElement };
  private readonly picture = h('span', { class: 'map-picture' });
  private river = true;
  private seed: number | null = null;

  /** `started` runs once a town was asked for. */
  constructor(
    byId: (id: string) => HTMLElement,
    send: (msg: ToWorker) => void,
    started: () => void,
  ) {
    this.send = send;
    this.panel = byId('new-town');
    const flat = h('span', { class: 'map-picture' });
    flat.innerHTML = mapPicture([], 0, 0);
    const card = (picture: HTMLElement, name: string, river: boolean) => {
      const button = h('button', { type: 'button', class: 'map-card' }, picture, name);
      button.onclick = () => this.choose(river);
      return button;
    };
    this.cards = {
      river: card(this.picture, 'River', true),
      flat: card(flat, 'Flat', false),
    };
    byId('new-town-maps').append(this.cards.river, this.cards.flat);
    byId('new-river').onclick = () => {
      this.choose(true);
      this.ask();
    };
    byId('new-town-start').onclick = () => {
      this.toggle(false);
      started();
      this.send({ type: 'newCity', river: this.river, seed: this.seed ?? randomSeed() });
      this.seed = null;
    };
    byId('new-city').onclick = () => this.toggle(this.panel.hidden === true);
    this.toggle(false);
  }

  private toggle(open: boolean) {
    this.panel.hidden = !open;
    if (!open) return;
    this.choose(true);
    if (this.seed === null) this.ask();
  }

  private choose(river: boolean) {
    this.river = river;
    press(this.cards.river, river);
    press(this.cards.flat, !river);
  }

  private ask() {
    this.seed = randomSeed();
    this.send({ type: 'previewRiver', seed: this.seed });
  }

  receive({ seed, river, bounds: [x0, y0, x1, y1] }: Preview) {
    if (seed === this.seed)
      this.picture.innerHTML = mapPicture(river, (x0 + x1) / 2, (y0 + y1) / 2);
  }
}
