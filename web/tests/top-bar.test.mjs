import assert from 'node:assert/strict';
import test from 'node:test';

import { tools } from './main-harness.mjs';

const STATS = {
  tick: 0,
  day: 2,
  secondOfDay: 8 * 3600 + 5 * 60,
  population: 1234,
  children: 234,
  unemployed: 56,
  unemploymentPercent: 4.538087,
  demand: { residential: 60, commercial: 0, offices: 0, industrial: -60 },
  power: {
    supply: 0,
    starter: 150,
    used: 0,
    demand: 120,
    unpowered: 0,
    waiting: 0,
    stored: 0,
    capacity: 0,
    discharging: 0,
    charging: 0,
    reserve: 0,
    lasts: 0,
    batteriesShort: false,
    fuel: 0,
  },
  water: { supply: 0, used: 0, demand: 0, stored: 0, capacity: 0, dry: 0, waiting: 0 },
  fire: {
    enabled: true,
    threshold: 1000,
    stations: 0,
    trucks: 0,
    freeTrucks: 0,
    burning: 0,
    unattended: 0,
    covered: 0,
    saved: 0,
    destroyed: 0,
  },
  happiness: { average: 50, complaints: [0, 0, 0, 0, 0, 0, 0] },
  education: { adults: [0, 0, 0, 0], unschooled: 0 },
  agents: 9,
  parked: 3,
  awaitingPath: 0,
  entering: 0,
  driving: 2,
  walking: 4,
  cycling: 3,
  walksCompleted: 1,
  tripsCompleted: 4,
  despawnedStuck: 7,
  pathsFailed: 8,
  despawnedByEdit: 9,
  balance: 100_000,
  taxes: 0,
  homeTaxes: 0,
  fares: 0,
  jobTaxes: 0,
  grant: 0,
  upkeep: 0,
  utilities: 0,
};

function show(t, changes = {}) {
  t.reply({
    type: 'frame',
    agents: new Float32Array(),
    signals: new Float32Array(),
    tickMs: 1.5,
    stats: { ...STATS, ...changes },
  });
  t.frame();
}

/** IDs of the page's top-level parts that are showing. */
const showing = (t) =>
  t.document.body.children.filter((el) => !el.hidden).map((el) => el.id || el.localName);

test('while playing, only the top bar and the category bar show', async () => {
  const t = await tools();
  show(t);
  t.elements.opening.remove(); // As `Opening` does.
  assert.deepEqual(showing(t), ['top-bar', 'left-signs', 'build-menu']);
  const menu = t.elements['build-menu'].children.filter((el) => !el.hidden);
  assert.deepEqual(
    menu.map((el) => el.localName),
    ['nav'],
    'no item or options row without a tool',
  );
  const text = t.elements['top-bar'].textContent;
  assert.doesNotMatch(text, /fps|tick|stuck|failed/, 'no developer numbers');
  assert.equal(t.elements.clock.textContent, 'Day 2, 08:05');
  t.reply({ type: 'townName', name: 'Fernhill' });
  show(t);
  assert.equal(t.elements['population-value'].textContent, 'Fernhill, 1,234 people');
  assert.equal(t.elements['wants-label'].textContent, 'Fernhill wants');
  assert.equal(t.elements['wants-value'].textContent, 'Homes');
  show(t, { demand: { residential: 12, commercial: 40, offices: 0, industrial: 9 } });
  assert.equal(t.elements['wants-value'].textContent, 'Shops and homes', 'the most wanted first');
});

test('the backtick key shows the developer numbers', async () => {
  const t = await tools();
  show(t);
  const debug = t.elements.debug;
  assert.equal(debug.hidden, true);
  t.key('`');
  show(t);
  assert.equal(debug.hidden, false);
  for (const line of [/fps/, /tick +1\.50 ms/, /stuck cars +7/, /failed routes +8/, /9 cars/])
    assert.match(debug.textContent, line);
  t.key('`');
  assert.equal(debug.hidden, true);
});

test('population opens its details; a second click or Esc closes them', async () => {
  const t = await tools();
  const { elements: el } = t;
  show(t);
  t.pressId('population');
  assert.equal(el['population-panel'].hidden, false);
  assert.equal(el.population.attributes['aria-expanded'], 'true');
  assert.equal(el['pop-adults'].textContent, '1,000');
  assert.equal(el['pop-children'].textContent, '234');
  assert.equal(el['pop-unemployed'].textContent, '56 (4.5%)');
  assert.equal(el['pop-happiness'].textContent, 'Content (50)');
  assert.equal(el['pop-complaints'].textContent, 'none');
  assert.equal(el['pop-education'].textContent, 'no adults yet');
  show(t, { education: { adults: [150, 0, 600, 250], unschooled: 17 } });
  assert.equal(el['pop-education'].textContent, '15% no school, 60% high school, 25% university');
  assert.equal(el['pop-unschooled'].textContent, '17');
  show(t, { happiness: { average: 81, complaints: [0, 40, 0, 7, 0, 40, 3, 0] } });
  assert.equal(el['pop-happiness'].textContent, 'Happy (81)');
  assert.equal(
    el['pop-complaints'].textContent,
    'no water (40), no job (40), dirty air (7)',
    'the three most common, ties in code order',
  );
  assert.equal(el['pop-driving'].textContent, '2');
  assert.equal(el['pop-walking'].textContent, '4');
  assert.equal(el['pop-cycling'].textContent, '3');
  assert.equal(el['pop-parked'].textContent, '3');
  assert.equal(el['pop-trips'].textContent, '4, 25% on foot');
  t.pressId('population');
  assert.equal(el['population-panel'].hidden, true);
  t.pressId('population');
  t.pressId('money');
  assert.equal(el['population-panel'].hidden, true, 'one panel at a time');
  assert.equal(el['money-panel'].hidden, false);
  t.key('Escape');
  assert.equal(el['money-panel'].hidden, true);
  assert.equal(el.money.attributes['aria-expanded'], 'false');
});

test('a panel opened from the keyboard takes focus, and gives it back when it closes', async () => {
  const t = await tools();
  show(t);
  const { elements: el, document } = t;
  el.money.focus();
  const focused = () => document.activeElement.id;
  el.money.click({ detail: 0 });
  assert.equal(focused(), 'money-panel', 'a panel of figures is read whole');
  t.key('Escape');
  assert.equal(focused(), 'money');
  el['menu-button'].click({ detail: 0 });
  assert.equal(focused(), 'sound', 'the first control that can take focus');
  t.reply({ type: 'cityStatus', ready: true, busy: false, dirty: false, savedAt: 0, error: null });
  t.key('Escape');
  el['menu-button'].click({ detail: 0 });
  assert.equal(focused(), 'save-city');
});

test('power turns red when the town needs more than it has, and its panel says why', async () => {
  const t = await tools();
  const { elements: el } = t;
  show(t);
  assert.equal(el['power-value'].textContent, '80%');
  assert.equal(el.power.classList.contains('warning'), false);
  t.pressId('category-power');
  t.pressId('power');
  assert.equal(el['power-title'].textContent, 'Power');
  show(t, {
    power: {
      supply: 0,
      starter: 150,
      used: 150,
      demand: 300,
      unpowered: 4,
      waiting: 1,
      stored: 0,
      capacity: 0,
      discharging: 0,
      charging: 0,
      reserve: 0,
      lasts: 0,
      batteriesShort: false,
      fuel: 0,
    },
  });
  assert.equal(el['power-value'].textContent, '200%');
  assert.equal(el.power.classList.contains('warning'), true);
  assert.match(el.power.attributes['aria-label'], /not enough power/);
  assert.equal(el['power-title'].textContent, 'Not enough power');
  assert.equal(el['power-needed'].textContent, '300');
  assert.equal(el['power-available'].textContent, '150 (starter 150)');
  assert.equal(el['power-unpowered'].textContent, '4 buildings without power');
  assert.equal(el['power-waiting'].textContent, '1 lot waiting for power');
  assert.match(el['power-advice'].textContent, /Build a plant/);
});

test('power turns red while lots wait for power, even with supply to spare', async () => {
  const t = await tools();
  const { elements: el } = t;
  show(t, {
    power: {
      supply: 100,
      starter: 150,
      used: 248,
      demand: 248,
      unpowered: 0,
      waiting: 3,
      stored: 0,
      capacity: 0,
      discharging: 0,
      charging: 0,
      reserve: 0,
      lasts: 0,
      batteriesShort: false,
      fuel: 0,
    },
  });
  assert.equal(el['power-value'].textContent, '99%');
  assert.equal(el.power.classList.contains('warning'), true);
  assert.match(el.power.attributes['aria-label'], /3 lots waiting for power/);
  t.pressId('category-power');
  t.pressId('power');
  assert.equal(el['power-title'].textContent, 'More power needed');
  assert.equal(el['power-title'].classList.contains('problem'), true);
  assert.match(el['power-advice'].textContent, /need more power to grow/);
  show(t, {
    power: {
      supply: 100,
      starter: 150,
      used: 248,
      demand: 248,
      unpowered: 0,
      waiting: 0,
      stored: 0,
      capacity: 0,
      discharging: 0,
      charging: 0,
      reserve: 0,
      lasts: 0,
      batteriesShort: false,
      fuel: 0,
    },
  });
  assert.equal(el.power.classList.contains('warning'), false);
  assert.equal(el['power-title'].textContent, 'Power');
});

test('Open Zones from the keyboard moves focus to the first zone', async () => {
  const t = await tools();
  const { elements: el, document } = t;
  show(t);
  el.wants.focus();
  el.wants.click({ detail: 0 });
  assert.equal(document.activeElement.id, 'open-zones');
  el['open-zones'].click({ detail: 0 });
  assert.equal(el['items-zones'].hidden, false);
  assert.equal(document.activeElement.id, 'houses');
});

test('the save status opens and closes the menu, and Esc closes it from the link field', async () => {
  const t = await tools();
  const { elements: el } = t;
  assert.equal(el['save-badge'].hidden, true, 'only trouble shows on the sign');
  t.reply({ type: 'cityStatus', ready: true, busy: false, dirty: true, savedAt: 0, error: 'Full' });
  show(t);
  t.pressId('save-badge');
  assert.equal(el.menu.hidden, false);
  assert.equal(el['save-badge'].attributes['aria-expanded'], 'true');
  t.pressId('save-badge');
  assert.equal(el.menu.hidden, true, 'a second click closes it');
  assert.equal(el['save-badge'].attributes['aria-expanded'], 'false');
  t.pressId('menu-button');
  t.key('Escape', { target: el['share-url'] });
  assert.equal(el.menu.hidden, true);
});

test('R/C/I demand bars grow for demand and shrink back for a surplus', async () => {
  const t = await tools();
  show(t);
  const style = (use) => ({ ...t.elements[`demand-${use}`].style });
  assert.deepEqual(style('residential'), { width: '25.0%', left: '50%' });
  assert.deepEqual(style('commercial'), { width: '0.0%', left: '50%' });
  assert.deepEqual(style('industrial'), { width: '25.0%', left: '25.0%' });
  assert.equal(t.elements['demand-industrial'].classList.contains('surplus'), true);
  assert.equal(
    t.elements.demand.attributes['aria-label'],
    'demand: residential +60, commercial 0, offices 0, industrial -60',
  );
});

test('offices have a bar and a place on the sign once the village is a town', async () => {
  const t = await tools();
  const demand = { residential: 12, commercial: 0, offices: 60, industrial: 0 };
  show(t, { demand, era: 1 });
  assert.equal(t.elements['wants-value'].textContent, 'Offices and homes');
  assert.equal(t.elements['demand-offices-row'].hidden, false);
  assert.equal(t.elements['demand-offices'].style.width, '25.0%');
  show(t, { demand: { ...demand, offices: 0 }, era: 0 });
  assert.equal(t.elements['demand-offices-row'].hidden, true);
  assert.doesNotMatch(t.elements.demand.attributes['aria-label'], /offices/);
});

test('speed buttons set the speed and show the one in use', async () => {
  const t = await tools();
  t.pressId('speed-10');
  assert.deepEqual({ ...t.messages.at(-1) }, { type: 'setSpeed', speed: 10 });
  assert.equal(t.elements['speed-10'].attributes['aria-pressed'], 'true');
  assert.equal(t.elements['speed-1'].attributes['aria-pressed'], 'false');
  t.key(' ');
  assert.equal(t.elements['speed-0'].attributes['aria-pressed'], 'true');
});

const FIRE = STATS.fire;

test('fire warns as the town nears the threshold, and turns red for a fire with no truck', async () => {
  const t = await tools();
  const { elements: el } = t;
  show(t, { population: 500 });
  assert.equal(el['fire-value'].textContent, 'No fires yet');
  assert.equal(el.fire.classList.contains('caution'), false);
  show(t, { population: 850 });
  assert.equal(el['fire-value'].textContent, 'Fires at 1,000');
  assert.equal(el.fire.classList.contains('caution'), true, 'amber before fires start');
  assert.equal(el.fire.classList.contains('warning'), false);
  show(t, { population: 1200, fire: { ...FIRE, stations: 1, trucks: 2, freeTrucks: 2 } });
  assert.equal(el['fire-value'].textContent, '1 station');
  assert.equal(el.fire.classList.contains('caution'), false, 'a station answers the warning');
  // A fire burns with no truck on the way: red, and the panel can show it.
  t.reply({
    type: 'fire',
    stations: new Float32Array(),
    fires: new Float32Array([10, 20, 8, 1, 30, 40, 6, 0]),
    ruins: new Float32Array(),
    coverRoads: new Float32Array(),
    coverBuildings: new Float32Array(),
  });
  const burning = { ...FIRE, stations: 1, trucks: 2, freeTrucks: 1, burning: 2, unattended: 1 };
  show(t, { population: 1200, fire: burning });
  assert.equal(el['fire-value'].textContent, '2 burning');
  assert.equal(el.fire.classList.contains('warning'), true);
  t.pressId('category-services');
  t.pressId('fire');
  assert.equal(el['fire-title'].textContent, 'Fire with no truck');
  assert.equal(el['fire-trucks'].textContent, '1 of 2 free');
  assert.match(el['fire-advice'].textContent, /no truck/);
  t.pressId('show-fire');
  const shown = t.previews.filter((p) => p.type === 'showPoint');
  assert.deepEqual(shown.at(-1), { type: 'showPoint', x: 30, y: 40 }, 'the fire with no truck');
  t.pressId('fire-setting');
  assert.deepEqual({ ...t.messages.at(-1) }, { type: 'setFires', on: false });
  show(t, { population: 1200, fire: { ...FIRE, enabled: false } });
  assert.equal(el['fire-value'].textContent, 'Off');
  assert.equal(el['fire-setting'].textContent, 'Turn fires on');
});

test('the fire station tool shows coverage and places a station where clicked', async () => {
  const t = await tools();
  t.key('h');
  assert.deepEqual(t.previews.filter((p) => p.type === 'fireView').at(-1), {
    type: 'fireView',
    on: true,
  });
  t.move(5, 6);
  assert.equal(t.messages.at(-1).type, 'previewStation');
  t.click(5, 6);
  assert.ok(t.messages.some((m) => m.type === 'placeStation' && m.x === 5 && m.y === 6));
  t.key('Escape');
  assert.deepEqual(t.previews.filter((p) => p.type === 'fireView').at(-1), {
    type: 'fireView',
    on: false,
  });
});
