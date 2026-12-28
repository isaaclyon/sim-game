// Districts (ADR 0099): the worker against the real sim, then the tool and the council's cards.
import assert from 'node:assert/strict';
import test from 'node:test';
import { DistrictRefusal } from '../src/protocol.ts';
import { tools } from './main-harness.mjs';
import { worker } from './worker-harness.mjs';

const last = (t, type) => t.messages.findLast((m) => m.type === type);

test('a district is drawn, made calm and then keeps its borders', async () => {
  const w = await worker(0, 6);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  assert.equal(last(w, 'districts').cells.length, 0);
  const path = [180, 180, 300, 180, 300, 300, 180, 300, 180, 420, 300, 420];
  const ask = async (over = {}) => {
    await w.send({ type: 'previewDistrict', path, erase: false, revision: 7, ...over });
    return last(w, 'districtPreview');
  };
  const plan = await ask();
  assert.deepEqual([plan.revision, plan.refusal, plan.district, plan.isNew], [7, 0, 1, true]);
  await w.send({ type: 'drawDistrict', path, erase: false });
  const map = last(w, 'districts');
  assert.equal(map.names.length, 1);
  assert.ok(map.cells.some((c) => c === 1));
  assert.ok(map.streets.length > 0 && map.streets.every((v, i) => i % 5 !== 4 || v === 0));

  const before = last(w, 'council').council;
  const [d] = before.districts;
  assert.deepEqual([d.id, d.name, d.calm, d.heldUntil], [1, map.names[0].name, false, null]);
  assert.ok(d.streets > 0);
  const version = before.districtsVersion;
  const enact = { type: 'enactIn', district: 1, policy: 0, level: 1, version };
  await w.send({ ...enact, until: before.termDay + 2 });
  assert.equal(last(w, 'council').council.districts[0].calm, false, 'the day moved on');
  await w.send({ ...enact, until: before.termDay, version: version - 1 });
  assert.equal(last(w, 'council').council.districts[0].calm, false, 'its number may be another’s');
  await w.send({ ...enact, until: before.termDay });
  const after = last(w, 'council').council;
  assert.equal(after.left, before.left - 1);
  assert.deepEqual([after.districts[0].calm, after.districts[0].heldUntil], [true, 5]);
  assert.ok(last(w, 'districts').streets.some((v, i) => i % 5 === 4 && v === 1));
  assert.equal((await ask({ erase: true })).refusal, DistrictRefusal.Held);
});

const calm = { id: 2, name: 'Abbey Green', calm: false, heldUntil: null };
const figures = { streets: 14, residents: 650, cars: 40, passing: 21 };
const council = (districts, over = {}) => ({
  type: 'council',
  council: {
    ...{ left: 1, decisions: 2, nextDay: 3, termDay: 5, riders: 0, busCost: 0, fares: 0 },
    ...{ parked: 0, paying: 0, workStalls: 0, drivers: 0 },
    policies: [0, 1, 2].map(() => ({ level: 0, heldUntil: null, unlocked: true })),
    districts,
    districtsVersion: 4,
    ...over,
  },
});

test('a district has a card, from which its streets are made calm', async () => {
  const t = await tools();
  const board = t.document.getElementById('council-panel');
  const cards = () => board.querySelectorAll('article').slice(3);
  t.reply(council([]));
  assert.equal(cards().length, 0);
  t.reply(council([{ ...calm, ...figures }]));
  const [card] = cards();
  const text = () => card.querySelectorAll('p').map((p) => p.textContent);
  assert.ok(
    text().includes(
      '14 streets inside, 650 residents. 21 of 40 cars there now only passing through.',
    ),
  );
  const press = (name) =>
    card
      .querySelectorAll('button')
      .find((b) => !b.hidden && b.textContent.startsWith(name))
      .onclick();
  press('Calm');
  press('Decide on calm streets until day 5');
  assert.deepEqual(
    { ...last(t, 'enactIn') },
    { type: 'enactIn', district: 2, policy: 0, level: 1, until: 5, version: 4 },
  );
  t.reply(council([{ ...calm, ...figures, streets: 0 }]));
  assert.equal(cards()[0], card, 'the same card, so a choice in hand stays');
  assert.ok(text().some((s) => s.startsWith('No street lies inside it yet')));
  t.reply(council([]));
  assert.equal(cards().length, 0);
});

test('a tool picked during a drag does not take its release for a click', async () => {
  const t = await tools();
  t.pressId('category-zones');
  t.build('district');
  t.down(10, 20);
  t.key('b');
  t.up(10, 20);
  assert.ok(!t.messages.some((m) => m.type === 'deleteRoad' || m.type === 'drawDistrict'));
  t.click(10, 20);
  assert.ok(
    t.messages.some((m) => m.type === 'deleteRoad'),
    'the next click is its own',
  );
});
