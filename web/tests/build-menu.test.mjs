import assert from 'node:assert/strict';
import test from 'node:test';

import { PlantKind } from '../src/protocol.ts';
import { tools } from './main-harness.mjs';

const pressed = (t, id) => t.elements[id].attributes['aria-pressed'] === 'true';
const last = (t, type) => t.messages.findLast((m) => m.type === type);

/** What comes with every city: the preset roads, without lanes to start a design from. */
const presets = (t) =>
  t.reply({
    ...{ type: 'presetDesigns', layouts: [], widths: new Uint8Array(18) },
    sections: new Int16Array([400, 600, 600, 0]),
    ready: { layouts: new Uint8Array(), names: [] },
  });

test('one entry in the list adds a keyboard-reachable item that starts its tool', async () => {
  const t = await tools({
    catalog({ CATEGORIES }) {
      CATEGORIES.find((c) => c.id === 'councilors').items.push({
        id: 'test-turbine',
        label: 'Test turbine',
        tip: 'An item added by one list entry.',
        group: 'Tests',
        picture: { kind: 'plant', plant: PlantKind.Wind },
        tool: { kind: 'plant', plant: PlantKind.Wind },
      });
    },
  });
  const { elements: el, document } = t;
  const category = el['category-councilors'];
  assert.equal(category.localName, 'button', 'a hidden category shows once it has an item');
  assert.equal(category.attributes['aria-label'], 'Councilors');
  // Enter on a focused category opens its items and moves focus to the first one.
  category.focus();
  category.click({ detail: 0 });
  assert.equal(el['items-councilors'].hidden, false);
  assert.equal(document.activeElement, el['test-turbine']);
  const item = el['test-turbine'];
  assert.deepEqual(t.pictures.asked, [], 'pictures wait until the sim has said how wide roads are');
  presets(t);
  assert.equal(item.localName, 'button');
  assert.equal(item.attributes['aria-label'], 'Test turbine');
  assert.match(item.getAttribute('data-tip'), /^Test turbine\nAn item added by one list entry\.$/);
  assert.equal(item.querySelector('img').attributes.alt, 'Test turbine');
  assert.ok(
    t.pictures.asked[0].some((p) => p.kind === 'plant' && p.plant === PlantKind.Wind),
    'its picture is drawn from the model the entry names',
  );
  item.click({ detail: 0 });
  assert.ok(pressed(t, 'test-turbine'));
  assert.equal(el['items-councilors'].hidden, true, 'its board folds to a strip');
  assert.equal(el['build-options'].hidden, false);
  assert.match(el['strip-current'].textContent, /^Test turbine/);
  t.move(10, 20);
  const ask = last(t, 'previewPlant');
  assert.deepEqual([ask.kind, ask.x, ask.y], [PlantKind.Wind, 10, 20]);
  t.click(30, 40);
  assert.deepEqual({ ...last(t, 'placePlant') }, { type: 'placePlant', kind: 2, x: 30, y: 40 });
});

test('a category opens its items without starting a tool; an item starts one', async () => {
  const t = await tools();
  const { elements: el } = t;
  t.pressId('category-roads');
  assert.equal(el['items-roads'].hidden, false);
  assert.equal(el['category-roads'].attributes['aria-expanded'], 'true', 'its row is expanded');
  assert.equal(el['build-options'].hidden, true, 'no options row before a tool is in use');
  t.move(10, 20);
  assert.equal(last(t, 'previewRoad'), undefined, 'opening the category starts nothing');
  t.build('street');
  assert.ok(pressed(t, 'street') && pressed(t, 'straight'));
  assert.equal(el['build-options'].hidden, false);
  assert.equal(el['options-roads'].hidden, false);
  assert.match(el['build-hint'].textContent, /Click the road start/);
  t.pressId('curve');
  assert.ok(pressed(t, 'curve') && !pressed(t, 'straight'), 'an option changes the tool in use');
  t.build('main-road');
  assert.ok(pressed(t, 'main-road') && pressed(t, 'curve'), 'the shape carries over');
  assert.equal(el['items-roads'].hidden, true, 'picking folds the board again');
  t.pressId('category-zones');
  assert.ok(!pressed(t, 'main-road'), 'another category puts the road tool away');
  assert.equal(el['items-roads'].hidden, true);
  assert.equal(el['build-options'].hidden, true);
  t.build('apartments');
  assert.ok(pressed(t, 'apartments'));
  assert.match(el['build-hint'].textContent, /whole blocks/);
  t.build('apartments');
  assert.ok(pressed(t, 'apartments'), 'picking the item in use carries on with it');
  assert.equal(el['items-zones'].hidden, true, 'its board folded');
  t.key('Tab');
  assert.equal(el['items-zones'].hidden, false, 'Tab unfolds the board');
  assert.equal(t.document.activeElement.id, 'apartments', 'and the keyboard goes on from it');
  assert.equal(el['build-options'].hidden, true, 'in place of the strip');
  t.key('Tab');
  assert.equal(el['items-zones'].hidden, true, 'and folds it');
  const siblings = [...el['strip-siblings'].querySelectorAll('button')];
  const [houses] = siblings;
  const named = siblings.slice(0, 3).map((b) => b.getAttribute('aria-label'));
  assert.deepEqual(named, ['Houses', 'Townhouses', 'Apartments'], 'pictures with names');
  houses.focus();
  t.press(houses);
  assert.equal(t.document.activeElement, houses, 'the keyboard keeps its place');
  assert.ok(pressed(t, 'houses'), 'a near neighbour is one click away');
  t.key('Escape');
  assert.equal(el['build-hint'].textContent, '');
  t.key('x');
  assert.equal(
    el['category-zones'].attributes['aria-expanded'],
    'true',
    'a key opens its category',
  );
  t.key('Escape');
  assert.ok(!pressed(t, 'small-shops'));
  assert.equal(el['items-zones'].hidden, true);
  t.pressId('category-power');
  t.key('Escape');
  assert.equal(el['items-power'].hidden, true, 'Esc closes an open row with no tool');
});

test('Bulldoze sits apart at the right of the category bar, before undo and redo, and switches like B', async () => {
  const t = await tools();
  const bar = t.document.querySelector('nav');
  const ids = bar.children.map((b) => b.id || b.attributes.class);
  assert.deepEqual(ids, [
    'category-roads',
    'category-zones',
    'category-quarters',
    'category-power',
    'category-water',
    'category-services',
    'category-transit',
    'divider',
    'bulldoze',
    'divider',
    'undo',
    'redo',
  ]);
  t.pressId('bulldoze');
  assert.ok(pressed(t, 'bulldoze'));
  assert.match(t.elements['build-hint'].textContent, /highlighted road, building or power/);
  t.key('b');
  assert.ok(!pressed(t, 'bulldoze'));
  t.key('B');
  t.pressId('bulldoze');
  assert.ok(!pressed(t, 'bulldoze'), 'a second press puts it away');
});

test('Views shows one view at a time, with a key in words; a tool only borrows it', async () => {
  const t = await tools();
  const { elements: el } = t;
  const latest = (type) => t.previews.findLast((p) => p.type === type);
  const pick = (id) => {
    if (el['views-panel'].hidden) t.pressId('views');
    t.pressId(id);
  };
  assert.equal(el['view-key'].hidden, true);
  pick('view-noise');
  assert.equal(latest('pollutionView').view, 'noise');
  assert.equal(el['views-panel'].hidden, true, 'the key takes the place of the tiles');
  assert.equal(el['view-title'].textContent, 'Noise');
  assert.match(el['view-scale'].textContent, /Quiet.*Loud/);
  pick('view-land');
  assert.ok(pressed(t, 'view-land') && !pressed(t, 'view-noise'));
  pick('view-power');
  assert.equal(latest('powerView').on, true);
  assert.equal(latest('pollutionView').view, 'plain', 'one meaning per lot colour');
  pick('view-land');
  assert.equal(latest('powerView').on, false);
  t.build('water-pump');
  assert.equal(el['view-title'].textContent, 'Water networks');
  t.key('Escape');
  assert.equal(el['view-title'].textContent, 'Land value', 'back when the tool is put away');
  assert.equal(latest('pollutionView').view, 'land');
  assert.ok(el.views.classList.contains('on'));
  t.pressId('view-close');
  assert.equal(el['view-key'].hidden, true);
  assert.equal(latest('pollutionView').view, 'plain');
  assert.ok(!el.views.classList.contains('on'));
});

test('Find lists items by name from anywhere and starts the first on Enter', async () => {
  const t = await tools();
  const { elements: el, document } = t;
  t.key('/');
  const input = el['find-input'];
  assert.equal(document.activeElement, input);
  const type = (text) => {
    input.value = text;
    input.oninput();
    return el['find-results'].children.map((b) => b.textContent);
  };
  assert.deepEqual(type('sch'), [
    'Primary schoolServices',
    'High schoolServices',
    'ClearBulldozer',
  ]);
  assert.deepEqual(type('zebra'), []);
  assert.match(el['find-panel'].textContent, /Nothing to build by that name/);
  type('pum');
  input.onkeydown({ key: 'Enter' });
  assert.equal(el['find-panel'].hidden, true);
  assert.ok(pressed(t, 'water-pump'));
});

test('Traffic and services messages reach the data overlays', async () => {
  const t = await tools();
  const segments = new Float32Array([0, 0, 100, 0, 0, 3, 0.5]);
  const lots = new Float32Array([1, 3, 0, 0, 10, 0, 0, 10]);
  t.reply({ type: 'traffic', segments });
  t.reply({ type: 'services', lots });
  assert.equal(t.previews.findLast((p) => p.type === 'traffic').segments, segments);
  assert.equal(t.previews.findLast((p) => p.type === 'services').lots, lots);
});

test('every control has an accessible name, is a native control, and shows its picture', async () => {
  const t = await tools();
  presets(t);
  const all = [...t.document.body.descendants()];
  const controls = all.filter((el) => el.matches('button, input'));
  assert.ok(controls.length > 60);
  for (const el of controls) {
    if (el.closest('.arm-wrap') || el.id === 'save-badge') continue;
    const name = el.attributes['aria-label'] ?? el.textContent.trim();
    assert.ok(name, `${el.id} has an accessible name`);
    assert.notEqual(el.attributes.tabindex, '-1', `${el.id} can be reached with Tab`);
  }
  const clickable = all.filter((el) => el.onclick || el.events.click);
  // A click beside the menu or a question closes it, as Esc does from the keyboard.
  const beside = ['menu-scrim', 'ask'];
  assert.deepEqual(
    clickable
      .filter((el) => !el.matches('button, input') && !beside.includes(el.id))
      .map((el) => el.id || el.localName),
    [],
    'only native controls take clicks, so Enter and Space work on all of them',
  );
  const menu = t.elements['build-menu'];
  // Undo and redo show line icons instead of pictures; roads show their lanes.
  const buttons = menu.querySelectorAll('button[aria-label]:not(.history-button)');
  assert.ok(buttons.length >= 22, 'every category, item and Clear');
  for (const b of buttons) {
    if (b.id === 'strip-current') continue;
    if (b.id === 'quarter-build') continue; // it spends the money, so it says so in words
    if (b.id === 'block-size') continue; // its choices are lengths, so it says so in words
    if (b.closest('#build-options')) {
      assert.ok(b.querySelector('.lanes, img, svg'), `${b.id} is a picture`);
      continue;
    }
    if (
      b.closest('#items-roads') &&
      !['design-road', 'parking-lot', 'parking-garage'].includes(b.id)
    ) {
      assert.ok(b.querySelector('.lanes'), `${b.id} shows its lanes`);
      continue;
    }
    const img = b.querySelector('img');
    assert.equal(img.attributes.alt, b.attributes['aria-label']);
    assert.equal(img.hidden, false, `${b.id} shows its picture`);
    assert.match(img.src, /^data:image\/png/);
  }
});

test('putting a tool away keeps focus on screen and closes the panel its options opened', async () => {
  const t = await tools();
  const { elements: el, document } = t;
  const focused = () => document.activeElement.id;
  el['category-zones'].focus();
  el['category-zones'].click({ detail: 0 });
  assert.equal(focused(), 'houses');
  el.houses.click({ detail: 0 });
  t.key('Escape', { target: el.houses });
  assert.equal(el['items-zones'].hidden, true);
  assert.equal(focused(), 'category-zones', 'focus moves to the category of the closed board');
  assert.equal(el['category-zones'].attributes['aria-expanded'], 'false');
  t.key('r');
  t.pressId('snaps');
  t.key('Tab');
  assert.equal(el['snaps-panel'].hidden, true, 'the board takes its place too');
  t.key('Tab');
  t.pressId('snaps');
  assert.equal(el['snaps-panel'].hidden, false);
  el['snap-angle'].focus();
  t.key('b', { target: el['snap-angle'] });
  assert.equal(el['options-roads'].hidden, true);
  assert.equal(el['snaps-panel'].hidden, true, 'no Snaps panel without the road tool');
  assert.equal(el.snaps.attributes['aria-expanded'], 'false');
  assert.equal(focused(), 'category-roads');
});

test('the hint line is not read aloud on every cursor move', async () => {
  const t = await tools();
  const hint = t.elements['build-hint'];
  assert.equal(hint.getAttribute('aria-live'), null);
  assert.equal(hint.getAttribute('role'), null);
});

test('a figure shows on the row over its own board only, and leaves with it', async () => {
  const t = await tools();
  const up = () => ['power', 'water', 'fire'].filter((id) => !t.elements[id].hidden);
  assert.deepEqual(up(), []);
  t.pressId('category-power');
  assert.deepEqual(up(), ['power']);
  assert.equal(t.elements.power.closest('.board'), null, 'not on the board');
  t.pressId('category-water');
  assert.deepEqual(up(), ['water']);
  t.pressId('category-roads');
  assert.deepEqual(up(), []);
});
