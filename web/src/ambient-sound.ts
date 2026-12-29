// Short, local recordings. Only successful edits get a cue from the worker.
import { type AmbientMix, ambientMix, buildingCentres, type Listener } from './ambience';
import type { FromWorker } from './protocol';
import {
  buildGraph,
  type Clip,
  type Graph,
  moveSources,
  type Origin,
  sample,
} from './sound-player';
import { Volume } from './sound-volume';
import { WeatherSound } from './sound-weather';
import { type EventSound, type Place, places, Soundscape } from './soundscape';
import { Soundtrack } from './soundtrack';

/** Seconds between mix updates; the volume ramps hide the steps. */
const MIX_EVERY = 0.25;
/** Seconds for a layer's volume to cover about two thirds of a change. */
const RAMP = 0.6;
const LAYER = { traffic: 0.45, birds: 0.2 };
const gaps = {
  surf: 0,
  stream: 0,
  night: 0,
  homes: 14,
  shops: 3,
  works: 6,
  park: 9,
  mower: 18,
  dinner: 2,
  rain: 0,
  wind: 0,
  hum: 0,
};
const cooldown = {
  siren: 3.1,
  hammer: 4,
  bell: 16,
  horn: 30,
  bus: 5,
  motor: 2.6,
  diesel: 2.6,
  steps: 3,
};
const detail = { surf: 'gull', homes: 'dog', works: 'metal' } as const;
const STORAGE_KEY = 'sound';

interface Button {
  textContent: string | null;
  setAttribute(key: string, value: string): void;
  onclick: ((event: never) => unknown) | null;
}

export class AmbientSound {
  private readonly music = new Soundtrack();
  private readonly volume = new Volume();
  private readonly weather = new WeatherSound();
  private at?: Listener;
  private traffic?: Origin;
  private lastLength = 0;
  private landscape = new Soundscape();
  private next: Partial<Record<Clip, number>> = {};
  private on: boolean;
  private graph: Graph | null = null;
  private buildings: Float32Array = new Float32Array();
  private mixedAt = Number.NEGATIVE_INFINITY;
  private mix: AmbientMix = { traffic: 0, birds: 0 };
  private lastTap = -Infinity;
  private pendingTap = false;
  private nextPass = 0;
  /** Audio-clock time of the next bird call. */
  private nextCall = 0;

  private readonly button: Button;

  constructor(button: Button) {
    this.button = button;
    this.on = localStorage.getItem(STORAGE_KEY) !== 'off';
    button.onclick = () => this.toggle();
    this.drawButton();
    const start = () => this.start();
    addEventListener('pointerdown', start);
    addEventListener('keydown', start);
    document.addEventListener(
      'click',
      (event) => {
        const target = event.target;
        if (!(target instanceof Element)) return;
        const control = target.closest('button:enabled');
        if (control && control.id !== 'sound') this.play('tap');
      },
      true,
    );
    document.addEventListener('visibilitychange', () => this.applyPower());
  }

  play(cue: Extract<FromWorker, { type: 'editSound' }>['cue']) {
    const g = this.graph;
    if (!this.on || !g || document.hidden) return;
    // A click can arrive before its pointerdown has finished unlocking and decoding audio.
    if (cue === 'tap' && (!g.clips.tap || g.ctx.state !== 'running')) {
      this.pendingTap = true;
      return;
    }
    if (g.ctx.state !== 'running') return;
    this.pendingTap = false;
    const now = g.ctx.currentTime;
    // A button and its worker acknowledgement can both request a tap.
    if (cue === 'tap' && now - this.lastTap < 0.09) return;
    if (sample(g, cue, g.channels.interactions, now, 0) && cue === 'tap') this.lastTap = now;
  }

  /** Turns sound on or off, and remembers the choice. */
  toggle() {
    this.on = !this.on;
    localStorage.setItem(STORAGE_KEY, this.on ? 'on' : 'off');
    this.drawButton();
    this.pendingTap = this.on;
    this.lastTap = -Infinity;
    if (this.graph) this.applyPower();
    else this.start();
  }

  finished(id: number) {
    const g = this.graph;
    if (!this.on || !g || g.ctx.state !== 'running' || !this.at || document.hidden) return;
    const origin = this.landscape.centre(id, this.buildings);
    if (!origin || Math.hypot(this.at.x - origin.x, this.at.y - origin.y) > 120) return;
    const now = g.ctx.currentTime;
    if (
      now >= (this.next.finish ?? 0) &&
      sample(g, 'finish', g.channels.ambience, now, 0, 1, origin)
    )
      this.next.finish = now + 2;
  }

  receive(msg: FromWorker) {
    if (msg.type === 'frame') {
      this.weather.time(msg.stats.day, msg.stats.secondOfDay);
      this.music.hear(
        msg.stats,
        this.on &&
          this.volume.musicEnabled &&
          this.graph?.ctx.state === 'running' &&
          !document.hidden,
      );
    }
    if (msg.type === 'roadPreview') {
      const g = this.graph;
      if (msg.points.length < 4) this.lastLength = 0;
      else if (
        this.on &&
        g?.ctx.state === 'running' &&
        msg.stops.length &&
        msg.affordable &&
        Math.abs(msg.length - this.lastLength) > 15 &&
        g.ctx.currentTime >= (this.next.asphalt ?? 0)
      ) {
        sample(g, 'asphalt', g.channels.interactions, g.ctx.currentTime, 0, 0.28);
        this.next.asphalt = g.ctx.currentTime + 1.3;
        this.lastLength = msg.length;
      }
    }
    if (msg.type === 'cityReset') {
      this.music.reset();
      if (this.graph) {
        for (const source of this.graph.playing) source.stop();
      }
      this.landscape = new Soundscape();
      this.lastLength = 0;
      this.traffic = undefined;
      this.next = {};
      this.nextCall = this.nextPass = 0;
      this.buildings = new Float32Array();
      this.mixedAt = -Infinity;
    } else this.landscape.receive(msg);
  }

  /** The buildings snapshot (see `buildings` in protocol.ts), whenever it changes. */
  setBuildings(data: Float32Array, ids: Uint32Array = new Uint32Array()) {
    this.buildings = buildingCentres(data);
    this.landscape.buildings(data, ids, this.buildings, this.graph?.ctx.state === 'running');
  }

  /** Called every frame with the agent snapshot, the sim clock and where the camera looks. */
  update(
    seconds: number,
    agents: Float32Array | undefined,
    secondOfDay: number,
    at: Listener,
    running = true,
  ) {
    const g = this.graph;
    if (g?.ctx.state !== 'running') return;
    this.at = at;
    if (seconds - this.mixedAt >= MIX_EVERY) {
      this.mixedAt = seconds;
      this.music.update(g, this.volume.musicEnabled);
      this.mix = ambientMix(agents, this.buildings, at, secondOfDay);
      const sky = this.weather.mix();
      const {
        origins,
        levels: volumes,
        events,
        land,
      } = this.landscape.mix(at, secondOfDay, this.buildings, agents, running, sky);
      this.traffic = events.motor >= events.diesel ? origins.motor : origins.diesel;
      this.mix.birds *= land * (1 - 0.85 * sky.rain);
      if (
        sky.storm &&
        g.ctx.currentTime >= (this.next.thunder ?? 0) &&
        sample(g, 'thunder', g.scene.rain, g.ctx.currentTime, Math.random() - 0.5)
      )
        this.next.thunder = g.ctx.currentTime + 19 + Math.random() * 27;
      if (!running) this.mix.traffic = 0;
      this.scheduleScene(g, volumes, events, origins);
      for (const layer of ['traffic', 'birds'] as const)
        g.layers[layer].gain.setTargetAtTime(
          this.mix[layer] * LAYER[layer],
          g.ctx.currentTime,
          this.mix[layer] === 0 ? 0.1 : RAMP,
        );
    }
    this.scheduleTraffic(g);
    this.scheduleBirds(g, secondOfDay);
    moveSources(g, at, agents, running);
  }

  private scheduleScene(
    g: Graph,
    volumes: Record<Place, number>,
    events: Record<EventSound, number>,
    origins: Partial<Record<EventSound, Origin>>,
  ) {
    const now = g.ctx.currentTime;
    for (const name of places) {
      const layer = g.scene[name];
      const amount = volumes[name];
      layer.gain.setTargetAtTime(amount, now, amount ? 0.55 : 0.15);
      if (amount < 0.015) continue;
      if (now >= (this.next[name] ?? 0)) {
        const duration = sample(g, name, layer, now, Math.random() * 0.4 - 0.2);
        // Overlap the soft tails at the shore and at night. Leave spaces between city sounds.
        if (duration)
          this.next[name] = now + duration + (gaps[name] ? gaps[name] * (0.6 + Math.random()) : -1);
      }
      if (name === 'surf' || name === 'homes' || name === 'works') {
        const extra = detail[name];
        this.next[extra] ??= now + 3 + Math.random() * 9;
        if (now >= this.next[extra] && sample(g, extra, layer, now, Math.random() - 0.5))
          this.next[extra] = now + 17 + Math.random() * 25;
      }
    }
    for (const name of Object.keys(events) as EventSound[]) {
      if (events[name] < 0.02 || now < (this.next[name] ?? 0)) continue;
      const out = name === 'hammer' || name === 'steps' ? g.channels.ambience : g.channels.vehicles;
      const duration = sample(g, name, out, now, 0, 1, origins[name]);
      if (!duration) continue;
      const engine = name === 'motor' || name === 'diesel';
      if (engine && volumes.rain > 0.05) sample(g, 'wet', out, now, 0, volumes.rain, origins[name]);
      this.next[name] =
        now + (engine ? Math.max(1, duration - 0.6) : cooldown[name] * (1 + Math.random()));
    }
  }

  private drawButton() {
    this.button.textContent = `Sound ${this.on ? 'on' : 'off'}`;
    this.button.setAttribute('aria-pressed', String(this.on));
  }

  /** Builds the audio graph on the first user gesture, if sound is on. */
  private start() {
    if (!this.on || typeof AudioContext === 'undefined') return;
    if (this.graph?.ctx.state === 'running') return;
    this.graph ??= buildGraph(new AudioContext(), this.volume, () => this.flushTap());
    this.applyPower();
  }

  private flushTap() {
    if (this.pendingTap) this.play('tap');
  }

  /** Plays while on and visible, otherwise suspends the audio clock to save power. */
  private applyPower() {
    const g = this.graph;
    if (!g) return;
    const play = this.on && document.visibilityState !== 'hidden';
    if (play) {
      void g.ctx.resume().then(() => this.flushTap());
    } else {
      this.pendingTap = false;
      void g.ctx.suspend();
    }
  }

  /** Sparse traffic has separate, quiet passes, not an uninterrupted noise bed. */
  private scheduleTraffic(g: Graph) {
    const now = g.ctx.currentTime;
    if (this.mix.traffic < 0.002) {
      this.nextPass = now;
      return;
    }
    this.nextPass = Math.max(this.nextPass, now);
    if (this.nextPass < now + 0.3) {
      if (!this.traffic) return;
      if (!sample(g, 'car', g.layers.traffic, this.nextPass, 0, 1, this.traffic)) return;
      this.nextPass += (1.5 + Math.random() * 1.5) / Math.sqrt(this.mix.traffic);
    }
  }

  /** Schedules bird calls a little ahead, more often the more birdsong the mix asks for. */
  private scheduleBirds(g: Graph, time: number) {
    const now = g.ctx.currentTime;
    if (this.mix.birds < 0.02) {
      this.nextCall = now;
      return;
    }
    this.nextCall = Math.max(this.nextCall, now);
    if (this.nextCall < now + 0.3) {
      if (!sample(g, 'bird', g.layers.birds, this.nextCall, Math.random() * 1.4 - 0.7)) return;
      const morning = time >= 5 * 3600 && time < 10 * 3600;
      this.nextCall +=
        (morning ? 3 + Math.random() * 4 : 7 + Math.random() * 9) / Math.sqrt(this.mix.birds);
    }
  }
}
