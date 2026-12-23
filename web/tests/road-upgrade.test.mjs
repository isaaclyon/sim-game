import assert from 'node:assert/strict';
import test from 'node:test';

import { RoadClass } from '../src/protocol.ts';
import { tools } from './main-harness.mjs';

const pressed = (t, id) => t.elements[id].attributes['aria-pressed'] === 'true';
const hint = (t) => t.elements['build-hint'].textContent;
const lastUpgrade = (t) => t.previews.findLast((p) => p.type === 'upgrade');

test('Upgrade under Roads highlights the road under the cursor and a click sets its class (ADR 0050)', async () => {
  const t = await tools();
  t.pressId('category-roads');
  t.build('main-road');
  const option = t.elements['upgrade-road'];
  assert.equal(option.localName, 'button', 'a native, keyboard-reachable control');
  assert.equal(option.getAttribute('aria-label'), 'Upgrade', 'named by its label');
  t.pressId('upgrade-road');
  assert.ok(pressed(t, 'upgrade-road'));
  assert.ok(pressed(t, 'main-road'), 'the item picks the class roads take');
  assert.equal(pressed(t, 'straight'), false);
  assert.ok(!t.elements.straight.closest('[hidden]'), 'a shape goes back to drawing');
  assert.ok(t.elements.snaps.closest('[hidden]') ?? t.elements.snaps.hidden, 'nothing to snap');
  assert.match(hint(t), /Click a road to make it a main road/);

  t.move(50, 3);
  const ask = t.messages.at(-1);
  assert.deepEqual(
    { ...ask },
    { type: 'previewRoadClass', x: 50, y: 3, class: RoadClass.Main, revision: ask.revision },
  );
  const segment = new Float32Array([0, 0, 100, 0]);
  t.reply({
    type: 'roadClassPreview',
    from: RoadClass.Street,
    revision: ask.revision,
    segment,
    cost: 1500,
    affordable: true,
  });
  assert.deepEqual(lastUpgrade(t), {
    type: 'upgrade',
    segment,
    ok: true,
    roadClass: RoadClass.Main,
  });
  const readout = t.elements['road-readout'];
  assert.match(readout.textContent, /Street.*Main road.*\$1,500 to change/, 'from, to and price');

  t.click(50, 3);
  assert.deepEqual(
    { ...t.messages.at(-1) },
    { type: 'setRoadClass', id: t.messages.at(-1).id, x: 50, y: 3, class: RoadClass.Main },
  );
  assert.ok(pressed(t, 'upgrade-road'), 'the tool stays on for the next road');

  t.move(60, 3);
  const dear = t.messages.at(-1);
  t.reply({
    type: 'roadClassPreview',
    from: RoadClass.Street,
    revision: dear.revision,
    segment,
    cost: 90_000,
    affordable: false,
  });
  assert.equal(lastUpgrade(t).ok, false, 'drawn in the refusal red');
  assert.match(readout.textContent, /Not enough money: \$90,000/);
});

test('Upgrade drops stale answers, follows the class keys and leaves the other keys alone', async () => {
  const t = await tools();
  t.pressId('category-roads');
  t.build('street');
  t.pressId('upgrade-road');
  t.move(10, 0);
  const old = t.messages.at(-1);
  t.key('m');
  assert.ok(pressed(t, 'main-road'));
  assert.ok(pressed(t, 'upgrade-road'), 'M switches the class, not the tool');
  assert.match(hint(t), /make it a main road/);
  const segment = new Float32Array([0, 0, 100, 0]);
  t.reply({ type: 'roadClassPreview', revision: old.revision, segment, cost: 0, affordable: true });
  assert.equal(lastUpgrade(t), undefined, 'an answer for the old class is dropped');
  t.move(10, 0);
  assert.deepEqual(
    [t.messages.at(-1).type, t.messages.at(-1).class],
    ['previewRoadClass', RoadClass.Main],
  );

  t.key('r');
  assert.ok(pressed(t, 'straight'), 'R still starts a straight road');
  assert.equal(pressed(t, 'upgrade-road'), false);
  // One question is in flight at a time; its late answer is not drawn by the road tool.
  const late = t.messages.at(-1);
  const drawn = t.previews.length;
  t.reply({
    type: 'roadClassPreview',
    revision: late.revision,
    segment,
    cost: 0,
    affordable: true,
  });
  assert.equal(t.previews.length, drawn);
  t.move(20, 0);
  assert.equal(t.messages.at(-1).type, 'previewRoad');
  t.pressId('upgrade-road');
  t.key('Escape');
  assert.equal(pressed(t, 'upgrade-road'), false);
  assert.equal(hint(t), '');
});

test('a draft that follows roads says and shows which roads change class (ADR 0048)', async () => {
  const t = await tools();
  t.key('r');
  t.click(0, 0);
  t.move(100, 0);
  const ask = t.messages.at(-1);
  // The sim's answer: the draft runs along a main road from (0, 0) to (100, 0).
  const reclass = new Float32Array([2, 0, 0, 100, 0]);
  const preview = (revision, more, cost, affordable) => ({
    type: 'roadPreview',
    revision,
    stops: new Float32Array([0, 0, 1, 100, 0, 1]),
    points: new Float32Array([0, 0, 100, 0]),
    guides: new Float32Array(),
    angles: new Float32Array(),
    length: 100,
    angle: Number.NaN,
    cost,
    affordable,
    reclass: more,
  });
  t.reply(preview(ask.revision, reclass, 0, true));
  assert.match(hint(t), /^Changes 1 road to street\. Click the road end/);
  const drawn = t.previews.findLast((p) => p.type === 'road');
  assert.deepEqual(drawn.reclass, reclass, 'the changing road is drawn at its new class');

  t.key('m');
  const two = new Float32Array([2, 0, 0, 50, 0, 2, 50, 0, 100, 0]);
  t.reply(preview(t.messages.at(-1).revision, two, 1240, true));
  assert.match(hint(t), /^Upgrades 2 roads to main road\./);

  t.build('tree-lined-street');
  assert.equal(t.messages.at(-1).class, RoadClass.TreeLined);
  t.reply(preview(t.messages.at(-1).revision, two, 600, true));
  assert.match(hint(t), /^Changes 2 roads to tree-lined street\./);

  t.reply(preview(t.messages.at(-1).revision, new Float32Array(), 1000, true));
  assert.doesNotMatch(hint(t), /road to|roads to/, 'no hint when nothing changes class');
});

test('One-way asks again to turn a street round and warns of buildings it would cut off (ADR 0066)', async () => {
  const t = await tools();
  t.pressId('category-roads');
  t.build('one-way-street');
  t.pressId('upgrade-road');
  assert.match(hint(t), /make it a one-way street, again to turn it round/);
  t.move(50, 3);
  const segment = new Float32Array([0, 0, 100, 0]);
  const cutOff = new Float32Array([12, 2, 100, 0, 200, 0]);
  const answer = { type: 'roadClassPreview', segment, cost: 200, affordable: true };
  const reply = (more) => t.reply({ ...answer, ...more, revision: t.messages.at(-1).revision });
  reply({ from: RoadClass.Street, cutOff });
  const warning = /12 buildings would have no way in or out by car/;
  assert.match(t.elements['road-readout'].textContent, warning);
  assert.deepEqual(t.previews.at(-1), { type: 'cutOff', cutOff });

  t.move(51, 3);
  reply({ from: RoadClass.OneWayBack, cost: 0 });
  assert.doesNotMatch(t.elements['road-readout'].textContent, warning);
  assert.match(t.elements['road-readout'].textContent, /Turn it round/);
});

test('both tools warn about lost buildings; a placed site refuses the widening (ADR 0079)', async () => {
  const t = await tools();
  t.pressId('category-roads');
  t.build('main-road');
  t.pressId('upgrade-road');
  const clearance = new Float32Array([1, 4, 10, 6, 20, 6, 20, 30, 10, 30]);
  const answer = {
    type: 'roadClassPreview',
    segment: new Float32Array([0, 0, 100, 0]),
    from: RoadClass.Street,
    cost: 1500,
    affordable: true,
  };
  const sign = t.elements['road-readout'];
  t.move(20, 1);
  t.reply({ ...answer, revision: t.messages.at(-1).revision, clearance });
  assert.match(sign.textContent, /Demolishes 1 building$/);
  assert.deepEqual(t.previews.at(-1), { type: 'clearance', clearance, refused: false });
  t.move(55, 1);
  t.reply({ ...answer, revision: t.messages.at(-1).revision, clearance: new Float32Array([-4]) });
  assert.match(sign.textContent, /school is in the way/);
  assert.equal(lastUpgrade(t).ok, false);
  t.move(65, 1);
  t.reply({ ...answer, revision: t.messages.at(-1).revision, clearance: new Float32Array([-5]) });
  assert.match(sign.textContent, /public space is in the way/);
  assert.equal(lastUpgrade(t).ok, false);
  t.pressId('straight');
  t.click(0, 0);
  t.move(100, 0);
  t.reply({
    type: 'roadPreview',
    revision: t.messages.at(-1).revision,
    stops: new Float32Array([0, 0, 1, 100, 0, 1]),
    points: answer.segment,
    guides: new Float32Array(),
    angles: new Float32Array(),
    length: 100,
    angle: Number.NaN,
    cost: 1500,
    affordable: true,
    reclass: new Float32Array([2, 0, 0, 100, 0]),
    clearance,
  });
  assert.match(sign.textContent, /Demolishes 1 building$/);
  assert.deepEqual(
    t.previews.findLast((p) => p.type === 'clearance'),
    { type: 'clearance', clearance, refused: false },
  );
});

test('a placed piece refuses a new road before and after the click (ADR 0085)', async () => {
  const t = await tools();
  t.pressId('category-roads');
  t.build('street');
  t.pressId('straight');
  t.click(0, 0);
  t.move(100, 0);
  const clearance = new Float32Array([-3, 4, 40, -9, 60, -9, 60, 9, 40, 9]);
  const answer = {
    type: 'roadPreview',
    stops: new Float32Array([0, 0, 0, 100, 0, 0]),
    points: new Float32Array([0, 0, 100, 0]),
    guides: new Float32Array(),
    angles: new Float32Array(),
    length: 100,
    angle: Number.NaN,
    cost: 1000,
    affordable: false,
    reclass: new Float32Array(),
    clearance,
  };
  t.reply({ ...answer, revision: t.messages.at(-1).revision });
  const sign = t.elements['road-readout'];
  assert.equal(sign.textContent, 'A fire station is in the way', 'before the price');
  assert.deepEqual(
    t.previews.findLast((p) => p.type === 'clearance'),
    { type: 'clearance', clearance, refused: true },
    'the station is shown and the road drawn red',
  );
  t.click(100, 0);
  const { id } = t.messages.at(-1);
  t.reply({ type: 'buildResult', id, success: false, end: null });
  assert.match(hint(t), /^A fire station is in the way\./);
});
