import assert from 'node:assert/strict';
import test from 'node:test';

import { bearing } from '../src/camera.ts';
import { Need, Zone } from '../src/protocol.ts';
import { tools } from './main-harness.mjs';
import { worker } from './worker-harness.mjs';

const plain = (t) => t.previews.findLast((p) => p.type === 'showPoint');
const signs = (t) => t.elements.notices.children.map((el) => el.textContent);
const stats = {
  day: 1,
  secondOfDay: 0,
  population: 0,
  children: 0,
  unemployed: 0,
  unemploymentPercent: 0,
  era: 0,
  townPopulation: 1500,
  demand: { residential: 0, commercial: 0, offices: 0, industrial: 0 },
  power: {
    supply: 0,
    starter: 150,
    used: 0,
    demand: 0,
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
    ...{ enabled: true, threshold: 1000, stations: 0, trucks: 0, freeTrucks: 0, burning: 0 },
    ...{ unattended: 0, covered: 0, saved: 0, destroyed: 0 },
  },
  happiness: { average: 50, complaints: [0, 0, 0, 0, 0, 0, 0] },
  education: { adults: [0, 0, 0, 0], unschooled: 0 },
  balance: 0,
  taxes: 0,
  homeTaxes: 0,
  fares: 0,
  jobTaxes: 0,
  grant: 0,
  upkeep: 0,
  utilities: 0,
  driving: 0,
  walking: 0,
  cycling: 0,
  parked: 0,
  tripsCompleted: 0,
  walksCompleted: 0,
};
function frame(t, changes = {}) {
  t.reply({
    type: 'frame',
    agents: new Float32Array(),
    signals: new Float32Array(),
    tickMs: 0,
    stats: { ...stats, ...changes },
  });
  t.frame();
}
const advice = (need, count, at = [300, 400]) => ({ need, count, here: count, at });

test('a bearing turns with the camera', () => {
  const at = (...args) => {
    const { distance, degrees } = bearing(...args);
    return [Math.round(distance), Math.round(degrees)];
  };
  assert.deepEqual(at(0, 100, 0), [100, 0], 'north is up');
  assert.deepEqual(at(100, 0, 0), [100, 90], 'east is right');
  assert.deepEqual(at(100, 0, -Math.PI / 2), [100, 0], 'facing east, east is up');
  assert.deepEqual(at(0, -50, 0), [50, 180]);
});

test('signs say what the town lacks, point the way, and lead there and to its board', async () => {
  const t = await tools();
  t.reply({
    type: 'advice',
    signs: [
      advice(Need.PowerToGrow, 12, null),
      advice(Need.PrimarySchool, 345),
      advice(Need.Shops, 1),
      advice(Need.Jobs, 90, null),
    ],
  });
  frame(t);
  assert.deepEqual(signs(t), [
    'More power12 lots are waiting to grow',
    'Primary school345 children have no seat500 m',
    'Shops1 person has none to walk to500 m',
  ]);
  const { elements: el } = t;
  const needs = (id) => !el[id].querySelector('.diamond').hidden;
  assert.ok(needs('category-services') && needs('primary-school') && !needs('high-school'));
  assert.ok(needs('category-zones') && needs('small-shops') && !needs('category-water'));
  t.press(el.notices.children[1]);
  assert.deepEqual([plain(t).x, plain(t).y], [300, 400]);
  assert.equal(el['items-services'].hidden, false);
  // A house on fire with no truck coming goes first.
  t.reply({
    type: 'fire',
    stations: new Float32Array(),
    fires: new Float32Array([1, 2, 8, 1, 60, 80, 6, 0]),
    ruins: new Float32Array(),
    coverRoads: new Float32Array(),
    coverBuildings: new Float32Array(),
  });
  t.frame();
  assert.match(signs(t)[0], /^House on fireNo truck is on its way100 m$/);
  assert.equal(signs(t).length, 3);
  // A view that explains a need shows its sign, which then leaves the left.
  t.key('Escape');
  t.pressId('views');
  t.pressId('view-schools');
  t.frame();
  assert.match(el['view-advice'].textContent, /345 children have no seat/);
  assert.ok(signs(t).every((s) => !s.includes('345')));
  t.pressId('menu-button');
  t.pressId('menu-tab-settings');
  t.pressId('signs-setting');
  t.frame();
  assert.deepEqual(signs(t), [], 'and they can be turned off');
});

test('a town that lacks only batteries is sent to the battery, not to a plant', async () => {
  const t = await tools();
  const needs = (id) => !t.elements[id].querySelector('.diamond').hidden;
  for (const [need, words] of [
    [Need.BatteriesToGrow, 'Batteries190 lots wait for power at night'],
    [Need.Batteries, 'Dark at night190 buildings need batteries'],
  ]) {
    t.reply({ type: 'advice', signs: [advice(need, 190, null)] });
    frame(t);
    assert.deepEqual(signs(t), [words]);
    assert.ok(needs('battery') && !needs('plant-solar') && !needs('plant-coal'));
  }
  // Batteries that only have to charge: a sign, and nothing on the board to buy.
  for (const [need, words] of [
    [Need.ChargingToGrow, '190 lots wait for them to fill'],
    [Need.Charging, '190 buildings are dark until they fill'],
  ]) {
    t.reply({ type: 'advice', signs: [advice(need, 190, null)] });
    frame(t);
    assert.deepEqual(signs(t), [`Batteries are charging${words}`]);
    assert.ok(!needs('battery') && !needs('plant-solar') && !needs('category-power'));
  }
  t.reply({ type: 'advice', signs: [advice(Need.PowerToGrow, 190, null)] });
  frame(t);
  assert.ok(!needs('battery') && needs('plant-solar'));
});

test('a plant the village has not unlocked is not marked as the answer', async () => {
  const t = await tools();
  const needs = (id) => !t.elements[id].querySelector('.diamond').hidden;
  frame(t, { era: 0, townPopulation: 1500 });
  t.reply({ type: 'advice', signs: [advice(Need.PowerToGrow, 12, null)] });
  assert.ok(needs('plant-solar') && needs('category-power') && !needs('plant-nuclear'));
  frame(t, { era: 1, townPopulation: 1500 });
  assert.ok(needs('plant-nuclear'), 'until the town era');
});

test('the welcome sign ticks off the first jobs and marks a sample street', async () => {
  const t = await tools();
  const { elements: el } = t;
  const sample = () => t.previews.findLast((p) => p.type === 'sample')?.on ?? false;
  const states = () => el['guide-steps'].children.map((li) => li.dataset.state);
  frame(t);
  assert.equal(el.guide.hidden, true, 'nothing before the city is known');
  const roads = (n) =>
    t.reply({ type: 'roads', segments: new Float32Array(n), bounds: [0, 0, 1, 1] });
  roads(0);
  t.reply({ type: 'townName', name: 'Fernhill' });
  t.frame();
  assert.equal(el.guide.hidden, false);
  assert.equal(el['guide-name'].textContent, 'Fernhill');
  assert.deepEqual(states(), ['now', '', '', '']);
  assert.equal(sample(), true);
  t.press(el['guide-steps'].querySelector('button'));
  assert.equal(el['items-roads'].hidden, false, 'a stop opens its board');
  t.build('street');
  t.frame();
  assert.equal(sample(), false, 'the road tool has the grass to itself');
  roads(5);
  t.reply({ type: 'zones', cells: new Uint8Array([0, 1, 3]), layout: [0, 0, 8, 3, 1] });
  t.frame();
  assert.deepEqual(states(), ['done', 'done', 'done', 'now']);
  frame(t, { population: 400 });
  assert.equal(el.guide.hidden, true, 'a town that has grown needs no guide');
  frame(t, { population: 3 });
  t.pressId('guide-skip');
  t.frame();
  assert.equal(el.guide.hidden, true);
});

test('Rename edits the name in place: Enter keeps it, Esc does not', async () => {
  const t = await tools();
  const { elements: el } = t;
  t.reply({ type: 'townName', name: 'Fernhill' });
  frame(t, { population: 5 });
  t.pressId('population');
  const edit = (name, key) => {
    t.pressId('town-rename');
    const input = el['population-panel'].querySelector('input');
    assert.equal(input.value, 'Fernhill');
    input.value = name;
    input.onkeydown({ key, stopPropagation() {} });
    assert.equal(el['town-name'].hidden, false);
  };
  edit('Oakhurst', 'Escape');
  assert.ok(!t.messages.some((m) => m.type === 'renameTown'));
  edit(' Oakhurst ', 'Enter');
  assert.deepEqual({ ...t.messages.at(-1) }, { type: 'renameTown', name: 'Oakhurst' });
});

test('the worker names towns, saves the name with them, and says what they lack', async () => {
  const w = await worker(0, 5);
  w.ready();
  await w.init;
  const last = (type) => w.messages.findLast((m) => m.type === type);
  assert.ok(last('townName').name.length > 2, 'a fresh town has a name');
  await w.send({ type: 'renameTown', name: '  New   Leeds ' });
  assert.equal(last('townName').name, 'New Leeds');
  await w.send({ type: 'exportCity' });
  const { bytes } = last('cityFile');
  await w.send({ type: 'newCity' });
  assert.notEqual(last('townName').name, 'New Leeds');
  await w.send({ type: 'openCity', bytes: bytes.slice() });
  assert.equal(last('townName').name, 'New Leeds', 'the name travels with the city');
  await w.send({ type: 'setSpeed', speed: 1 });
  assert.deepEqual([...(last('advice')?.signs ?? [])], []);
  for (const x of [60, 180, 300, 420]) await w.send({ type: 'fillBlock', x, y: 60, zone: 1 });
  for (let i = 0; i < 3000 && !last('advice')?.signs.length; i++) w.advance(101);
  const [sign] = last('advice').signs;
  assert.ok(sign.count > 0 && Object.values(Need).includes(sign.need));
  await w.send({ type: 'newCity' });
  assert.deepEqual([...last('advice').signs], [], 'a fresh town clears the last one’s signs');
});

test('a building lists its people, and one of them can be inspected by ID', async () => {
  const w = await worker(0, 3);
  w.ready();
  await w.init;
  await w.send({ type: 'fillBlock', x: 60, y: 60, zone: 1 });
  for (let i = 0; i < 1500; i++) w.advance(101);
  const { ids } = w.messages.findLast((m) => m.type === 'buildings');
  let building;
  for (const id of ids) {
    await w.send({ type: 'inspectBuilding', building: id, selection: 1 });
    building = w.messages.at(-1).building;
    if (building.people.length > 1) break;
  }
  assert.ok(building.people.length > 1 && building.people.length <= building.occupied);
  assert.ok(building.ground.length >= 6, 'the outline of its lot');
  const [first] = building.people;
  assert.equal(first.home.building, building.building);
  await w.send({ type: 'inspectCitizen', citizen: first.id, selection: 2 });
  const reply = w.messages.findLast((m) => m.type === 'citizen');
  assert.deepEqual([reply.type, reply.selection], ['citizen', 2]);
  assert.equal(reply.citizen.name, first.name);
});

test('the welcome sign counts townhouses as homes, and flats over shops as homes and work', async () => {
  const ticked = async (zone) => {
    const t = await tools();
    const segments = new Float32Array([0, 0, 100, 0, 0]);
    t.reply({ type: 'roads', segments, bridges: new Float32Array(), bounds: [0, 0, 100, 0] });
    t.reply({ type: 'zones', cells: new Uint8Array([zone]), layout: [0, 0, 8, 1, 1] });
    frame(t);
    return [...t.elements['guide-steps'].children]
      .slice(1, 3)
      .map((li) => li.classList.contains('done'));
  };
  assert.deepEqual(await ticked(Zone.Townhouse), [true, false]);
  assert.deepEqual(await ticked(Zone.Mixed), [true, true]);
  assert.deepEqual(await ticked(Zone.Office), [false, true]);
});

test('a town from before dividers worked is told once', async () => {
  const t = await tools();
  const empty = new Uint8Array();
  const presets = (dividersNew) =>
    t.reply({
      type: 'presetDesigns',
      layouts: Array(9).fill(empty),
      widths: new Uint8Array(21),
      sections: new Int16Array(36),
      ready: { layouts: empty, names: [] },
      dividersNew,
    });
  presets(false);
  frame(t);
  assert.deepEqual(signs(t), []);
  presets(true);
  frame(t);
  assert.match(signs(t)[0], /^Barriers now work/);
  t.press(t.elements.notices.children[0]);
  t.frame();
  assert.deepEqual(signs(t), []);
});
