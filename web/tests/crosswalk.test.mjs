import assert from 'node:assert/strict';
import test from 'node:test';
import { tools } from './main-harness.mjs';
import { worker } from './worker-harness.mjs';

const last = (w, type) => w.messages.findLast((m) => m.type === type);

test('standalone crossing preview, placement, road warning and undo', async () => {
  const w = await worker(0);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  const { prices } = last(w, 'cityReset');
  assert.deepEqual({ ...prices.crosswalk }, { cost: 100, upkeep: 1 });
  const t = await tools();
  t.reply({ type: 'cityReset', speed: 0, prices });
  t.pressId('category-services');
  t.build('crosswalk');
  t.move(20, 40);
  const spot = { x: 0, y: 60 };
  await w.send({ type: 'previewCrosswalk', ...spot, revision: 1 });
  const preview = last(w, 'crosswalkPreview');
  assert.equal(preview.reason, 0);
  assert.equal(preview.outline.length, 10);
  await w.send({ type: 'placeCrosswalk', ...spot });
  assert.deepEqual([...last(w, 'frame').crosswalks.slice(4)], [1, 0]);
  await w.send({
    type: 'previewCrosswalk',
    ...spot,
    revision: last(t, 'previewCrosswalk').revision,
  });
  t.reply(last(w, 'crosswalkPreview'));
  assert.match(t.elements['build-hint'].textContent, /near another crosswalk/);
  await w.send({ type: 'previewRoadClass', ...spot, class: 6, revision: 3 });
  const shown = last(w, 'roadClassPreview').clearance;
  assert.deepEqual([...shown.slice(0, 2)], [1, 1]);
  await w.send({ type: 'undo', id: 2, shown });
  assert.equal(last(w, 'frame').crosswalks.length, 0);
});

const crossing = { x: -900, y: -1000 };
const road = { type: 'buildRoad', id: 1, points: [-1000, -1000, 0, -800, -1000, 0], class: 0 };
const edge = [-900, -1040, 0, -900, -960, 0];
const clear = { type: 'deleteRoad', x: -950, y: -1000 };
const actions = [
  { type: 'buildRoad', points: edge, class: 0 },
  { type: 'buildGrid', points: edge, class: 0, cursor: [-820, -960], cell: 80 },
  { type: 'setRoadClass', ...crossing, class: 6 },
  clear,
  { type: 'undo' },
  { type: 'redo' },
];
async function withCrossing() {
  const w = await worker(0);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  await w.send(road);
  await w.send({ type: 'placeCrosswalk', ...crossing });
  assert.equal(last(w, 'frame').crosswalks.length, 6);
  return w;
}
for (const action of actions)
  test(`${action.type} waits until this exact crossing has been shown`, async () => {
    const w = await withCrossing();
    if (action.type === 'redo') {
      await w.send({ ...clear, id: 2, shown: new Float32Array([1, 1, -900, -1000]) });
      await w.send({ type: 'undo', id: 3 });
    }
    const before = last(w, 'frame');
    for (const shown of [undefined, new Float32Array([1, 1, -905, -1000])]) {
      await w.send({ ...action, id: 4, shown });
      const answer = w.messages.at(-1);
      assert.equal(last(w, 'frame'), before);
      if (action.type === 'undo' || action.type === 'redo') assert.equal(answer.keyId, 4);
      else assert.equal(last(w, 'buildResult').retry, true);
      assert.deepEqual([...(answer.lost ?? answer.clearance)], [1, 1, -900, -1000]);
    }
    const fresh = w.messages.at(-1);
    await w.send({ ...action, id: 5, shown: fresh.lost ?? fresh.clearance });
    assert.equal(last(w, 'frame').crosswalks.length, 0);
  });
test('a highlighted crossing can be cleared in one click without deleting its road', async () => {
  const w = await withCrossing();
  const roads = last(w, 'roads');
  await w.send({ type: 'previewBulldoze', ...crossing, revision: 3 });
  const { clearance, segment } = last(w, 'bulldozePreview');
  assert.equal(segment.length, 10);
  await w.send({ type: 'deleteRoad', id: 4, ...crossing, shown: clearance });
  assert.equal(last(w, 'frame').crosswalks.length, 0);
  assert.equal(last(w, 'roads'), roads);
});
