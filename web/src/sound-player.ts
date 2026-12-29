import type { AmbientMix, Listener } from './ambience';
import type { Channels, Volume } from './sound-volume';
import { type Place, places } from './soundscape';

const MASTER = 0.8;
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
  motor: 0.17,
  diesel: 0.24,
  wet: 0.18,
  wind: 0.09,
  rain: 0.16,
  thunder: 0.24,
  hum: 0.17,
  steps: 0.2,
  mower: 0.13,
  dinner: 0.19,
  asphalt: 0.48,
  power: 0.62,
  finish: 0.33,
};
export type Clip = keyof typeof levels;
export type Origin = { x: number; y: number; offset?: number; kind?: number };
export interface Graph {
  alternatives: Partial<Record<Clip, AudioBuffer[]>>;
  last: Partial<Record<Clip, AudioBuffer>>;
  moving: Map<
    AudioBufferSourceNode,
    {
      origin: Origin;
      volume: GainNode;
      pan: StereoPannerNode;
      rate: number;
      gain: number;
      engine: boolean;
    }
  >;
  ctx: AudioContext;
  playing: Set<AudioBufferSourceNode>;
  channels: Channels;
  scene: Record<Place, GainNode>;
  clips: Partial<Record<Clip, AudioBuffer>>;
  layers: Record<keyof AmbientMix, GainNode>;
}

export function buildGraph(ctx: AudioContext, volume: Volume, tapReady: () => void): Graph {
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
  const scene = Object.fromEntries(
    places.map((name) => [name, layer(name === 'hum' ? channels.vehicles : channels.ambience)]),
  ) as Record<Place, GainNode>;
  return {
    ctx,
    playing: new Set(),
    alternatives: {},
    last: {},
    moving: new Map(),
    channels,
    scene,
    clips,
    layers: { traffic: layer(channels.vehicles), birds: layer() },
  };
}

// Ambient layers can try again on the next frame.
export function sample(
  g: Graph,
  name: Clip,
  out: AudioNode,
  at: number,
  side: number,
  amount = 1,
  origin?: Origin,
) {
  const buffer = choose(g, name);
  if (!buffer) return false;
  const source = g.ctx.createBufferSource();
  source.buffer = buffer;
  const rate = 0.92 + Math.random() * 0.16;
  source.playbackRate.value = rate;
  const volume = new GainNode(g.ctx, { gain: levels[name] * amount });
  const pan = new StereoPannerNode(g.ctx, { pan: side });
  if (origin) {
    volume.gain.value = 0;
    g.moving.set(source, {
      origin,
      volume,
      pan,
      rate,
      gain: levels[name] * amount,
      engine: name === 'motor' || name === 'diesel' || name === 'wet',
    });
  }
  source.connect(volume).connect(pan).connect(out);
  source.onended = () => {
    g.moving.delete(source);
    g.playing.delete(source);
    source.disconnect();
    volume.disconnect();
    pan.disconnect();
  };
  g.playing.add(source);
  source.start(at);
  return buffer.duration / rate;
}

// Load secondary takes only for sounds actually heard. Never wait for them on a click.
function choose(g: Graph, name: Clip) {
  const base = g.clips[name];
  if (!base) return;
  let takes = g.alternatives[name];
  if (!takes) {
    const bank = [base];
    g.alternatives[name] = takes = bank;
    for (let i = 1; i <= 3; i++) {
      fetch(`./sound/takes/${name}-${i}.mp3`)
        .then((response) => response.arrayBuffer())
        .then((data) => g.ctx.decodeAudioData(data))
        .then((buffer) => bank.push(buffer))
        .catch(() => console.warn('Unavailable sound variation', name, i));
    }
  }
  const options = takes.length === 1 ? takes : takes.filter((buffer) => buffer !== g.last[name]);
  const choice = options[Math.floor(Math.random() * options.length)];
  g.last[name] = choice;
  return choice;
}

/** Snapshot indices are stable, but the buffer itself goes back to the worker after a frame. */
export function moveSources(
  g: Graph,
  at: Listener,
  agents: Float32Array | undefined,
  running: boolean,
) {
  const now = g.ctx.currentTime;
  const angle = at.azimuth ?? 0;
  const c = Math.cos(angle),
    s = Math.sin(angle);
  for (const [source, voice] of g.moving) {
    const { origin, volume, pan, engine } = voice;
    let { x, y } = origin;
    let speed = 1;
    const i = origin.offset;
    if (i !== undefined) {
      if (!running || !agents || agents[i + 4] !== origin.kind || agents[i + 3] < 0) {
        volume.gain.setTargetAtTime(0, now, 0.04);
        source.stop(now + 0.2);
        g.moving.delete(source);
        continue;
      }
      x = agents[i];
      y = agents[i + 1];
      speed = Math.min(1, agents[i + 3]);
    }
    const dx = x - at.x,
      dy = y - at.y;
    const range = Math.hypot(dx, dy);
    const focus = 1 / (1 + (at.distance / 155) ** 2);
    const side = (dx * c + dy * s) / Math.max(14, range);
    pan.pan.setTargetAtTime(side * 0.92, now, 0.05);
    const distanceGain = Math.max(0, 1 - range / 145) ** 2;
    volume.gain.setTargetAtTime(
      voice.gain * distanceGain * focus * (engine ? Math.sqrt(speed) : 1),
      now,
      engine ? 0.065 : 0.014,
    );
    if (engine) source.playbackRate.setTargetAtTime(voice.rate * (0.78 + speed * 0.47), now, 0.14);
  }
}
