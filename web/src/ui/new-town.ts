// Starting a new town (ADR 0074, 0080, 0102): live preview, quick presets, dynamic sliders
// and Randomize. The sim builds every map; this only asks and draws what it answers.
import { MapKind, type MapSettings, type ToWorker } from '../protocol';
import { Connections, type MapPreview, type PreviewMap } from '../protocol-land';
import { h, press } from './dom';
import { type MapPreset, mapPicture, PRESETS } from './map-kinds';
import { put } from './signs';

export const randomSeed = () => Math.floor(Math.random() * 2 ** 32);

interface SliderSpec {
  key: keyof MapSettings;
  label: string;
  format: (v: number) => string;
}

const SLIDERS: SliderSpec[] = [
  { key: 'water', label: 'Water', format: (v) => `${v}%` },
  { key: 'shoreline', label: 'Shoreline', format: (v) => (v === 0 ? 'Inland' : `${v}%`) },
  { key: 'lakes', label: 'Lakes', format: (v) => (v === 0 ? 'None' : `${v}%`) },
  { key: 'relief', label: 'Terrain height', format: (v) => (v === 0 ? 'Flat' : `${v}%`) },
  { key: 'cliffs', label: 'Cliffs', format: (v) => (v === 0 ? 'Smooth' : `${v}%`) },
  { key: 'agriculture', label: 'Agriculture', format: (v) => (v === 0 ? 'None' : `${v}%`) },
  { key: 'forest', label: 'Forest', format: (v) => `${v}%` },
  {
    key: 'warmth',
    label: 'Warmth',
    format: (v) => (v < 25 ? 'Cold' : v < 45 ? 'Cool' : v <= 62 ? 'Mild' : v < 82 ? 'Warm' : 'Hot'),
  },
  {
    key: 'lushness',
    label: 'Lushness',
    format: (v) => (v < 22 ? 'Arid' : v < 45 ? 'Dry' : v <= 72 ? 'Green' : 'Lush'),
  },
];

interface SliderRow {
  spec: SliderSpec;
  input: HTMLInputElement;
  out: HTMLElement;
}

/** How long the sliders rest before the full map is made, milliseconds. */
const SETTLED = 350;

export class NewTown {
  private readonly send: (msg: ToWorker) => void;
  private readonly preview: HTMLElement;
  private readonly again: HTMLButtonElement;
  private readonly presetButtons: { preset: MapPreset; button: HTMLButtonElement }[];
  private readonly sliders: SliderRow[];
  private settings: MapSettings = { ...PRESETS[0].settings };
  private classic: MapKind | null = PRESETS[0].classic ?? null;
  private connections: Connections = Connections.Both;
  private readonly ways: { only: Connections; button: HTMLElement }[];
  private readonly note: HTMLElement;
  private seed = randomSeed();
  private rev = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;
  /** Makes the maps to look at, while the page is open. */
  private maker: Worker | null = null;
  private busy = false;
  private waiting = false;

  /** `leave` asks whether the town in play may go; `started` runs once a new one was asked for. */
  constructor(
    byId: (id: string) => HTMLElement,
    send: (msg: ToWorker) => void,
    leave: () => Promise<boolean>,
    started: () => void,
  ) {
    this.send = send;
    this.preview = byId('new-town-preview');
    this.again = byId('another-map') as HTMLButtonElement;

    this.presetButtons = PRESETS.map((preset) => {
      const props = { type: 'button', class: 'map-preset', 'data-tip': preset.tip };
      const button = h('button', props, preset.name);
      button.onclick = () => this.applyPreset(preset);
      return { preset, button };
    });
    byId('new-town-maps').append(...this.presetButtons.map((p) => p.button));

    this.sliders = SLIDERS.map((spec) => {
      const out = h('span', { class: 'map-slider-val' }, spec.format(this.settings[spec.key]));
      const input = h('input', {
        type: 'range',
        min: '0',
        max: '100',
        value: String(this.settings[spec.key]),
        'aria-label': spec.label,
      });
      input.oninput = () => {
        const v = Number(input.value);
        this.settings = { ...this.settings, [spec.key]: v };
        out.textContent = spec.format(v);
        if (spec.key !== 'agriculture') this.classic = null;
        this.syncButtons();
        this.requestPreview();
      };
      const row = h(
        'label',
        { class: 'map-slider' },
        h('span', { class: 'map-slider-head' }, spec.label, out),
        input,
      );
      byId('new-town-sliders').append(row);
      return { spec, input, out };
    });

    this.note = byId('new-town-ways-note');
    this.ways = [
      { only: Connections.Highway, button: byId('new-town-highway') },
      { only: Connections.Railway, button: byId('new-town-railway') },
    ];
    this.ways.forEach(({ button }, i) => {
      const other = this.ways[1 - i].only;
      button.onclick = () => {
        // A town needs one of them, so switching off the last one switches the other on.
        const on = this.connections !== other;
        this.connections = on ? other : Connections.Both;
        this.syncWays();
        this.requestPreview();
      };
    });

    byId('randomize-map').onclick = () => this.randomize();
    this.again.onclick = () => {
      this.seed = randomSeed();
      this.requestPreview();
    };
    byId('new-town-start').onclick = async () => {
      if (!(await leave())) return;
      started();
      this.send({ type: 'newCity', ...this.place() });
      this.seed = randomSeed();
    };
    this.preview.innerHTML = mapPicture([], 0, 0);
    this.syncButtons();
  }

  /** Draws the map in hand, once its page of the menu is open. */
  open() {
    if (!this.maker) {
      // Vite only builds a worker whose address is written out here.
      this.maker = new Worker(new URL('../map-preview.worker.ts', import.meta.url), {
        type: 'module',
      });
      this.maker.onmessage = (e: MessageEvent<MapPreview>) => this.receive(e.data);
    }
    this.requestPreview();
  }

  /** Ends whatever map is being made. */
  close() {
    this.maker?.terminate();
    this.maker = null;
    clearTimeout(this.timer);
    this.busy = this.waiting = false;
  }

  private applyPreset(preset: MapPreset) {
    this.settings = { ...preset.settings };
    this.classic = preset.classic ?? null;
    this.seed = randomSeed();
    this.syncSliders();
    this.syncButtons();
    this.requestPreview();
  }

  private randomize() {
    const pick = (max = 100) => Math.floor(Math.random() * (max + 1));
    const hasCoast = Math.random() < 0.45;
    const hasLakes = Math.random() < 0.55;
    const relief = pick();
    this.settings = {
      water: pick(),
      shoreline: hasCoast ? 15 + pick(85) : 0,
      lakes: hasLakes ? 15 + pick(85) : 0,
      relief,
      cliffs: relief > 15 && Math.random() < 0.65 ? pick() : 0,
      forest: pick(),
      agriculture: pick(),
      warmth: pick(),
      lushness: pick(),
    };
    this.classic = null;
    this.seed = randomSeed();
    this.syncSliders();
    this.syncButtons();
    this.requestPreview();
  }

  private syncSliders() {
    for (const { spec, input, out } of this.sliders) {
      const v = this.settings[spec.key];
      input.value = String(v);
      out.textContent = spec.format(v);
    }
  }

  /** The map in hand, as the sim is asked for it. */
  private place() {
    const { classic, seed, connections, settings } = this;
    return classic !== null
      ? { map: classic, seed, connections, agriculture: settings.agriculture }
      : { map: MapKind.Flat, seed, connections, settings: { ...settings } };
  }

  private syncWays() {
    for (const { only, button } of this.ways)
      press(button, this.connections === Connections.Both || this.connections === only);
  }

  private syncButtons() {
    for (const { preset, button } of this.presetButtons) {
      const active =
        this.classic !== null
          ? preset.classic === this.classic
          : preset.classic === undefined &&
            SLIDERS.every(({ key }) => preset.settings[key] === this.settings[key]);
      press(button, active);
    }
  }

  /** Draws the map in hand: roughly at once, and in full once nothing has changed for a while. */
  private requestPreview() {
    this.rev++;
    clearTimeout(this.timer);
    this.ask(true);
  }

  /** One picture is made at a time, or a moving slider would leave the worker a queue of them. */
  private ask(rough: boolean) {
    if (this.busy) {
      this.waiting = true;
      return;
    }
    this.busy = true;
    this.waiting = false;
    const ask: PreviewMap = { type: 'previewMap', ...this.place(), rev: this.rev, rough };
    this.maker?.postMessage(ask);
  }

  private receive({
    rev,
    rough,
    river,
    bounds: [x0, y0, x1, y1],
    heights,
    climate,
    road,
    streams,
    old,
    rail,
  }: MapPreview) {
    this.busy = false;
    const moved = rev !== this.rev;
    if (this.waiting) this.ask(true);
    else if (rough && !moved) this.timer = setTimeout(() => this.ask(false), SETTLED);
    // A late rough one still shows which way the sliders lead.
    if (moved && !rough) return;
    // Only the full map knows whether a railway fits.
    const noRoom = !rough && !rail.length && this.connections !== Connections.Highway;
    put(
      this.note,
      !noRoom
        ? ''
        : this.connections === Connections.Railway
          ? 'No railway fits this land, so it gets a highway.'
          : 'No railway fits this land.',
    );
    const cols = Math.ceil((x1 - x0) / 16) + 1;
    const at = (x: number, y: number) => {
      const i = Math.max(0, Math.min(cols - 1, Math.round((x - x0) / 16)));
      const j = Math.max(
        0,
        Math.min(Math.floor(heights.length / cols) - 1, Math.round((y - y0) / 16)),
      );
      return (heights[j * cols + i] ?? 0) / 100;
    };
    const hills = heights.length ? at : undefined;
    this.preview.innerHTML = mapPicture(
      river,
      (x0 + x1) / 2,
      (y0 + y1) / 2,
      hills,
      climate,
      road,
      streams,
      old,
      rail,
    );
  }
}
