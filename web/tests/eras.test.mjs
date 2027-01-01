import assert from 'node:assert/strict';
import test from 'node:test';

import { Era } from '../src/protocol.ts';
import { tools } from './main-harness.mjs';

const pressed = (t, id) => t.elements[id].attributes['aria-pressed'] === 'true';
const hint = (t) => t.elements['build-hint'].textContent;
const note = (t) => t.document.querySelector('.era-note');
const price = (t, id) => t.elements[id].children.find((c) => c.classList.contains('price'));

/** A frame from the sim with the city's era and population (ADR 0059). */
function frame(t, era, population) {
  t.reply({
    type: 'frame',
    agents: new Float32Array(),
    signals: new Float32Array(),
    tickMs: 1,
    stats: { secondOfDay: 0, population, era, townPopulation: 1500 },
  });
}

test('a village marks main roads and dense zones locked, with the residents still needed', async () => {
  const t = await tools();
  frame(t, Era.Village, 300);
  for (const id of ['main-road', 'offices', 'flats-over-shops']) {
    assert.equal(t.elements[id].getAttribute('aria-disabled'), 'true', id);
    assert.match(
      t.elements[id].getAttribute('data-tip'),
      /Unlocks in the town era, 1,200 more residents needed\./,
    );
    assert.equal(price(t, id).textContent, '', 'the sign over the board says it once');
  }
  assert.ok(note(t).hidden, 'no board, no sign');
  t.pressId('category-zones');
  assert.ok(!note(t).hidden);
  assert.equal(note(t).textContent, 'Unlocks in the town era, 1,200 more residents needed.');
  t.pressId('category-services');
  assert.ok(note(t).hidden, 'nothing on this board waits');
  t.pressId('category-zones');
  for (const id of [
    'street',
    'tree-lined-street',
    'houses',
    'small-shops',
    'light-industry',
    'unzone',
  ])
    assert.equal(t.elements[id].getAttribute('aria-disabled'), null, id);

  frame(t, Era.Town, 1500);
  assert.ok(note(t).hidden, 'it goes when the town arrives');
  for (const id of ['main-road', 'offices', 'flats-over-shops']) {
    assert.equal(t.elements[id].getAttribute('aria-disabled'), null, id);
    assert.doesNotMatch(t.elements[id].getAttribute('data-tip'), /Unlocks/);
    assert.equal(price(t, id).textContent, '');
  }
});

test('a village waits for the town before it builds a nuclear plant', async () => {
  const t = await tools();
  frame(t, Era.Village, 300);
  const locked = (id) => t.elements[id].getAttribute('aria-disabled') === 'true';
  assert.ok(locked('plant-nuclear') && !locked('plant-coal') && !locked('battery'));
  t.pressId('category-power');
  t.build('plant-nuclear');
  assert.equal(hint(t), 'Nuclear plant. Unlocks in the town era, 1,200 more residents needed.');
  frame(t, Era.Town, 1500);
  assert.ok(!locked('plant-nuclear'));
});

test('locked tools are refused with a hint, by key or by the menu', async () => {
  const t = await tools();
  frame(t, Era.Village, 1499);
  t.key('m');
  assert.ok(!pressed(t, 'main-road') && !pressed(t, 'street'), 'no road tool starts');
  assert.equal(hint(t), 'Main road. Unlocks in the town era, 1 more resident needed.');
  assert.equal(t.elements['build-options'].hidden, false, 'the hint shows without a tool');
  t.key('Escape');
  assert.equal(t.elements['build-options'].hidden, true, 'Esc dismisses it');

  // Homes of any size are there from the start (ADR 0109).
  t.key('z');
  t.key('z');
  assert.ok(pressed(t, 'homes'));
  // The third X would switch to flats over shops; the brush in use stays.
  t.key('x');
  assert.ok(pressed(t, 'small-shops'));
  t.key('x');
  assert.ok(pressed(t, 'shops'));
  t.key('x');
  assert.ok(pressed(t, 'shops') && !pressed(t, 'flats-over-shops'));
  assert.match(hint(t), /^Flats over shops\. Unlocks in the town era/);

  t.pressId('category-roads');
  t.build('street');
  t.build('main-road');
  assert.ok(pressed(t, 'street'), 'a street being drawn stays a street');
  t.move(10, 20);
  assert.equal(t.messages.findLast((m) => m.type === 'previewRoad').class, 0);
});

test('the town unlocks them, and roads repaint for the era', async () => {
  const t = await tools();
  frame(t, Era.Village, 0);
  assert.equal(t.rendererEra(), Era.Village, 'village roads are dirt');
  frame(t, Era.Town, 1500);
  assert.equal(t.rendererEra(), Era.Town);
  t.key('m');
  assert.ok(pressed(t, 'main-road'));
  for (let k = 0; k < 3; k++) t.key('x');
  assert.ok(pressed(t, 'flats-over-shops'));
});

test('the town clears a refusal hint, and loading a village puts locked tools away', async () => {
  const t = await tools();
  frame(t, Era.Village, 1499);
  t.key('m');
  assert.match(hint(t), /Unlocks in the town era/);
  frame(t, Era.Town, 1500);
  assert.equal(hint(t), '', 'the hint goes once the town arrives');
  assert.equal(t.elements['build-options'].hidden, true);

  t.key('m');
  assert.ok(pressed(t, 'main-road'));
  frame(t, Era.Village, 10);
  assert.ok(!pressed(t, 'main-road') && !pressed(t, 'street'), 'the main road tool is put away');
  t.key('r');
  assert.ok(pressed(t, 'street'), 'the road tool starts again as a street');

  frame(t, Era.Town, 1500);
  for (let k = 0; k < 3; k++) t.key('x');
  assert.ok(pressed(t, 'flats-over-shops'));
  frame(t, Era.Village, 10);
  assert.ok(!pressed(t, 'flats-over-shops'), 'the brush is put away');
});
