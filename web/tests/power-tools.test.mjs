import assert from 'node:assert/strict';
import test from 'node:test';

import { PLANT_STRIDE, PlantKind } from '../src/protocol.ts';
import { PRICES, tools } from './main-harness.mjs';
import { coalSpot, worker } from './worker-harness.mjs';

const last = (t, type) => t.messages.findLast((m) => m.type === type);
const pressed = (t, id) => t.elements[id].attributes['aria-pressed'] === 'true';

test('G cycles coal, solar and wind; clicks place the plant the sim was asked about', async () => {
  const t = await tools();
  t.key('g');
  assert.ok(pressed(t, 'plant-coal'));
  t.move(10, 20);
  const ask = last(t, 'previewPlant');
  assert.deepEqual([ask.kind, ask.x, ask.y], [PlantKind.Coal, 10, 20]);
  t.reply({
    type: 'plantPreview',
    outline: new Float32Array([0, 0, 1, 0]),
    ok: false,
    revision: ask.revision,
  });
  assert.equal(t.previews.findLast((p) => p.type === 'plant').ok, false);
  t.click(30, 40);
  assert.deepEqual(
    { ...last(t, 'placePlant') },
    {
      type: 'placePlant',
      kind: PlantKind.Coal,
      x: 30,
      y: 40,
    },
  );
  t.key('G');
  assert.ok(pressed(t, 'plant-solar') && !pressed(t, 'plant-coal'));
  t.key('g');
  assert.ok(pressed(t, 'plant-wind'));
  t.key('g');
  assert.ok(!pressed(t, 'plant-wind'), 'a fourth press stops placing');
  t.key('g');
  t.key('r');
  assert.ok(!pressed(t, 'plant-coal'), 'another tool switches the plant tool off');
  t.key('l');
  t.key('Escape');
  assert.ok(!pressed(t, 'power-line'), 'Esc stops the line tool');
});

test('a line starts on click, follows the sim preview, and chains from the snapped end', async () => {
  const t = await tools();
  t.key('l');
  t.click(0, 0);
  assert.match(t.elements['build-hint'].textContent, /line end/);
  // The click asked about its own point; the move waits for that answer.
  const first = last(t, 'previewLine');
  t.move(100, 0);
  t.reply({ type: 'linePreview', ends: new Float32Array(), revision: first.revision });
  const ask = last(t, 'previewLine');
  assert.deepEqual([ask.ax, ask.ay, ask.bx, ask.by], [0, 0, 100, 0]);
  t.reply({
    type: 'linePreview',
    ends: new Float32Array([0, 0, 1, 98, 0, 1]),
    ...{ length: 98, cost: 392, affordable: true },
    revision: ask.revision,
  });
  const readout = t.elements['road-readout'];
  assert.equal(readout.hidden, false);
  assert.equal(readout.textContent, '98 m$392', 'length and price before the second click');
  assert.equal(t.previews.findLast((p) => p.type === 'line').ends.length, 6);
  t.click(100, 0);
  assert.deepEqual(
    { ...last(t, 'buildLine') },
    { type: 'buildLine', ax: 0, ay: 0, bx: 100, by: 0, id: 1 },
  );
  t.move(200, 0);
  t.click(200, 0);
  assert.equal(last(t, 'buildLine').id, 1, 'the next span waits for the sim');
  t.reply({ type: 'lineBuilt', id: 1, end: [98, 0], affordable: true });
  const next = last(t, 'previewLine');
  assert.deepEqual(
    [next.ax, next.ay],
    [98, 0],
    'the next span starts where the sim ended this one',
  );
  t.reply({ type: 'linePreview', ends: new Float32Array(), revision: next.revision });
  const before = t.messages.length;
  t.click(200, 0);
  assert.equal(
    t.messages.filter((m, i) => i >= before && m.type === 'buildLine').length,
    0,
    'a refused line is not sent',
  );
  assert.match(t.elements['build-hint'].textContent, /Cannot build a line there/);
  t.click(200, 0, 2);
  assert.ok(!pressed(t, 'power-line'), 'right-click stops');
});

test('a line the city cannot pay for says so and is not built', async () => {
  const t = await tools();
  t.reply({ type: 'cityReset', speed: 0, prices: PRICES });
  t.key('l');
  assert.match(
    t.elements['strip-current'].textContent,
    /\$4 a metre, then \$0\.04 a metre an hour/,
  );
  t.click(0, 0);
  t.move(100, 0);
  for (const affordable of [false, true]) {
    const { revision } = last(t, 'previewLine');
    const ends = new Float32Array([0, 0, 0, 100, 0, 0]);
    t.reply({ type: 'linePreview', ends, length: 100, cost: 400, affordable, revision });
    t.move(100, 0);
    const again = last(t, 'previewLine');
    t.reply({
      type: 'linePreview',
      ends,
      length: 100,
      cost: 400,
      affordable,
      ...{ revision: again.revision },
    });
    if (affordable) continue;
    assert.match(t.elements['road-readout'].textContent, /Not enough money: \$400/);
    assert.equal(t.previews.findLast((p) => p.type === 'line').ok, false);
    t.click(100, 0);
    assert.equal(last(t, 'buildLine'), undefined);
    assert.match(
      t.elements['build-hint'].textContent,
      /^Not enough money: \$400\. Click the line end/,
    );
    t.move(100, 0);
  }
  t.click(100, 0);
  assert.ok(last(t, 'buildLine'), 'and is once it can pay');
});

/** A line tool with a $400 span planned from 0 to 100 m and the cursor resting on its end. */
async function planned(affordable, balance) {
  const t = await tools();
  t.reply({ type: 'cityReset', speed: 0, prices: PRICES });
  t.key('l');
  t.click(0, 0);
  t.move(100, 0);
  const asks = () => t.messages.filter((m) => m.type === 'previewLine').length;
  const answer = (ok) => {
    const { revision } = last(t, 'previewLine');
    const ends = new Float32Array([0, 0, 0, 100, 0, 0]);
    t.reply({ type: 'linePreview', ends, length: 100, cost: 400, affordable: ok, revision });
  };
  const money = (n) => frame(t, { balance: n });
  answer(affordable);
  answer(affordable);
  money(balance);
  return { t, asks, answer, money };
}

function frame(t, stats) {
  t.reply({
    type: 'frame',
    agents: new Float32Array(),
    signals: new Float32Array(),
    tickMs: 0,
    stats: { secondOfDay: 0, population: 0, era: 1, townPopulation: 1500, ...stats },
  });
}

test('a line’s price check follows the balance while the cursor rests', async () => {
  const { t, asks, answer, money } = await planned(false, 300);
  const before = asks();
  money(399);
  assert.equal(asks(), before, 'nothing has changed');
  money(400);
  assert.equal(asks(), before + 1, 'the sim is asked again');
  answer(true);
  assert.equal(t.elements['road-readout'].textContent, '100 m$400');
  t.click(100, 0);
  assert.ok(last(t, 'buildLine'), 'the first click builds');
});

test('a line stops looking affordable when the money goes', async () => {
  const { t, asks, answer, money } = await planned(true, 500);
  const before = asks();
  money(399);
  assert.equal(asks(), before + 1);
  answer(false);
  assert.match(t.elements['road-readout'].textContent, /Not enough money: \$400/);
});

test('the line tool never chains from an end the sim refused', async () => {
  const { t, answer } = await planned(true, 500);
  t.click(100, 0);
  const { id } = last(t, 'buildLine');
  t.move(200, 0);
  t.reply({ type: 'lineBuilt', id, end: null, affordable: false });
  assert.equal(last(t, 'previewLine').ax, 0, 'still from the old start');
  answer(false);
  assert.match(t.elements['build-hint'].textContent, /^Not enough money: \$400/);
  // An answer for a line drawn before the tool was put away starts nothing.
  const other = await planned(true, 500);
  other.t.click(100, 0);
  other.t.key('Escape');
  other.t.key('l');
  other.t.click(300, 0);
  const late = last(other.t, 'buildLine').id;
  other.t.reply({ type: 'lineBuilt', id: late, end: [100, 0], affordable: true });
  other.t.move(400, 0);
  assert.equal(last(other.t, 'previewLine').ax, 300);
});

test('power snapshots reach the renderer and O toggles the power view', async () => {
  const t = await tools();
  const plants = new Float32Array([0, 1, 2, 22, 0, 1, 1, -22, 3000, 0]);
  t.reply({ type: 'power', plants, lines: new Float32Array(), buildings: new Float32Array() });
  assert.equal(t.previews.findLast((p) => p.type === 'power').plants, plants);
  t.key('o');
  assert.equal(t.previews.findLast((p) => p.type === 'powerView').on, true);
  assert.ok(pressed(t, 'view-power'));
  assert.ok(t.elements.views.classList.contains('on'), 'the Views button shows a view is on');
});

test('a power tool shows the power view and puts back what showed before', async () => {
  const t = await tools();
  const view = () => t.previews.findLast((p) => p.type === 'powerView')?.on ?? false;
  t.pressId('category-power');
  assert.equal(view(), false, 'opening the category starts nothing');
  t.build('plant-solar');
  assert.ok(pressed(t, 'plant-solar'));
  assert.equal(view(), true);
  t.build('power-line');
  assert.equal(view(), true, 'switching power tools keeps it');
  t.key('Escape');
  assert.equal(view(), false, 'putting the tool away hides it again');
  t.key('o');
  t.key('l');
  t.key('Escape');
  assert.equal(view(), true, 'it was already on, so it stays');
  t.key('o');
  t.key('g');
  t.key('o');
  t.key('Escape');
  assert.equal(view(), false, "the player's own choice while placing stands");

  t.pressId('views');
  t.pressId('view-water');
  t.key('l');
  assert.ok(pressed(t, 'view-power') && !pressed(t, 'view-water'), 'the tool shows its own');
  t.key('Escape');
  assert.ok(pressed(t, 'view-water') && !pressed(t, 'view-power'), "then the player's is back");
  t.key('o');
  t.key('l');
  t.pressId('views');
  t.pressId('view-water');
  t.key('Escape');
  assert.ok(pressed(t, 'view-water'), 'a network picked while placing stays');
});

test('the worker places plants and lines, answers previews and reports power', async () => {
  const w = await worker(0, 3);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  assert.equal(last(w, 'frame').stats.power.starter, 150);
  const balance = last(w, 'frame').stats.balance;
  const utilities = last(w, 'frame').stats.utilities;
  assert.ok(balance > 0, 'money and power arrive in the same frame');
  assert.ok(last(w, 'pollution').cells.length > 0, 'pollution also arrives at startup');
  await w.send({ type: 'previewPlant', kind: PlantKind.Solar, x: 120, y: 0, revision: 3 });
  const refused = w.messages.at(-1);
  assert.deepEqual([refused.type, refused.ok, refused.revision], ['plantPreview', false, 3]);
  assert.equal(refused.affordable, true, 'refused for its place, not for money');
  const { prices } = last(w, 'cityReset');
  const [coal0] = prices.plants;
  assert.deepEqual(
    [coal0.cost, coal0.upkeep, coal0.most],
    [20000, 120, 36000],
    'the sim prices coal',
  );
  assert.deepEqual({ ...prices.station }, { cost: 6000, upkeep: 360 });
  assert.equal(refused.outline.length, 10, 'a closed square outline');

  await w.power();
  const power = last(w, 'power');
  assert.equal(power.plants.length, PLANT_STRIDE);
  assert.equal(power.plants[0], PlantKind.Coal);
  const [fx, fy] = power.plants.subarray(4, 6);
  assert.ok(Math.abs(Math.hypot(fx, fy) - 1) < 1e-5, 'faces its street along a unit direction');
  assert.ok(power.plants[8] > 0, 'the plant produces power');
  assert.equal(last(w, 'frame').stats.power.supply, 0, 'but serves no building yet');
  assert.equal(last(w, 'frame').stats.balance, balance - 20_000, 'coal costs $20,000 (ADR 0052)');
  assert.equal(last(w, 'frame').stats.utilities, utilities + 120, 'and $120 an hour');

  const { Sim } = await import('../src/pkg/sim_wasm.js');
  const mirror = new Sim(1, 3, 3);
  const coal = coalSpot(mirror);
  mirror.free();
  const line = { ax: coal.x, ay: coal.y, bx: coal.x - 80, by: coal.y };
  await w.send({ type: 'previewLine', ...line, revision: 4 });
  const preview = w.messages.at(-1);
  assert.equal(preview.type, 'linePreview');
  assert.deepEqual(
    [...preview.ends].filter((_, i) => i % 3 === 2),
    [1, 0],
    'joins the plant',
  );
  assert.deepEqual([...preview.ends.subarray(0, 2)], [...power.plants.subarray(6, 8)]);
  await w.send({ type: 'buildLine', ...line, id: 5 });
  const { id, end } = last(w, 'lineBuilt');
  assert.deepEqual([id, ...end], [5, ...preview.ends.subarray(3, 5)], 'ends where planned');
  await w.send({ type: 'buildLine', ...line, id: 6 });
  assert.equal(last(w, 'lineBuilt').end, null, 'a duplicate is refused');
  assert.equal(last(w, 'power').lines.length, 4);
  assert.equal(last(w, 'frame').stats.balance, balance - 20_000 - preview.cost, 'a line costs');
  assert.equal(preview.cost, Math.round(4 * preview.length), '$4 a metre (ADR 0073)');
  assert.equal(
    last(w, 'frame').stats.utilities,
    utilities + 120 + Math.round(0.04 * preview.length),
    'and upkeep',
  );
  const [ax, ay, bx, by] = last(w, 'power').lines;
  await w.send({ type: 'deleteRoad', x: (ax + bx) / 2, y: (ay + by) / 2 + 1 });
  assert.equal(last(w, 'power').lines.length, 0, 'bulldozing takes the line first');
  const beforeReset = w.messages.length;
  await w.send({ type: 'newCity' });
  const reset = w.messages.slice(beforeReset);
  assert.ok(
    reset.some((m) => m.type === 'power'),
    'new city republishes power',
  );
  assert.ok(
    reset.some((m) => m.type === 'pollution'),
    'new city republishes pollution',
  );
  assert.equal(last(w, 'power').plants.length, 0);
  assert.equal(last(w, 'frame').stats.balance, balance);
});
