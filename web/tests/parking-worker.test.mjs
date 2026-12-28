import assert from 'node:assert/strict';
import test from 'node:test';
import { ParkingSender } from '../src/parking-worker.ts';
import { Sim } from '../src/pkg/sim_wasm.js';
import {
  CURB_CAR_STRIDE,
  CURB_STRIDE,
  GARAGE_STRIDE,
  LOT_HEADER,
} from '../src/protocol-parking.ts';

test('parking sends layout on reset and edits, activity at most once a second, nothing when idle', () => {
  const sent = [];
  const sender = new ParkingSender((msg, transfer) => {
    sent.push(structuredClone(msg, { transfer }));
  });
  const sim = Sim.empty(3, 10, 10);
  sim.unlock_all();
  sim.build_draft([40, 120, 0, 260, 120, 0], 0);
  assert.ok(sim.place_garage(0, 180, 140));
  sender.send(sim, true, 0);
  assert.equal(sent.length, 1);
  assert.equal(sent[0].curbs.length, 2 * CURB_STRIDE);
  assert.equal(sent[0].garages.length, GARAGE_STRIDE);
  assert.equal(sent[0].lots.length, 0);
  sim.tick(60);
  sender.send(sim, false, 2000);
  assert.equal(sent.length, 1, 'no repeat while idle');

  // Keep real WASM data but control the revision so no citizen timing is needed.
  const state = Object.create(sim);
  let version = sim.parking_activity_version();
  state.parking_activity_version = () => version;
  version++;
  sender.send(state, false, 2010);
  version++;
  sender.send(state, false, 2100);
  assert.equal(sent.length, 2);
  const next = sent.at(-1);
  assert.equal(next.curbs, undefined);
  assert.equal(next.garages, undefined);
  assert.equal(next.lots, undefined);
  assert.equal(next.curbUse.length, 2);
  assert.equal(next.garageUse.length, 1);
  sender.send(state, true, 2101);
  assert.equal(sent.length, 3, 'pause flushes pending occupancy');

  assert.ok(sim.place_crosswalk(100, 120));
  sender.send(state, true, 2102);
  const { curbs } = sent.at(-1);
  assert.equal(curbs[5], 31, '46 m before and 146 m after the crossing');
  assert.equal(curbs[5 + CURB_STRIDE], 31, 'paused edit moves both kerbs');
  assert.equal(sent.at(-1).lots, undefined);
  sender.reset();
  sender.send(sim, true, 2103);
  assert.ok(sent.at(-1).lots);
  assert.ok(sent.at(-1).curbs);
  sim.free();
});

test('real occupancy buffers use stable IDs after edits and agree with the HUD', () => {
  const s = new Sim(7, 4, 3);
  s.unlock_all();
  assert.ok(s.fill_block(60, 60, 11));
  assert.ok(s.fill_block(180, 60, 1));
  s.tick(2000);
  const messages = [];
  new ParkingSender((msg, transfer) => messages.push(structuredClone(msg, { transfer }))).send(
    s,
    true,
  );
  const m = messages[0];
  assert.ok(m.stats.curbUsed > 0 && m.stats.offStalls > 0);
  const sum = (a) => a.reduce((n, x) => n + x, 0);
  assert.equal(sum(m.curbUse), m.stats.curbUsed);
  assert.equal(sum(m.lotUse), m.stats.offUsed);
  assert.equal(m.curbCars.length, CURB_CAR_STRIDE * m.stats.curbUsed);
  let off = 0;
  for (let i = 0; i < m.lots.length; i += LOT_HEADER + 2 * m.lots[i + 8]) {
    off += m.lots[i];
    assert.ok(m.lotUse[m.lots[i + 1]] <= m.lots[i]);
  }
  assert.equal(off, m.stats.offStalls);
  s.free();
});
