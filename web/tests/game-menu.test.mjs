import assert from 'node:assert/strict';
import test from 'node:test';

import { tools } from './main-harness.mjs';
import { STATS } from './stats.mjs';

const PAGES = ['town', 'new', 'settings', 'controls'];
const pages = (t) => PAGES.filter((p) => !t.elements[`menu-${p}`].hidden);

test('Esc puts things away first, then opens the menu, and closes it again', async () => {
  const t = await tools();
  t.key('b');
  t.key('Escape');
  assert.equal(t.elements.menu.hidden, true, 'the bulldozer went away');
  t.key('Escape');
  assert.equal(t.elements.menu.hidden, false);
  assert.equal(t.elements['menu-scrim'].hidden, false);
  assert.equal(t.document.activeElement.id, 'menu-tab-town');
  t.key('Escape');
  assert.equal(t.elements.menu.hidden, true);
  assert.equal(t.elements['menu-scrim'].hidden, true);
});

test('one page shows at a time, the arrow keys go between them, and it opens on the town', async () => {
  const t = await tools();
  t.pressId('menu-button');
  assert.deepEqual(pages(t), ['town']);
  t.pressId('menu-tab-settings');
  assert.deepEqual(pages(t), ['settings']);
  const tab = t.elements['menu-tab-settings'];
  assert.equal(tab.attributes['aria-selected'], 'true');
  t.key('ArrowDown', { target: tab });
  assert.deepEqual(pages(t), ['controls']);
  t.key('ArrowDown', { target: t.document.activeElement });
  assert.deepEqual(pages(t), ['town'], 'round to the first');
  t.pressId('menu-tab-controls');
  t.pressId('menu-close');
  t.pressId('menu-button');
  assert.deepEqual(pages(t), ['town']);
});

test('the open menu keeps the building keys, but not pause, speed and sound', async () => {
  const t = await tools();
  t.pressId('menu-button');
  t.key('b');
  t.key('z', { ctrlKey: true });
  assert.equal(t.canvas.style.cursor ?? '', '');
  t.key(' ');
  assert.deepEqual({ ...t.messages.at(-1) }, { type: 'setSpeed', speed: 0 });
  t.key('n');
  assert.equal(t.sound.toggles, 1);
});

test('Tab goes round inside the menu', async () => {
  const t = await tools();
  t.pressId('menu-button');
  t.pressId('menu-tab-settings');
  const focused = () => t.document.activeElement.id;
  t.key('Tab', { target: t.document.body });
  assert.equal(focused(), 'menu-tab-town', 'in from the page');
  t.key('Tab', { target: t.elements['menu-tab-town'], shiftKey: true });
  assert.equal(focused(), 'weather-sound');
  t.key('Tab', { target: t.elements['weather-sound'] });
  assert.equal(focused(), 'menu-tab-town');
});

test('a press beside the menu closes it only once the click is over', async () => {
  const t = await tools();
  t.pressId('menu-button');
  t.document.events.pointerdown({ target: t.elements['menu-scrim'] });
  assert.equal(t.elements.menu.hidden, false, 'or the town would get the release');
  t.elements['menu-scrim'].click();
  assert.equal(t.elements.menu.hidden, true);
});

test('a new town asks before it replaces one that people live in', async () => {
  const t = await tools();
  const settle = () => new Promise(setImmediate);
  const status = { type: 'cityStatus', ready: true, busy: false, dirty: false, error: null };
  t.reply({ ...status, savedAt: 1000 });
  t.reply({ type: 'townName', name: 'Fernley' });
  assert.equal(t.elements['menu-town-name'].textContent, 'Fernley');
  const none = new Float32Array();
  t.reply({ type: 'frame', agents: none, signals: none, tickMs: 1, stats: STATS });
  t.frame();
  t.pressId('menu-button');
  t.frame();
  assert.match(t.elements['menu-town-facts'].textContent, /^1,234 people\. Spring, day 2, 08:05$/);
  t.pressId('menu-tab-new');
  const starts = () => t.messages.filter((m) => m.type === 'newCity').length;
  t.pressId('new-town-start');
  assert.match(t.asked(), /Leave Fernley\?.*1,234 people/);
  t.key('Escape');
  assert.equal(t.elements.menu.hidden, false, 'Esc is for the question');
  t.pressId('ask-no');
  await settle();
  assert.equal(starts(), 0);
  assert.equal(t.elements.menu.hidden, false, 'back where they were');
  t.pressId('new-town-start');
  t.pressId('ask-yes');
  await settle();
  assert.equal(starts(), 1);
  assert.equal(t.elements.menu.hidden, true);
});

test('Enter in the name field renames the town once, and does not press Rename again', async () => {
  const t = await tools();
  t.pressId('menu-button');
  t.pressId('menu-rename');
  const input = t.elements['menu-town'].querySelector('.name-input');
  input.value = 'Oakhurst';
  let prevented = false;
  input.onkeydown({ key: 'Enter', stopPropagation() {}, preventDefault: () => (prevented = true) });
  assert.deepEqual({ ...t.messages.at(-1) }, { type: 'renameTown', name: 'Oakhurst' });
  assert.ok(prevented, 'or the browser presses the button that gets the focus');
});
