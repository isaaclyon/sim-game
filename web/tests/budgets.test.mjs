// Service budgets (ADR 0056): the sim's numbers, and the card's buttons that change them.
import assert from 'node:assert/strict';
import test from 'node:test';
import { tools } from './main-harness.mjs';
import { worker } from './worker-harness.mjs';

const last = (t, type) => t.messages.findLast((m) => m.type === type);

test('stations and schools are given more and less through the worker', async () => {
  const w = await worker(0, 6);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  await w.send({ type: 'placeStation', x: 305, y: 300 });
  await w.send({ type: 'placeSchool', kind: 0, x: 240, y: 305 });
  const [x, y] = last(w, 'fire').stations;
  await w.send({ type: 'inspectStation', x, y, selection: 1 });
  const { station, selection } = last(w, 'station');
  assert.equal(selection, 1);
  assert.deepEqual(
    { ...station.budget },
    {
      units: 2,
      min: 1,
      max: 6,
      upkeep: 360,
      unitUpkeep: 180,
      jobs: 12,
    },
  );
  assert.deepEqual([station.home, station.out, station.ground.length], [2, 0, 8]);
  const before = last(w, 'frame').stats.upkeep;
  await w.send({ type: 'setUnits', x, y, units: 4 });
  assert.equal(last(w, 'station').station.budget.units, 4, 'answered at once while paused');
  assert.equal(last(w, 'frame').stats.upkeep, before + 360);
  assert.equal(last(w, 'frame').stats.fire.trucks, 4);
  await w.send({ type: 'setUnits', x, y, units: 7 });
  assert.equal(last(w, 'station').station.budget.units, 4, 'refused past the most');

  const [, sx, sy] = last(w, 'schools').schools;
  const school = last(w, 'schoolView')?.schools[8];
  if (school !== undefined) {
    await w.send({ type: 'inspectBuilding', building: school, selection: 2 });
    const { seats, budget } = last(w, 'building').building;
    await w.send({ type: 'setUnits', x: sx, y: sy, units: budget.units + 1 });
    assert.equal(last(w, 'building').building.seats, seats + 170, 'one more wing');
  }

  await w.send({ type: 'inspectStation', x, y, selection: 3 });
  await w.send({ type: 'deleteRoad', x, y });
  assert.equal(last(w, 'station').station, null, 'bulldozed');
});

test('the station card shows its trucks, and its buttons stop at the ends', async () => {
  const t = await tools();
  t.buildings.at = { kind: 'station', x: 5, y: 5 };
  t.click(5, 5);
  const ask = last(t, 'inspectStation');
  assert.ok(ask, 'a click on it picks the station');
  const budget = { units: 2, min: 1, max: 3, upkeep: 360, unitUpkeep: 180, jobs: 12 };
  const ground = new Float32Array([0, 0, 10, 0, 10, 10, 0, 10]);
  const show = (units, home, out) =>
    t.reply({
      type: 'station',
      selection: ask.selection,
      station: { budget: { ...budget, units }, home, out, nearest: 31, ground },
    });
  show(2, 1, 1);
  assert.match(t.card(), /^Fire station$/m);
  assert.match(t.card(), /^1 in, 1 out on a call$/m);
  assert.match(t.card(), /^Nearest station for: 31 buildings$/m);
  const words = () => t.elements['budget-words'].textContent;
  assert.equal(words(), '2 trucks');
  assert.equal(t.elements['budget-cost'].textContent, '$360 an hour, $180 each');
  t.pressId('budget-more');
  assert.deepEqual(
    { ...last(t, 'setUnits') },
    { type: 'setUnits', x: 5, y: 5, units: 3 },
    'the sim is asked, and answers with the new number',
  );
  assert.equal(words(), '2 trucks');
  show(3, 2, 1);
  assert.equal(t.elements['budget-more'].disabled, true);
  show(1, 0, 2);
  assert.equal(words(), '1 truck');
  // The next card may ask the same of another service: the tip keeps to this one's price.
  const tip = () => t.elements['budget-more'].getAttribute('data-tip');
  assert.equal(tip(), 'One truck more\n$180 each');
  budget.unitUpkeep = 105;
  show(1, 0, 2);
  assert.equal(tip(), 'One truck more\n$105 each');
  assert.equal(t.elements['budget-less'].disabled, true);
  assert.match(t.card(), /^Leaving: 1 after its call$/m);
});
