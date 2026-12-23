import assert from 'node:assert/strict';
import test from 'node:test';
import { Snap } from '../src/protocol.ts';
import { tools } from './main-harness.mjs';

const all = Snap.Angle | Snap.Guides | Snap.Length;

test('continuous curves start with a bend then continue with one click per piece', async () => {
  const t = await tools();
  t.elements['continuous-curve'].onclick();
  assert.equal(t.elements['continuous-curve'].attributes['aria-pressed'], 'true');
  t.click(0, 0);
  t.click(40, 0);
  t.click(80, 40);
  let build = t.messages.at(-1);
  assert.equal(build.type, 'buildRoad');
  assert.deepEqual(Array.from(build.points), [0, 0, all, 40, 0, all, 80, 40, all]);
  t.reply({ type: 'buildResult', id: build.id, end: [80, 40], control: [40, 0] });
  t.move(120, 80);
  const preview = t.messages.at(-1);
  assert.equal(preview.type, 'previewRoad');
  assert.equal(preview.plan, true);
  assert.deepEqual(Array.from(preview.points), [80, 40, 8, 120, 80, all, 40, 0, 0]);
  t.click(120, 80);
  build = t.messages.at(-1);
  assert.equal(build.type, 'buildRoad');
  assert.deepEqual(Array.from(build.points), [80, 40, 8, 120, 80, all, 40, 0, 0]);
  t.reply({ type: 'buildResult', id: build.id, end: null });
  t.click(140, 100, 0, true);
  assert.deepEqual(Array.from(t.messages.at(-1).points), [80, 40, 8, 140, 100, 0, 40, 0, 0]);
  const pending = t.messages.at(-1);
  t.key('Escape');
  assert.equal(t.elements['continuous-curve'].attributes['aria-pressed'], 'false');
  t.reply({ type: 'buildResult', id: pending.id, end: [140, 100] });
  t.elements['continuous-curve'].onclick();
  t.click(0, 0);
  t.click(40, 0);
  t.click(80, 40);
  assert.equal(t.messages.at(-1).points.length, 9, 'late replies cannot restart the old chain');
});

test('a new building refreshes a stationary chain and retry preserves both its control and its warning', async () => {
  const t = await tools();
  t.elements['continuous-curve'].onclick();
  t.click(0, 0);
  t.click(40, 0);
  t.click(80, 40);
  t.reply({
    type: 'buildResult',
    id: t.messages.at(-1).id,
    success: true,
    end: [80, 40],
    control: [40, 0],
  });
  t.move(120, 80);
  const preview = t.messages.at(-1);
  const empty = new Float32Array();
  const answer = {
    type: 'roadPreview',
    revision: preview.revision,
    points: new Float32Array([80, 40, 100, 60, 120, 80]),
    stops: new Float32Array([80, 40, 1, 120, 80, 0]),
    guides: empty,
    angles: empty,
    length: 57,
    angle: 0,
    reclass: empty,
    cost: 570,
    affordable: true,
    land: { refusal: 0, bridges: empty, cost: 0 },
  };
  t.reply(answer);
  t.reply({ type: 'buildings', data: empty, ids: new Uint32Array() });
  assert.notEqual(t.messages.at(-1), preview);
  assert.equal(t.messages.at(-1).type, 'previewRoad');
  t.click(120, 80);
  const build = t.messages.at(-1);
  t.reply(answer); // the pre-click refresh is stale too
  const clearance = new Float32Array([1, 3, 90, 50, 97, 50, 97, 58]);
  t.reply({ type: 'buildResult', id: build.id, retry: true, success: false, end: null });
  t.reply({ ...answer, revision: build.id, clearance });
  assert.match(t.elements['road-readout'].textContent, /Demolishes 1 building/);
  t.click(120, 80);
  const retry = t.messages.at(-1);
  assert.deepEqual([...retry.points], [80, 40, Snap.Continue, 120, 80, all, 40, 0, 0]);
  assert.equal(retry.shown, clearance);
  assert.equal(retry.chain, true);
});
