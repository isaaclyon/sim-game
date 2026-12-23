// Loaded before every test file: the presets' sections, as the worker sends them with a city.
import { readFileSync } from 'node:fs';
import { initSync, Sim } from '../src/pkg/sim_wasm.js';
import { setPresets } from '../src/road-designs.ts';

initSync({ module: readFileSync(new URL('../src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
setPresets(Sim.preset_sections());
