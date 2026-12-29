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
    addEventListener: (name, fn) => events.set(name, fn),
  };
  const context = createContext({
    Math: math,
    fetch: async (url) => ({ arrayBuffer: async () => url }),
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
  async function source(name) {
    if (modules.has(name)) return modules.get(name);
    const module = new SourceTextModule(
      stripTypeScriptTypes(readFileSync(new URL(`../src/${name}.ts`, import.meta.url), 'utf8')),
      { context },
    );
    modules.set(name, module);
    await module.link((specifier) => source(specifier.replace(/^\.\//, '').replace(/\.ts$/, '')));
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
  assert.equal(samples(t.ctx).length, 0, 'no engine voices without drivers');
});

test('moving cars get brief engine voices that stop and release their audio nodes', async () => {
  const t = await audio();
  t.update(0, cars(20));
  const voices = samples(t.ctx);
  assert.ok(voices.length > 0, 'nearby moving traffic schedules a passing engine');
  for (const voice of voices) {
    assert.equal(voice.buffer.url, './sound/car.wav');
    assert.ok(!voice.loop);
  }
  for (const voice of voices) voice.onended?.();
  const transient = t.ctx.nodes.filter(
    (node) => node.started || node.kind === 'pan' || node.kind === 'filter',
  );
  assert.ok(
    transient.every((node) => node.disconnected),
    'finished voices release their connections',
  );
  const count = voices.length;
  for (let second = 1; second < 10; second++) t.update(second, cars(20, 0));
  assert.equal(samples(t.ctx).length, count, 'stopped traffic schedules no more pass-bys');
});

test('muting and hiding the tab suspend sound without queuing traffic bursts', async () => {
  const t = await audio();
  t.sound.toggle();
  t.update(1, cars(30));
  assert.equal(t.ctx.state, 'suspended');
  assert.equal(samples(t.ctx).length, 0);
  t.sound.toggle();
  t.update(20, cars(30));
  assert.ok(samples(t.ctx).length === 1, 'resuming schedules only one engine, not missed events');
  const count = samples(t.ctx).length;
  t.document.visibilityState = 'hidden';
  t.events.get('visibilitychange')();
  t.update(21, cars(30));
  assert.equal(t.ctx.state, 'suspended');
  assert.equal(samples(t.ctx).length, count);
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
    ['./sound/bird.wav'],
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
