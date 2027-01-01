import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import test from 'node:test';
import { createContext, SourceTextModule } from 'node:vm';

/** Records Web Audio scheduling and connections; it does not assess how the mix sounds. */
async function audio(firstGesture) {
  const contexts = [];
  const events = new Map();
  const stored = new Map();
  const param = (value = 0) => ({
    value,
    calls: [],
    cancelScheduledValues() {},
    setTargetAtTime(...args) {
      this.calls.push(args);
    },
    setValueAtTime(...args) {
      this.calls.push(args);
    },
    linearRampToValueAtTime(...args) {
      this.calls.push(args);
    },
    exponentialRampToValueAtTime(...args) {
      this.calls.push(args);
    },
  });
  class Node {
    constructor(ctx, kind, options = {}) {
      this.kind = kind;
      this.playbackRate = param(1);
      this.gain = param(options.gain ?? 1);
      this.frequency = param(options.frequency ?? 440);
      this.pan = param(options.pan ?? 0);
      this.connections = [];
      Object.assign(this, options);
      if (typeof this.frequency === 'number') this.frequency = param(this.frequency);
      if (typeof this.gain === 'number') this.gain = param(this.gain);
      if (typeof this.pan === 'number') this.pan = param(this.pan);
      ctx.nodes.push(this);
    }
    connect(node) {
      this.connections.push(node);
      return node;
    }
    disconnect() {
      this.disconnected = true;
    }
    start(...args) {
      this.started = args;
    }
    stop(at) {
      this.stopped = at;
    }
  }
  class AudioContext {
    state = 'running';
    currentTime = 0;
    sampleRate = 100;
    nodes = [];
    destination = {};
    constructor() {
      contexts.push(this);
    }
    createGain() {
      return new Node(this, 'gain');
    }
    createBufferSource() {
      return new Node(this, 'buffer');
    }
    async decodeAudioData(url) {
      return { url, duration: 3 };
    }
    resume() {
      this.state = 'running';
      return Promise.resolve();
    }
    suspend() {
      this.state = 'suspended';
      return Promise.resolve();
    }
  }
  const nodeClass = (kind) =>
    class extends Node {
      constructor(ctx, options) {
        super(ctx, kind, options);
      }
    };
  const math = Object.create(Math);
  math.random = () => 0.5;
  const document = {
    visibilityState: 'visible',
    getElementById: () => null,
    addEventListener: (name, fn) => events.set(name, fn),
  };
  const context = createContext({
    Math: math,
    fetch: async (url) => ({ ok: true, arrayBuffer: async () => url }),
    AudioContext,
    document,
    GainNode: nodeClass('gain'),
    OscillatorNode: nodeClass('oscillator'),
    BiquadFilterNode: nodeClass('filter'),
    StereoPannerNode: nodeClass('pan'),
    localStorage: {
      getItem: (key) => stored.get(key),
      setItem: (key, value) => stored.set(key, value),
    },
    addEventListener: (name, fn) => events.set(name, fn),
  });
  const modules = new Map();
  const root = new URL('../src/', import.meta.url);
  async function source(name, from = root) {
    const url = new URL(`${name.replace(/\.ts$/, '')}.ts`, from).href;
    if (modules.has(url)) return modules.get(url);
    const module = new SourceTextModule(stripTypeScriptTypes(readFileSync(new URL(url), 'utf8')), {
      context,
      identifier: url,
    });
    modules.set(url, module);
    await module.link((specifier) => source(specifier, url));
    return module;
  }
  const module = await source('ambient-sound');
  await module.evaluate();
  const button = { setAttribute() {}, textContent: '', onclick: null };
  const sound = new module.namespace.AmbientSound(button);
  events.get('pointerdown')();
  firstGesture?.(sound);
  await new Promise(setImmediate);
  const ctx = contexts[0];
  return {
    sound,
    ctx,
    document,
    events,
    button,
    update: (seconds, cars, distance = 50, secondOfDay = 0) => {
      ctx.currentTime = seconds;
      sound.update(seconds, cars, secondOfDay, { x: 0, y: 0, distance });
    },
  };
}
const cars = (n, ratio = 1) =>
  new Float32Array(Array.from({ length: n }, (_, i) => [i, 0, 0, ratio, 0]).flat());
const samples = (ctx) => ctx.nodes.filter((node) => node.kind === 'buffer');
const engines = (ctx) => samples(ctx).filter((node) => node.buffer.url.endsWith('car.wav'));

test('a town with buildings but no drivers has no ongoing traffic or static loop', async () => {
  const t = await audio();
  const buildings = Array.from({ length: 15 }, (_, i) => [
    1,
    6,
    0,
    0,
    4,
    i,
    0,
    i + 10,
    0,
    i + 10,
    10,
    i,
    10,
  ]);
  t.sound.setBuildings(new Float32Array(buildings.flat()));
  for (let second = 0; second < 10; second++) t.update(second, cars(0));
  for (let second = 10; second < 20; second++) t.update(second, cars(0), 3000, 12 * 3600);
  assert.equal(engines(t.ctx).length, 0, 'no engine voices without drivers');
});

test('moving cars get brief engine voices that stop and release their audio nodes', async () => {
  const t = await audio();
  t.update(0, cars(20));
  const voices = engines(t.ctx);
  assert.ok(voices.length > 0, 'nearby moving traffic schedules a passing engine');
  for (const voice of voices) {
    assert.equal(voice.buffer.url, './sound/car.wav');
    assert.ok(!voice.loop);
  }
  for (const voice of samples(t.ctx)) voice.onended?.();
  const transient = t.ctx.nodes.filter((node) => node.kind === 'buffer' || node.kind === 'pan');
  assert.ok(
    transient.every((node) => node.disconnected),
    'finished voices release their connections',
  );
  const count = voices.length;
  for (let second = 1; second < 10; second++) t.update(second, cars(20, 0));
  assert.equal(engines(t.ctx).length, count, 'stopped traffic schedules no more pass-bys');
});

test('muting and hiding the tab suspend sound without queuing traffic bursts', async () => {
  const t = await audio();
  t.sound.toggle();
  t.update(1, cars(30));
  assert.equal(t.ctx.state, 'suspended');
  assert.equal(engines(t.ctx).length, 0);
  t.sound.toggle();
  t.update(20, cars(30));
  assert.ok(engines(t.ctx).length === 1, 'resuming schedules only one engine, not missed events');
  const count = engines(t.ctx).length;
  t.document.visibilityState = 'hidden';
  t.events.get('visibilitychange')();
  t.update(21, cars(30));
  assert.equal(t.ctx.state, 'suspended');
  assert.equal(engines(t.ctx).length, count);
});

test('each interaction plays its own sample and respects mute', async () => {
  const { sound, ctx } = await audio();
  const cues = ['tap', 'build', 'brush', 'remove'];
  for (const cue of cues) sound.play(cue);
  sound.toggle();
  sound.play('tap');
  assert.deepEqual(
    samples(ctx).map((node) => node.buffer.url),
    cues.map((cue) => `./sound/${cue}.wav`),
  );
});

test('open land gets spaced daytime calls and no night calls', async () => {
  const t = await audio();
  for (let i = 0; i < 4; i++) t.update(i, cars(0), 50, 43200);
  t.update(30, cars(0));
  assert.deepEqual(
    samples(t.ctx).map((node) => node.buffer.url),
    ['./sound/bird.wav', './sound/night.wav'],
  );
});

test('a first click during decode plays once, unless muted before loading finishes', async () => {
  const first = await audio((sound) => {
    sound.play('tap');
    sound.play('tap');
  });
  assert.equal(samples(first.ctx).length, 1);
  const muted = await audio((sound) => {
    sound.play('tap');
    sound.toggle();
  });
  assert.equal(samples(muted.ctx).length, 0);
});

test('enabling audio confirms it and the next gesture resumes an interrupted context', async () => {
  const { ctx, sound, events } = await audio();
  sound.toggle();
  sound.toggle();
  await new Promise(setImmediate);
  assert.equal(samples(ctx)[0].buffer.url, './sound/tap.wav');
  ctx.state = 'suspended';
  events.get('pointerdown')();
  assert.equal(ctx.state, 'running');
});

test('the shore blends into a river and is quiet inland', async () => {
  const { sound, ctx } = await audio();
  const river = { distance: (x) => x, seaAt: (_, y) => y };
  const visit = (s, x, y) => {
    ctx.currentTime = s;
    sound.update(s, undefined, 43200, { x, y, distance: 45, river });
  };
  visit(0, 0, 1);
  visit(1, 0, 0);
  visit(2, 400, 0);
  assert.deepEqual(
    samples(ctx).map((node) => node.buffer.url),
    ['./sound/surf.wav', './sound/bird.wav', './sound/stream.wav'],
  );
  for (const name of ['surf', 'stream'])
    assert.equal(sound.graph.scene[name].gain.calls.at(-1)[0], 0);
});

test('sites are loud until they open, parks need visitors, and each zone has a sound', async () => {
  const { sound, ctx, update } = await audio();
  const buildings = (zones, ...sites) =>
    sound.setBuildings(
      new Float32Array(zones.flatMap((z) => [z, 5, 0, 0, 0, 3, 0, 0, 3, 0, 0, 3])),
      new Uint32Array(zones.map((_, i) => i)),
      new Float64Array(sites.flatMap((id) => [id, 0, 100])),
    );
  const heard = () => samples(ctx).map((n) => n.buffer.url.split('/').pop());
  buildings([1, 3, 6, 12]);
  update(0, cars(0), 45, 43200);
  assert.deepEqual(heard(), ['homes.wav', 'shops.wav', 'works.wav', 'bird.wav']);
  sound.receive({ type: 'visitors', people: new Uint32Array([3, 42, 19, 1]) });
  buildings([1, 3, 6, 12, 2], 4);
  update(1, cars(0), 45, 43200);
  assert.deepEqual(heard().slice(-2), ['park.wav', 'hammer.wav']);
  sound.receive({ type: 'cityReset' });
  buildings([1, 3, 6, 12, 2, 1]);
  update(20, cars(0), 45, 43200);
  assert.equal(heard().filter((name) => name === 'hammer.wav').length, 1);
  assert.equal(heard().filter((name) => name === 'park.wav').length, 1);
});

test('a bus must come to a halt near a stop and nearby moving vehicles get distinct cues', async () => {
  const { sound, ctx, update } = await audio();
  sound.receive({ type: 'transit', stops: new Float32Array([2, 0, 1, 0, 1]) });
  const traffic = (ratio, x = 0) =>
    new Float32Array([x, 0, 0, ratio, 4, 0, 0, 0, 1, 5, 0, 2, 0, 1, 2, ...cars(10, 0.05)]);
  update(0, traffic(0));
  update(1, traffic(1));
  update(2, traffic(0, 60));
  assert.equal(
    samples(ctx).some((n) => n.buffer.url.includes('bus')),
    false,
  );
  update(3, traffic(1));
  update(4, traffic(0));
  for (const cue of ['bus', 'siren', 'bell', 'horn'])
    assert.equal(samples(ctx).filter((n) => n.buffer.url === `./sound/${cue}.wav`).length, 1);
});

test('moving sounds follow the same agent, turn with the camera and fade away when hidden', async () => {
  const { sound, ctx } = await audio();
  const frame = (x, speed, azimuth = 0) => {
    ctx.currentTime += 0.1;
    sound.update(ctx.currentTime, new Float32Array([x, 0, 0, speed, 4]), 43200, {
      x: 0,
      y: 0,
      distance: 45,
      azimuth,
    });
  };
  frame(-30, 0.2);
  const engine = samples(ctx).find((n) => n.buffer.url.endsWith('diesel.wav'));
  const gain = engine.connections[0],
    pan = gain.connections[0].pan;
  const last = (p) => p.calls.at(-1)[0];
  assert.ok(last(pan) < 0);
  const slow = last(engine.playbackRate);
  frame(30, 1);
  assert.ok(last(pan) > 0 && last(engine.playbackRate) > slow);
  frame(30, 1, Math.PI);
  assert.ok(last(pan) < 0);
  frame(30, -1);
  assert.equal(last(gain.gain), 0);
  assert.ok(engine.stopped > 0);
});

test('the volume menu can call up a storm at night with wet tires, then clear it', async () => {
  const { sound, ctx, update } = await audio();
  sound.weather.set({ mode: 'storm' });
  update(0, cars(3));
  for (const clip of ['rain', 'wind', 'thunder', 'wet'])
    assert.ok(
      samples(ctx).some((node) => node.buffer.url.endsWith(`${clip}.wav`)),
      clip,
    );
  sound.weather.set({ mode: 'clear' });
  update(1, cars(3));
  assert.equal(sound.graph.scene.rain.gain.calls.at(-1)[0], 0);
});

test('street footsteps give way to distant traffic at altitude and parked cars stay quiet', async () => {
  const { sound, ctx } = await audio();
  const frame = (time, height, ratio) =>
    sound.update(time, new Float32Array([...cars(20, ratio), 1, 2, 0, 1, 1]), 43200, {
      x: 0,
      y: 0,
      distance: 400,
      height,
    });
  const hum = () => sound.graph.scene.hum.gain.calls.at(-1)[0];
  frame(0, 40, 1);
  assert.equal(hum(), 0);
  assert.ok(samples(ctx).some((node) => node.buffer.url.endsWith('steps.wav')));
  frame(1, 370, 1);
  assert.ok(hum() > 0);
  frame(2, 370, 0);
  assert.equal(hum(), 0);
});

test('nearby homes get afternoon mowing, shops stay lively after sunset and completion is local', async () => {
  const { sound, ctx, update } = await audio();
  sound.setBuildings(
    new Float32Array([1, 5, 0, 0, 0, 3, 0, 0, 3, 0, 0, 3, 3, 5, 0, 0, 0, 3, 0, 0, 3, 0, 0, 3]),
    new Uint32Array([3, 4]),
  );
  update(0, cars(0), 45, 14 * 3600);
  sound.finished(3);
  sound.finished(4);
  update(4, cars(0), 45, 21 * 3600);
  for (const clip of ['mower', 'dinner', 'finish'])
    assert.equal(samples(ctx).filter((node) => node.buffer.url.endsWith(`${clip}.wav`)).length, 1);
});

test('variations load on first use and exclude the previous recording', async () => {
  const { sound, ctx } = await audio();
  sound.play('build');
  await new Promise(setImmediate);
  for (let i = 0; i < 5; i++) sound.play('build');
  const urls = samples(ctx).map((node) => node.buffer.url);
  assert.equal(urls.length, 6);
  for (let i = 1; i < urls.length; i++) assert.notEqual(urls[i], urls[i - 1]);
});

test('paving follows valid road drafts, with a gap between roller sounds', async () => {
  const { sound, ctx } = await audio();
  const draft = {
    type: 'roadPreview',
    points: [0, 0, 50, 0],
    stops: [0, 0, 0, 50, 0, 0],
    length: 50,
    affordable: true,
  };
  sound.receive({ ...draft, stops: [] });
  sound.receive({ ...draft, affordable: false });
  assert.equal(samples(ctx).length, 0);
  sound.receive(draft);
  sound.receive({ ...draft, length: 90 });
  assert.deepEqual(
    samples(ctx).map((n) => n.buffer.url),
    ['./sound/asphalt.wav'],
  );
});

function musicFrame(t, seconds, hour, era = 0, population = 0) {
  t.sound.receive({
    type: 'frame',
    stats: {
      day: 1,
      secondOfDay: hour * 3600,
      era,
      population,
      townPopulation: 1500,
      walking: 0,
      cycling: 0,
      driving: 0,
    },
  });
  t.update(seconds, cars(0), 50, hour * 3600);
}
const music = (t) => samples(t.ctx).filter((n) => n.buffer.url.startsWith('./music/'));

test('the soundtrack follows the clock, fades at dusk and leaves a gap without repeating', async () => {
  const t = await audio();
  musicFrame(t, 0, 6);
  await new Promise(setImmediate);
  assert.equal(music(t)[0].buffer.url, './music/orchard.mp3');
  musicFrame(t, 15, 20);
  assert.equal(music(t)[0].stopped, 18);
  musicFrame(t, 19, 20);
  await new Promise(setImmediate);
  assert.equal(music(t)[1].buffer.url, './music/lanterns.mp3');
  music(t)[1].onended();
  musicFrame(t, 20, 21);
  await new Promise(setImmediate);
  assert.equal(music(t).length, 2);
  musicFrame(t, 50, 21);
  await new Promise(setImmediate);
  assert.equal(music(t)[2].buffer.url, './music/windows.mp3');
});

test('only reaching town during play gets a flourish, and city reset drops pending music', async () => {
  const t = await audio();
  musicFrame(t, 0, 8);
  t.sound.receive({ type: 'cityReset' });
  musicFrame(t, 1, 13, 1, 3200);
  await new Promise(setImmediate);
  assert.deepEqual(
    music(t).map((n) => n.buffer.url),
    ['./music/tram.mp3'],
  );
  t.sound.receive({ type: 'cityReset' });
  musicFrame(t, 2, 13, 0, 1200);
  await new Promise(setImmediate);
  assert.equal(music(t)[1].buffer.url, './music/footbridge.mp3');
  musicFrame(t, 3, 13, 1, 1500);
  musicFrame(t, 4, 13, 1, 1500);
  await new Promise(setImmediate);
  assert.equal(music(t)[2].buffer.url, './music/charter.mp3');
  music(t)[2].onended();
  musicFrame(t, 6, 13, 1, 1500);
  await new Promise(setImmediate);
  assert.equal(music(t)[3].buffer.url, './music/market.mp3');
});
