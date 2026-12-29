// Starting a new town (ADR 0074, 0080): a picture of each kind of map to choose from, and another
// one for the asking. The sim makes every map; this draws what it answers.
import { type FromWorker, MapKind, type ToWorker } from '../protocol';
import { h, press } from './dom';
import { MAPS, mapPicture } from './map-kinds';

type Preview = Extract<FromWorker, { type: 'mapPreview' }>;

export const randomSeed = () => Math.floor(Math.random() * 2 ** 32);

interface Card {
  map: MapKind;
  button: HTMLButtonElement;
  picture: HTMLElement;
  /** The seed of the map in the picture; null until it was asked for. */
  seed: number | null;
}

export class NewTown {
  private readonly send: (msg: ToWorker) => void;
  private readonly panel: HTMLElement;
  private readonly again: HTMLButtonElement;
  private readonly cards: Card[];
  private chosen: Card;

  /** `started` runs once a town was asked for. */
  constructor(
    byId: (id: string) => HTMLElement,
    send: (msg: ToWorker) => void,
    started: () => void,
  ) {
    this.send = send;
    this.panel = byId('new-town');
    this.again = byId('another-map') as HTMLButtonElement;
    this.cards = MAPS.map(({ map, name, tip }) => {
      const picture = h('span', { class: 'map-picture' });
      picture.innerHTML = mapPicture([], 0, 0);
      const props = { type: 'button', class: 'map-card', 'data-tip': tip };
      const button = h('button', props, picture, name);
      const card: Card = { map, button, picture, seed: null };
      button.onclick = () => this.choose(card);
      return card;
    });
    this.chosen = this.cards[0];
    byId('new-town-maps').append(...this.cards.map((c) => c.button));
    this.again.onclick = () => this.ask(this.chosen);
    byId('new-town-start').onclick = () => {
      const { map, seed } = this.chosen;
      this.toggle(false);
      started();
      this.send({ type: 'newCity', map, seed: seed ?? randomSeed() });
      // The next town gets a map of its own.
      this.chosen.seed = null;
    };
    byId('new-city').onclick = () => this.toggle(this.panel.hidden === true);
    this.toggle(false);
  }

  private toggle(open: boolean) {
    this.panel.hidden = !open;
    if (!open) return;
    this.choose(this.chosen);
    for (const card of this.cards) if (card.seed === null) this.ask(card);
  }

  private choose(card: Card) {
    this.chosen = card;
    for (const c of this.cards) press(c.button, c === card);
    // There is only one flat map.
    this.again.disabled = card.map === MapKind.Flat;
  }

  private ask(card: Card) {
    if (card.map === MapKind.Flat) return;
    card.seed = randomSeed();
    this.send({ type: 'previewMap', map: card.map, seed: card.seed });
  }

  receive({ map, seed, river, bounds: [x0, y0, x1, y1], heights }: Preview) {
    const card = this.cards.find((c) => c.map === map);
    if (!card || card.seed !== seed) return;
    // Grid points are 16 m apart from the map's corner.
    const cols = Math.ceil((x1 - x0) / 16) + 1;
    const at = (x: number, y: number) =>
      heights[Math.round((y - y0) / 16) * cols + Math.round((x - x0) / 16)] / 100;
    const hills = heights.length ? at : undefined;
    card.picture.innerHTML = mapPicture(river, (x0 + x1) / 2, (y0 + y1) / 2, hills);
  }
}
