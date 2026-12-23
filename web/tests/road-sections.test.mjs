import assert from 'node:assert/strict';
import test from 'node:test';
import { Sim } from '../src/pkg/sim_wasm.js';
import { lookOf, setDesigns } from '../src/road-designs.ts';
import { roadHalfWidth, roadKerb } from '../src/road-widths.ts';

test('the page lays roads out where the sim says, whichever way a design runs', () => {
  assert.deepEqual([roadHalfWidth(0), roadKerb(0)], [4, 6]);
  assert.deepEqual([roadHalfWidth(8), roadKerb(8)], [6, 8]);
  const sim = new Sim(1, 3, 3);
  sim.unlock_all();
  // A bike lane and a lane back, trees, a lane and a bus lane on.
  const strips = [2, 1, 14, 0, 1, 28, 3, 0, 14, 0, 0, 30, 1, 0, 30];
  const cls = sim.save_design('Elm', true, new Uint8Array(strips));
  setDesigns({
    layouts: sim.designs(),
    names: sim.design_names(),
    sections: sim.design_sections(),
  });
  assert.deepEqual([roadHalfWidth(cls), roadKerb(cls)], [5.8, 8]);
  const edges = (c) => lookOf(c).strips.map((s) => s.left.toFixed(1));
  assert.deepEqual(edges(cls), ['5.8', '4.4', '1.6', '0.2', '-2.8']);
  assert.deepEqual(edges(cls + 1), ['5.8', '2.8', '-0.2', '-1.6', '-4.4']);
  assert.deepEqual(
    lookOf(cls + 1).strips.map((s) => s.back),
    [true, true, false, false, false],
  );
});
