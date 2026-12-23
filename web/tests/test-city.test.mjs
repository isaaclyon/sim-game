// `?test` on the dev server: a playtest city with everything unlocked, kept apart from the
// player's own (`UnlockAll`).
import assert from 'node:assert/strict';
import test from 'node:test';
import { Era } from '../src/protocol.ts';
import { worker } from './worker-harness.mjs';

function store() {
  const calls = [];
  return {
    calls,
    useTestCity: () => calls.push('test'),
    read: async () => {
      calls.push('read');
      return null;
    },
    write: async () => {},
  };
}

test('a test city starts unlocked and never opens the player’s save', async () => {
  for (const flag of [true, false]) {
    const storage = store();
    const w = await worker(0, 3, storage, false, flag);
    w.ready();
    await w.init;
    assert.deepEqual(storage.calls, flag ? ['test', 'read'] : ['read']);
    const points = [0, 0, 0, 200, 0, 0];
    await w.send({ type: 'buildRoad', id: 1, points, class: 1 });
    const built = w.messages.findLast((m) => m.type === 'buildResult');
    assert.equal(built.success, flag, 'main roads need the town era');
    const { stats } = w.messages.findLast((m) => m.type === 'frame');
    assert.equal(stats.era, flag ? Era.Town : Era.Village);
    if (!flag) continue;
    assert.ok(stats.balance > 90_000_000);
    await w.send({ type: 'newCity', river: false, seed: 1 });
    await w.send({ type: 'buildRoad', id: 2, points, class: 1 });
    const again = w.messages.findLast((m) => m.type === 'buildResult');
    assert.equal(again.success, true, 'a new test city is unlocked too');
  }
});
