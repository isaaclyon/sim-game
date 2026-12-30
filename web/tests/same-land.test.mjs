import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { initSync, MapSketch, Sim } from '../src/pkg/sim_wasm.js';

initSync({ module: readFileSync(new URL('../src/pkg/sim_wasm_bg.wasm', import.meta.url)) });
const pinned = readFileSync(
  new URL('../../crates/sim/tests/land/pinned.txt', import.meta.url),
  'utf8',
);

/** As `hash` in `crates/sim/tests/land/main.rs`. */
function hash(...arrays) {
  let h = 0x811c9dc5;
  for (const { buffer, byteOffset, byteLength } of arrays)
    for (const byte of new Uint8Array(buffer, byteOffset, byteLength))
      h = Math.imul(h ^ byte, 0x01000193);
  return (h >>> 0).toString(16).padStart(8, '0');
}

test('WASM makes the land that a native build pinned for each seed', () => {
  const lines = pinned.trim().split('\n');
  assert.ok(lines.length > 50);
  const wrong = lines.filter((line) => {
    const [what, map, seed, expected] = line.split(' ');
    const sim =
      what === 'kind'
        ? Sim.on_map(Number(map), Number(seed), 60, 60)
        : Sim.on_custom(new Uint8Array(map.split(',').map(Number)), Number(seed), 60, 60);
    const found = hash(
      sim.river_outline(),
      sim.land_heights(),
      sim.beyond_heights(),
      sim.beyond_water(),
      sim.streams(),
    );
    sim.free();
    return found !== expected;
  });
  assert.deepEqual(wrong, []);
});

test('making a hilly map takes about a second', () => {
  const times = [3, 4, 5].map((seed) => {
    const start = performance.now();
    MapSketch.of_map(6, seed, 60, 60, false).free();
    return performance.now() - start;
  });
  // Several times what it takes on its own: a check shares the machine with other work.
  assert.ok(Math.min(...times) < 5000, `${times}`);
});
