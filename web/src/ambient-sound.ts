// Short, local recordings. Only successful edits get a cue from the worker.
import { type AmbientMix, ambientMix, buildingCentres, type Listener } from './ambience';

/** Seconds between mix updates; the volume ramps hide the steps. */
const MIX_EVERY = 0.25;
/** Seconds for a layer's volume to cover about two thirds of a change. */
const RAMP = 0.6;
/** Overall volume and each layer's volume at full mix. */
const MASTER = 0.8;
const LAYER = { traffic: 0.45, birds: 0.2 };
const levels = { tap: 0.72, build: 0.95, brush: 0.68, remove: 0.75, bird: 0.8, car: 0.85 };
type Clip = keyof typeof levels;
const STORAGE_KEY = 'sound';

interface Button {
  textContent: string | null;
  setAttribute(key: string, value: string): void;
  onclick: ((event: never) => unknown) | null;
}

interface Graph {
  ctx: AudioContext;
  master: GainNode;
  clips: Partial<Record<Clip, AudioBuffer>>;
  layers: Record<keyof AmbientMix, GainNode>;
}

export class AmbientSound {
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

  play(cue: Exclude<Clip, 'bird' | 'car'>) {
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
    if (sample(g, cue, g.master, now, 0) && cue === 'tap') this.lastTap = now;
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

  /** The buildings snapshot (see `buildings` in protocol.ts), whenever it changes. */
  setBuildings(data: Float32Array) {
    this.buildings = buildingCentres(data);
  }

  /** Called every frame with the agent snapshot, the sim clock and where the camera looks. */
  update(seconds: number, agents: Float32Array | undefined, secondOfDay: number, at: Listener) {
    const g = this.graph;
    if (g?.ctx.state !== 'running') return;
    if (seconds - this.mixedAt >= MIX_EVERY) {
      this.mixedAt = seconds;
      this.mix = ambientMix(agents, this.buildings, at, secondOfDay);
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

  private drawButton() {
    this.button.textContent = `Sound ${this.on ? 'on' : 'off'}`;
    this.button.setAttribute('aria-pressed', String(this.on));
  }

  /** Builds the audio graph on the first user gesture, if sound is on. */
  private start() {
    if (!this.on || typeof AudioContext === 'undefined') return;
    if (this.graph?.ctx.state === 'running') return;
    this.graph ??= buildGraph(new AudioContext(), () => this.flushTap());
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

function buildGraph(ctx: AudioContext, tapReady: () => void): Graph {
  const master = ctx.createGain();
  master.gain.value = MASTER;
  master.connect(ctx.destination);
  const layer = () => {
    const gain = ctx.createGain();
    gain.gain.value = 0;
    gain.connect(master);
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
  return { ctx, master, clips, layers: { traffic: layer(), birds: layer() } };
}

// Ambient layers can try again on the next frame.
function sample(g: Graph, name: Clip, out: AudioNode, at: number, side: number) {
  const buffer = g.clips[name];
  if (!buffer) return false;
  const source = g.ctx.createBufferSource();
  source.buffer = buffer;
  const rate = 0.92 + Math.random() * 0.16;
  source.playbackRate.value = rate;
  const volume = new GainNode(g.ctx, { gain: levels[name] });
  const pan = new StereoPannerNode(g.ctx, { pan: side });
  if (name === 'car') {
    pan.pan.setValueAtTime(side, at);
    pan.pan.linearRampToValueAtTime(-side, at + buffer.duration / rate);
  }
  source.connect(volume).connect(pan).connect(out);
  source.onended = () => {
    source.disconnect();
    volume.disconnect();
    pan.disconnect();
  };
  source.start(at);
  return true;
}
