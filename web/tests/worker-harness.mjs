import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { createContext, SourceTextModule, SyntheticModule } from 'node:vm';
import { initSync, MapSketch, Sim } from '../src/pkg/sim_wasm.js';

initSync({ module: readFileSync(new URL('../src/pkg/sim_wasm_bg.wasm', import.meta.url)) });

/** Where a coal plant fits west of a fresh city, so growth fixtures are not held back by
 * starter power (ADR 0041). `sim` is a `Sim` with the city's seed and size. */
export function coalSpot(sim) {
  for (let y = 0; y < 400; y += 10)
    for (let x = -20; x > -60; x -= 2) if (sim.plant_preview(0, x, y)[0] === 1) return { x, y };
  throw new Error('no room for a coal plant');
}

/** A spot below the generated city, away from the coal plant's smoke, where a pump fits. */
export function pumpSpot(sim) {
  for (let x = 100; x < 400; x += 10)
    for (let y = -10; y > -60; y -= 2) if (sim.water_preview(0, x, y)[0] === 1) return { x, y };
  throw new Error('no room for a pump');
}

/** Places a pump beside the generated city, so dense buildings there can grow. */
export function pump(sim) {
  if (!sim.place_water(0, ...Object.values(pumpSpot(sim)))) throw new Error('pump refused');
}

/** Runs sim.worker.ts against the real WASM sim with a fake clock and local save slot. */
export async function worker(agents = 100, size = 3, storage, grid = true, test = false) {
  let ready;
  const initialized = new Promise((resolve) => {
    ready = resolve;
  });
  const messages = [];
  const publishedAt = [];
  const self = {
    postMessage: (msg) => {
      messages.push(msg);
      if (msg.type === 'buildings') publishedAt.push(now);
    },
  };
  let record = null;
  storage ??= {
    async read() {
      return record;
    },
    async write(value) {
      record = value;
    },
  };
  let now = 0;
  let nextStep = () => {};
  const intervals = [];
  const advance = (ms) => {
    now += ms;
    nextStep();
    for (const timer of intervals)
      if (now >= timer.at) {
        timer.at = now + timer.ms;
        timer.fn();
      }
  };
  const context = createContext({
    self,
    performance: { now: () => now },
    Date,
    // A browser clones messages into the page's realm; sharing the type keeps them comparable.
    Float32Array,
    setTimeout: (fn) => {
      nextStep = fn;
    },
    setInterval: (fn, ms) => {
      intervals.push({ fn, ms, at: now + ms });
    },
  });
  const wasm = new SyntheticModule(
    ['default', 'MapSketch', 'Sim'],
    function () {
      this.setExport('default', () => initialized);
      this.setExport('MapSketch', MapSketch);
      this.setExport('Sim', Sim);
    },
    { context },
  );
  const store = new SyntheticModule(
    ['cityStorage'],
    function () {
      this.setExport('cityStorage', storage);
    },
    { context },
  );
  const modules = new Map();
  function source(name) {
    if (modules.has(name)) return modules.get(name);
    const module = new SourceTextModule(
      stripTypeScriptTypes(
        readFileSync(new URL(`../src/${name.replace(/\.ts$/, '')}.ts`, import.meta.url), 'utf8'),
      ),
      { context },
    );
    modules.set(name, module);
    return module;
  }
  // Linked once from the top: a module two others import must not be handed over half linked.
  const module = source('sim.worker');
  const link = (specifier) =>
    specifier.endsWith('/sim_wasm')
      ? wasm
      : specifier === './city-storage'
        ? store
        : source(specifier.slice(2).replace(/\.ts$/, ''));
  await module.link(link);
  await module.evaluate();
  const send = (data) => self.onmessage({ data });
  const init = send({ type: 'init', seed: 1, cols: size, rows: size, agents, grid, test });
  return {
    send,
    messages,
    publishedAt,
    ready,
    init,
    advance,
    /** What the New town page's own worker answers; this one must be initialised. */
    async previewMap(data) {
      const town = self.onmessage;
      const maps = source('map-preview.worker');
      await maps.link(link);
      await maps.evaluate();
      const { onmessage } = self;
      self.onmessage = town;
      await onmessage({ data: { type: 'previewMap', ...data } });
      return messages.at(-1);
    },
    settled: () => new Promise(setImmediate),
    /** Places `n` pumps below the city so dense lots grow; the worker must be initialised. */
    async water(n = 1) {
      const mirror = new Sim(1, size, size);
      for (let i = 0; i < n; i++) {
        const spot = pumpSpot(mirror);
        mirror.place_water(0, spot.x, spot.y);
        await send({ type: 'placeWater', kind: 0, ...spot });
      }
      mirror.free();
    },
    /** Places a coal plant beside the city; the worker must be initialised. */
    async power() {
      const mirror = new Sim(1, size, size);
      const spot = coalSpot(mirror);
      mirror.free();
      await send({ type: 'placePlant', kind: 0, ...spot });
    },
  };
}
