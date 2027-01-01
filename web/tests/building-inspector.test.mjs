import assert from 'node:assert/strict';
import test from 'node:test';
import { tools } from './main-harness.mjs';

const work = { building: 40, zone: 6 };
const ada = {
  id: 1,
  name: 'Ada Moreno',
  resident: true,
  agent: 3,
  age: 34,
  child: false,
  grewUp: false,
  wantsHome: false,
  activity: 1,
  home: { building: 9, zone: 2 },
  job: work,
  school: null,
  destination: null,
  location: work,
  driving: false,
  onFoot: false,
  cycling: false,
  riding: false,
  trip: null,
  mood: 60,
  complaints: [],
  commute: 0,
  education: 2,
};
const hugo = { ...ada, id: 2, name: 'Hugo Moreno', age: 7, child: true, activity: 0 };
const home = {
  building: 9,
  zone: 2,
  capacity: 84,
  occupied: 53,
  commuters: 0,
  closing: false,
  works: null,
  powered: true,
  watered: true,
  seats: null,
  pupils: null,
  taxCents: 14_310,
  payers: 53,
  condition: 5,
  land: 158,
  site: 2 | 32,
  next: null,
  hold: null,
  people: [ada, hugo],
  ground: new Float32Array([0, 0, 10, 0, 10, 10, 0, 10]),
};
const asks = (t) => t.messages.filter((m) => m.type === 'inspectBuilding');
const text = (t) => t.card();
function select(t, building = home) {
  t.buildings.at = building.building;
  t.click(5, 5);
  const ask = asks(t).at(-1);
  assert.ok(ask, 'a building is selected');
  assert.equal(ask.building, building.building);
  t.reply({ type: 'building', selection: ask.selection, building });
  return ask;
}

test('homes show who lives there, their spot and their tax, and lead to each person', async () => {
  const t = await tools();
  const ask = select(t);
  assert.equal(t.elements.inspector.hidden, false);
  assert.match(text(t), /^Apartments$/m);
  assert.match(text(t), /^53 people, room for 31 more$/m);
  assert.match(text(t), /^Ada Moreno, 34: At work, factory$/m);
  assert.match(text(t), /^Hugo Moreno, 7: No school seat, home all day$/m);
  assert.match(text(t), /^and 51 more$/m);
  assert.match(text(t), /^A good spot$/m);
  assert.match(text(t), /^Fire cover$/m);
  assert.match(text(t), /^No shops$/m);
  assert.match(text(t), /^Run-down: noisy street$/m);
  assert.match(text(t), /^Spoiled by noise$/m);
  assert.match(text(t), /^Pays in tax: \$143\.10 an hour$/m);
  assert.match(text(t), /^Per adult: \$2\.70$/m);
  const marked = t.previews.findLast((p) => p.type === 'highlight').ground;
  assert.equal(marked, home.ground, 'its lot is outlined on the map');
  assert.equal(t.elements.follow.hidden, true);
  t.key('f');
  assert.notEqual(t.elements.follow.attributes['aria-pressed'], 'true');
  // A refresh keeps the row under the pointer, so a click on it lands.
  const row = t.elements['inspector-people'].querySelector('button');
  const away = { ...ada, destination: work, driving: true };
  const people = [away, hugo];
  t.reply({ type: 'building', selection: ask.selection, building: { ...home, people } });
  assert.equal(t.elements['inspector-people'].querySelector('button'), row);
  assert.match(text(t), /^Ada Moreno, 34: Driving to work$/m);
  t.press(row);
  const asked = t.messages.at(-1);
  assert.deepEqual([asked.type, asked.citizen], ['inspectCitizen', 1]);
  t.reply({ type: 'citizen', selection: asked.selection, citizen: away });
  assert.match(text(t), /^Ada Moreno$/m);
  assert.equal(t.previews.findLast((p) => p.type === 'highlight').ground.length, 0);
  t.pressId('inspector-home');
  const visit = asks(t).at(-1);
  t.reply({ type: 'building', selection: visit.selection, building: home });
  const { x, y } = t.previews.findLast((p) => p.type === 'showPoint');
  assert.deepEqual([x, y], [5, 5], 'the camera goes to the middle of the lot');
});

test('a building site says how far it is and when it opens', async () => {
  const t = await tools();
  const empty = { ...home, occupied: 0, people: [], payers: 0, jobs: 0 };
  select(t, { ...empty, works: { done: 30, minutesLeft: 400 } });
  assert.match(text(t), /^Under construction$/m);
  assert.match(text(t), /^Frame going up\nOpens in 7 hours$/m);
  assert.match(text(t), /^Room for: 84 people$/m);
  assert.doesNotMatch(text(t), /tax|full/i);
});

test('a house is its family; workplaces and schools say how full they are and what is wrong', async () => {
  const t = await tools();
  const show = (building) => {
    select(t, { ...home, ...building });
    return text(t);
  };
  const people = [ada, hugo];
  assert.match(
    show({ building: 1, zone: 1, capacity: 7, occupied: 2, people }),
    /^The Moreno house$/m,
  );
  const lodger = { ...ada, name: 'Sam Kim' };
  assert.match(show({ building: 2, zone: 1, occupied: 2, people: [ada, lodger] }), /^House$/m);
  assert.doesNotMatch(text(t), /street trees/i, 'plain streets are no fault');
  assert.match(show({ building: 6, site: 128 }), /^Street trees$/m);
  assert.match(show({ building: 6, next: 11, hold: 4 }), /Townhouses\. The town has homes enough/);
  // Work grows too (ADR 0110), each kind for reasons of its own.
  assert.match(
    show({ building: 7, zone: 3, next: 4, hold: 3 }),
    /A store\. Not busy or central enough/,
  );
  const footfall = { score: 0.7, onFoot: 1204, driving: 80, corner: true, stop: false };
  assert.match(show({ building: 7, zone: 3, footfall }), /1,204 on foot, 80 driving/);
  assert.match(text(t), /On a corner$/m);
  assert.match(show({ building: 7, zone: 3, next: 1, hold: 1, closing: true }), /way for a house/);
  assert.match(
    show({ building: 8, zone: 5, next: 6, hold: 3 }),
    /A factory\. Too close to the middle/,
  );
  assert.match(
    show({ building: 9, zone: 10, next: 10, hold: 11 }),
    /Taller offices\. Builders are busy/,
  );
  assert.match(
    show({ building: 6, next: 15, hold: 1, closing: true }),
    /Making way for small apartments/,
  );
  assert.match(show({ building: 6, site: 512 }), /^By the river$/m);
  assert.match(show({ building: 3, zone: 1, occupied: 0, people: [] }), /^Empty house$/m);
  const row = { zone: 11, capacity: 14, occupied: 2 };
  assert.match(show({ building: 9, ...row, people }), /^The Moreno family$/m);
  assert.match(
    show({ building: 10, ...row, people: [ada, lodger] }),
    /^The Moreno and Kim families$/m,
  );
  assert.match(show({ building: 11, ...row, occupied: 0, people: [] }), /^Empty townhouse$/m);
  assert.match(show({ building: 12, ...row, occupied: 9, people }), /^Townhouse$/m);
  assert.match(show({ building: 4, watered: false }), /^No water: people leave after a day$/m);
  assert.match(show({ building: 5, powered: false }), /^No power: nobody new moves in$/m);
  assert.match(show({ building: 6, closing: true }), /^Closing: takes nobody new$/m);
  const work = { zone: 3, capacity: 120, occupied: 71, land: null, people: [] };
  const shop = show({ building: 7, ...work });
  assert.match(shop, /^Corner shop$/m);
  assert.match(shop, /^71 of 120 jobs filled$/m);
  const more = show({ building: 7, ...work, commuters: 9 });
  assert.match(more, /^80 of 120 jobs filled$/m);
  assert.match(more, /^9 by people from outside$/m);
  assert.doesNotMatch(shop, /outside|spot|Goods/, 'only homes have a land value');
  const goods = { sells: true, partner: 1, coming: false, short: false };
  assert.match(show({ building: 7, ...work, goods }), /^Goods: From industry in town$/m);
  const dry = show({ building: 7, ...work, goods: { ...goods, short: true } });
  assert.match(dry, /^Sold out: no tax until a truck gets here$/m);
  const school = { ...work, zone: 7, capacity: 4, occupied: 3, seats: 60, pupils: 60 };
  const full = show({ building: 8, ...school });
  assert.match(full, /^Primary school$/m);
  assert.match(full, /^60 of 60 seats taken$/m);
  assert.match(full, /^Teachers: 3 of 4$/m);
  assert.match(full, /^Full: more children need another school$/m);
});

test('building and citizen selections replace each other; stale replies and removal cannot reopen panels', async () => {
  const t = await tools();
  const first = select(t);
  t.cars.at = 3;
  t.click(5, 5);
  const citizenAsk = t.messages.at(-1);
  assert.equal(citizenAsk.type, 'inspect', 'citizens take priority over buildings');
  t.reply({ type: 'building', selection: first.selection, building: home });
  assert.equal(t.elements.inspector.hidden, true);
  t.reply({
    type: 'citizen',
    selection: citizenAsk.selection,
    citizen: ada,
  });
  assert.equal(t.elements.follow.hidden, false);
  t.key('f');
  t.cars.at = null;
  const second = select(t);
  assert.equal(t.elements.follow.attributes['aria-pressed'], 'false');
  t.reply({ type: 'citizen', selection: citizenAsk.selection, citizen: null });
  assert.equal(t.elements.inspector.hidden, false);
  t.reply({ type: 'building', selection: second.selection, building: null });
  assert.equal(t.elements.inspector.hidden, true, 'demolition closes the panel');
  const third = select(t);
  t.key('Escape');
  t.reply({ type: 'building', selection: third.selection, building: home });
  assert.equal(t.elements.inspector.hidden, true);
  select(t);
  t.pressId('inspector-close');
  assert.equal(t.elements.inspector.hidden, true);
  select(t);
  t.buildings.at = null;
  t.click(5, 5);
  assert.equal(t.elements.inspector.hidden, true, 'empty ground clears');
});

test('tools and pan drags never select buildings', async () => {
  const t = await tools();
  t.buildings.at = 9;
  for (const key of ['r', 'v', 'b', 'z']) {
    t.key(key);
    t.click(5, 5);
    assert.equal(asks(t).length, 0);
    t.key('Escape');
  }
  t.down(5, 5);
  t.up(50, 50);
  assert.equal(asks(t).length, 0);
});
