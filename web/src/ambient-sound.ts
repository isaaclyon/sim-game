// Short, local recordings. Only successful edits get a cue from the worker.
import { type AmbientMix, ambientMix, buildingCentres, type Listener } from './ambience';
import type { FromWorker } from './protocol';
import { type Channels, Volume } from './sound-volume';
import { type EventSound, type Place, places, Soundscape } from './soundscape';

/** Seconds between mix updates; the volume ramps hide the steps. */
const MIX_EVERY = 0.25;
/** Seconds for a layer's volume to cover about two thirds of a change. */
const RAMP = 0.6;
/** Overall volume and each layer's volume at full mix. */
const MASTER = 0.8;
const LAYER = { traffic: 0.45, birds: 0.2 };
const levels = {
  tap: 0.72,
  build: 0.95,
  brush: 0.68,
  remove: 0.75,
  bird: 0.8,
  car: 0.85,
  surf: 0.28,
  stream: 0.27,
  night: 0.055,
  homes: 0.12,
  shops: 0.25,
  works: 0.15,
  park: 0.17,
  siren: 0.26,
  hammer: 0.32,
  bell: 0.13,
  horn: 0.11,
  bus: 0.28,
  gull: 0.083,
  dog: 0.14,
  metal: 0.18,
};
type Clip = keyof typeof levels;
const gaps = { surf: 0, stream: 0, night: 0, homes: 14, shops: 3, works: 6, park: 9 };
const cooldown = { siren: 6, hammer: 4, bell: 16, horn: 30, bus: 5 };
const detail = { surf: 'gull', homes: 'dog', works: 'metal' } as const;
const STORAGE_KEY = 'sound';

interface Button {
  textContent: string | null;
  setAttribute(key: string, value: string): void;
  onclick: ((event: never) => unknown) | null;
}

interface Graph {
  ctx: AudioContext;
  playing: Set<AudioBufferSourceNode>;
  channels: Channels;
  scene: Record<Place, GainNode>;
  clips: Partial<Record<Clip, AudioBuffer>>;
  layers: Record<keyof AmbientMix, GainNode>;
}

export class AmbientSound {
  private readonly volume = new Volume();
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

  receive(msg: FromWorker) {
    if (msg.type === 'cityReset') {
      if (this.graph) {
        for (const source of this.graph.playing) source.stop();
      }
      this.landscape = new Soundscape();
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
    if (seconds - this.mixedAt >= MIX_EVERY) {
      this.mixedAt = seconds;
      this.mix = ambientMix(agents, this.buildings, at, secondOfDay);
      const {
        levels: volumes,
        events,
        land,
      } = this.landscape.mix(at, secondOfDay, this.buildings, agents, running);
      this.mix.birds *= land;
      if (!running) this.mix.traffic = 0;
      this.scheduleScene(g, volumes, events);
      for (const layer of ['traffic', 'birds'] as const)
        g.layers[layer].gain.setTargetAtTime(
          this.mix[layer] * LAYER[layer],
          g.ctx.currentTime,
          this.mix[layer] === 0 ? 0.1 : RAMP,
        );
    }
    this.scheduleTraffic(g);
    this.scheduleBirds(g);
  }

  private scheduleScene(
    g: Graph,
    volumes: Record<Place, number>,
    events: Record<EventSound, number>,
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
      const out = name === 'hammer' ? g.channels.ambience : g.channels.vehicles;
      if (sample(g, name, out, now, Math.random() - 0.5, events[name]))
        this.next[name] = now + cooldown[name] * (1 + Math.random());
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
      const side = Math.random() < 0.5 ? -0.55 : 0.55;
      if (!sample(g, 'car', g.layers.traffic, this.nextPass, side)) return;
      this.nextPass += (1.5 + Math.random() * 1.5) / Math.sqrt(this.mix.traffic);
    }
  }

  /** Schedules bird calls a little ahead, more often the more birdsong the mix asks for. */
  private scheduleBirds(g: Graph) {
    const now = g.ctx.currentTime;
    if (this.mix.birds < 0.02) {
      this.nextCall = now;
      return;
    }
    this.nextCall = Math.max(this.nextCall, now);
    if (this.nextCall < now + 0.3) {
      if (!sample(g, 'bird', g.layers.birds, this.nextCall, Math.random() * 1.4 - 0.7)) return;
      this.nextCall += (5 + Math.random() * 8) / Math.sqrt(this.mix.birds);
    }
  }
}

function buildGraph(ctx: AudioContext, volume: Volume, tapReady: () => void): Graph {
  const master = ctx.createGain();
  master.gain.value = MASTER;
  master.connect(ctx.destination);
  const channels = volume.connect(ctx, master);
  const layer = (out = channels.ambience) => {
    const gain = ctx.createGain();
    gain.gain.value = 0;
    gain.connect(out);
    return gain;
  };
  const clips: Graph['clips'] = {};
  for (const name of Object.keys(levels) as Clip[]) {
    fetch(`./sound/${name}.wav`)
      .then((response) => response.arrayBuffer())
      .then((data) => ctx.decodeAudioData(data))
      .then((buffer) => {
        clips[name] = buffer;
        if (name === 'tap') tapReady();
      })
      .catch(() => console.warn(`Could not load sound: ${name}`));
  }
  const scene = Object.fromEntries(places.map((name) => [name, layer()])) as Record<
    Place,
    GainNode
  >;
  return {
    ctx,
    playing: new Set(),
    channels,
    scene,
    clips,
    layers: { traffic: layer(channels.vehicles), birds: layer() },
  };
}

// Ambient layers can try again on the next frame.
function sample(g: Graph, name: Clip, out: AudioNode, at: number, side: number, amount = 1) {
  const buffer = g.clips[name];
  if (!buffer) return false;
  const source = g.ctx.createBufferSource();
  source.buffer = buffer;
  const rate = 0.92 + Math.random() * 0.16;
  source.playbackRate.value = rate;
  const volume = new GainNode(g.ctx, { gain: levels[name] * amount });
  const pan = new StereoPannerNode(g.ctx, { pan: side });
  if (name === 'car') {
    pan.pan.setValueAtTime(side, at);
    pan.pan.linearRampToValueAtTime(-side, at + buffer.duration / rate);
  }
  source.connect(volume).connect(pan).connect(out);
  source.onended = () => {
    g.playing.delete(source);
    source.disconnect();
    volume.disconnect();
    pan.disconnect();
  };
  g.playing.add(source);
  source.start(at);
  return buffer.duration / rate;
}
