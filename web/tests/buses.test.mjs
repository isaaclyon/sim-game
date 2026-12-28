// Buses (ADR 0069): the worker's messages against the real sim, then the tool and the card.
import assert from 'node:assert/strict';
import test from 'node:test';
import { BusLeg, Policy, Zone } from '../src/protocol.ts';
import { sideways } from '../src/transit-layer.ts';
import { PRICES, tools } from './main-harness.mjs';
import { worker } from './worker-harness.mjs';

const last = (t, type) => t.messages.findLast((m) => m.type === type);

test('a line is drawn, run, given buses and taken away through the worker', async () => {
  const w = await worker(0, 6);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  assert.equal(last(w, 'transit').stops.length, 0);
  const before = last(w, 'frame').stats;
  await w.send({ type: 'previewStop', line: null, x: 50, y: 95, revision: 4 });
  const preview = last(w, 'stopPreview');
  assert.deepEqual([preview.revision, preview.ok, preview.joins], [4, true, null]);
  assert.equal(preview.outline.length, 10, 'a closed outline');
  await w.send({ type: 'placeStop', line: null, x: 50, y: 95 });
  assert.equal(last(w, 'stopPlaced').line, 0);
  assert.equal(last(w, 'transit').routes.length, 0, 'one stop is no line');
  await w.send({ type: 'placeStop', line: 0, x: 60, y: 95 });
  assert.equal(last(w, 'stopPlaced').line, null, 'too close to the first');
  await w.send({ type: 'placeStop', line: 0, x: 450, y: 95 });
  const { stops, routes } = last(w, 'transit');
  assert.equal(stops.length, 10);
  assert.equal(routes[0], 0);
  assert.equal(routes.length, 2 + 2 * routes[1]);
  const after = last(w, 'frame');
  assert.equal(before.balance - after.stats.balance, 1000);
  assert.equal(after.stats.upkeep - before.upkeep, 180);
  assert.equal(after.history.undo, 'stop');

  const [x, y] = stops;
  await w.send({ type: 'placeStop', line: null, x, y });
  assert.equal(last(w, 'stopPlaced').line, 0, 'a stop that stands takes up its line');
  assert.equal(last(w, 'transit').stops.length, 10);
  await w.send({ type: 'previewStop', line: null, x, y, revision: 5 });
  assert.equal(last(w, 'stopPreview').joins, 0);

  await w.send({ type: 'inspectStop', x, y, selection: 1 });
  const { line } = last(w, 'line');
  assert.equal(line.looping, true);
  assert.deepEqual([line.line, line.stops, line.runs, line.budget.units], [0, 2, true, 2]);
  await w.send({ type: 'setUnits', x: line.at[0], y: line.at[1], units: 4 });
  assert.equal(last(w, 'line').line.budget.units, 4, 'answered at once while paused');
  assert.ok(last(w, 'line').line.every < line.every);
  assert.deepEqual([line.fare, ...line.fares], [0, 0, 8, 16], 'generated streets start free');
  await w.send({ type: 'enact', policy: Policy.BusFares, level: 2, until: 5 });
  assert.equal(last(w, 'line').line.fare, 2, 'answered at once while paused');
  await w.send({ type: 'deleteRoad', x, y });
  assert.equal(last(w, 'line').line.runs, false);
  await w.send({ type: 'deleteRoad', x: stops[5], y: stops[6] });
  assert.equal(last(w, 'line').line, null, 'its last stop is gone');
  assert.equal(last(w, 'transit').stops.length, 0);
});

test('a bus on the road is drawn as one, and a click on it picks its line', async () => {
  const w = await worker(0, 6);
  w.ready();
  await w.init;
  await w.send({ type: 'placeStop', line: null, x: 50, y: 95 });
  await w.send({ type: 'placeStop', line: 0, x: 450, y: 95 });
  await w.send({ type: 'setSpeed', speed: 10 });
  for (let i = 0; i < 40; i++) w.advance(100);
  const { agents } = last(w, 'frame');
  const bus = Array.from({ length: agents.length / 5 }, (_, i) => i).find(
    (i) => agents[5 * i + 4] === 4 && agents[5 * i + 3] >= 0,
  );
  assert.notEqual(bus, undefined);
  await w.send({ type: 'inspect', agent: bus, selection: 3 });
  assert.deepEqual([last(w, 'line').selection, last(w, 'line').line.line], [3, 0]);
});

const outline = new Float32Array([0, 0, 1, 0, 1, 1, 0, 0]);
/** The tool in hand with the cursor over a place for a stop. */
async function drawing() {
  const t = await tools();
  t.reply({ type: 'cityReset', speed: 0, prices: PRICES });
  t.pressId('category-transit');
  t.build('bus-line');
  const over = (x, y, more = {}) => {
    t.move(x, y);
    const { revision } = last(t, 'previewStop');
    const answer = { outline, ok: true, affordable: true, joins: null, revision, ...more };
    t.reply({ type: 'stopPreview', ...answer });
  };
  const hint = () => t.elements['build-hint'].textContent;
  return { t, over, hint };
}

test('the tool adds stop after stop to one line until Esc ends it', async () => {
  const { t, over, hint } = await drawing();
  assert.equal(t.previews.findLast((p) => p.type === 'busView').on, true, 'lines show');
  over(10, 20);
  assert.match(hint(), /^Click beside a road to start a loop/);
  assert.match(t.elements['strip-current'].textContent, /\$500 a stop, \$180 an hour a line/);
  t.click(10, 20);
  assert.deepEqual({ ...last(t, 'placeStop') }, { type: 'placeStop', line: null, x: 10, y: 20 });
  t.click(90, 20);
  assert.equal(last(t, 'placeStop').x, 10, 'one at a time, or two lines would start');
  t.reply({ type: 'stopPlaced', line: 2 });
  assert.match(hint(), /^Line 3\. Left: stop. Right: pass through. Esc: finish./);
  t.click(90, 20);
  assert.equal(last(t, 'placeStop').line, 2);
  t.reply({ type: 'stopPlaced', line: null });
  assert.match(hint(), /^Line 3/, 'a refused stop leaves the line in hand');
  over(50, 20, { joins: 0 });
  assert.match(hint(), /^Adds stops to line 1\./);
  over(60, 20, { ok: false, affordable: false });
  assert.match(hint(), /^Not enough money: a bus stop costs \$500\./);
  t.click(60, 20, 2);
  assert.equal(last(t, 'placeStop').via, true);
  t.reply({ type: 'stopPlaced', line: 2 });
  t.key('Escape');
  t.click(60, 20);
  assert.equal(last(t, 'placeStop').line, null, 'a new line');
  t.reply({ type: 'stopPlaced', line: 3 });
  t.key('Escape');
  t.key('Escape');
  assert.equal(hint(), '', 'a second Esc puts the tool away');
  assert.equal(t.previews.findLast((p) => p.type === 'busView').on, false);
});

const line = {
  line: 1,
  budget: { units: 2, min: 1, max: 6, upkeep: 180, unitUpkeep: 90, jobs: 0 },
  stops: 5,
  runs: true,
  looping: true,
  round: 62.4,
  every: 31.2,
  waiting: 12,
  aboard: 31,
  today: 240,
  yesterday: 1310,
  fare: 1,
  fares: [0, 8, 16],
  fareIncome: 437,
  at: [7, 8],
};

test('a stop shows its line on the card, with buses to give it', async () => {
  const t = await tools();
  t.buildings.at = { kind: 'stop', x: 5, y: 6 };
  t.click(5, 5);
  const ask = last(t, 'inspectStop');
  assert.deepEqual([ask.x, ask.y], [5, 6]);
  t.reply({ type: 'line', selection: ask.selection, line });
  const card = t.card();
  assert.match(card, /^Bus line 2$/m);
  assert.match(t.elements['inspector-fare'].textContent, /^\$8 a ride/);
  assert.match(card, /^31 aboard, 12 waiting$/m);
  assert.match(card, /^Route: One-way loop$/m);
  assert.match(card, /^A bus every: 31 min$/m);
  assert.match(card, /^Yesterday: 1,310$/m);
  assert.equal(t.previews.findLast((p) => p.type === 'pickedLine').line, 1);
  assert.equal(t.elements.follow.hidden, true, 'a stop goes nowhere');
  t.pressId('budget-more');
  assert.deepEqual({ ...last(t, 'setUnits') }, { type: 'setUnits', x: 7, y: 8, units: 3 });
  t.reply({ type: 'line', selection: ask.selection, line: { ...line, stops: 1, runs: false } });
  assert.match(t.card(), /^Needs a second stop before buses run$/m);
  t.reply({ type: 'line', selection: ask.selection, line: null });
  assert.equal(t.elements.inspector.hidden, true);
  assert.equal(t.previews.findLast((p) => p.type === 'pickedLine').line, null);
});

test('a bus can be followed from its line’s card', async () => {
  const t = await tools();
  t.cars.at = 9;
  t.click(5, 5);
  const ask = last(t, 'inspect');
  t.reply({ type: 'line', selection: ask.selection, line });
  t.reply({ type: 'line', selection: ask.selection, line });
  assert.match(t.card(), /^Bus line 2$/m);
  assert.equal(t.elements.follow.hidden, false);
  t.pressId('follow');
  assert.equal(t.elements.follow.attributes['aria-pressed'], 'true');
});

test('a passenger’s card says how far along the bus trip they are', async () => {
  const t = await tools();
  t.cars.at = 3;
  t.click(5, 5);
  const { selection } = last(t, 'inspect');
  const place = { building: 4, zone: Zone.ResidentialLow };
  const rider = {
    id: 1,
    name: 'Ada Moreno',
    resident: true,
    home: place,
    job: { building: 9, zone: Zone.CommercialHigh },
    activity: 1,
    location: place,
    destination: { building: 9, zone: Zone.CommercialHigh },
    complaints: [],
    mood: 60,
    busLine: 1,
    trip: null,
  };
  const card = (bus) => {
    t.reply({ type: 'citizen', selection, citizen: { ...rider, bus } });
    return t.card();
  };
  assert.match(card(BusLeg.ToStop), /^Now: Walking to the bus to work$/m);
  assert.match(card(BusLeg.Waiting), /^Now: Waiting for the bus to work$/m);
  assert.match(card(BusLeg.Aboard), /^Now: On the bus to work\nBus: Line 2$/m);
  assert.doesNotMatch(card(BusLeg.Aboard), /Why/);
  Object.assign(rider, { quickerThan: 1 });
  assert.match(card(BusLeg.Aboard), /^Bus: Line 2\nWhy: Should be quicker than walking$/m);
  rider.quickerThan = 3;
  assert.match(card(BusLeg.None), /^Why: Should be quicker than driving$/m);
  rider.pricedOut = true;
  assert.match(card(BusLeg.None), /^Why: Would have taken a free bus$/m);
});

test('lines sharing a road are drawn side by side', () => {
  const east = sideways([0, 0, 10, 0, 20, 0], 2);
  assert.deepEqual(
    east.map((v) => Math.round(v)),
    [0, -2, 10, -2, 20, -2],
    'to the right of the way they run',
  );
});

test('a via has a preview, never starts service alone, and closes at the first stop', async () => {
  const w = await worker(0, 6);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  const first = { x: 50, y: 95 };
  await w.send({ type: 'placeStop', line: null, ...first });
  const via = { x: 150, y: 240, line: 0, via: true };
  await w.send({ type: 'previewStop', revision: 12, ...via });
  const { way, start, end } = last(w, 'stopPreview');
  assert.equal(start, 0);
  assert.ok(end > 0 && end < way.length);
  await w.send({ type: 'placeStop', ...via });
  const { routes, stops, vias } = last(w, 'transit');
  assert.equal(stops.length, 5);
  first.x = stops[0];
  first.y = stops[1];
  assert.equal(vias.length, 3);
  assert.deepEqual(Array.from(routes.slice(2)), Array.from(way));
  assert.equal(last(w, 'frame').history.undo, 'via');
  await w.send({ type: 'placeStop', line: 0, x: 450, y: 95 });
  await w.send({ type: 'previewStop', line: 0, revision: 13, ...first });
  assert.equal(last(w, 'stopPreview').closes, true);
  await w.send({ type: 'placeStop', line: 0, ...first });
  assert.equal(last(w, 'stopPlaced').finished, true);
  await w.send({ type: 'placeStop', line: null, ...first });
  assert.equal(last(w, 'stopPlaced').finished, false);
});

test('right drag returning to its starting point is not a via', async () => {
  const { t } = await drawing();
  t.click(10, 20);
  t.reply({ type: 'stopPlaced', line: 2 });
  const before = last(t, 'placeStop');
  const e = { clientX: 90, clientY: 20, button: 2 };
  t.canvas.events.pointerdown(e);
  t.move(130, 40);
  t.move(90, 20);
  t.canvas.events.pointerup(e);
  assert.equal(last(t, 'placeStop'), before);
  t.click(90, 20, 2);
  assert.equal(last(t, 'placeStop').via, true);
});
