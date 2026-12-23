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
  assert.equal(last(w, 'roadClassPreview').crosswalksLost, 1);
  await w.send({ type: 'undo', id: 2 });
  assert.equal(last(w, 'frame').crosswalks.length, 0);
});
