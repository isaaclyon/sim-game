// Gas, geothermal, nuclear and batteries in the menu, panel and cards (ADR 0073).
import assert from 'node:assert/strict';
import test from 'node:test';

import { PlantKind } from '../src/protocol.ts';
import { batteryText, powerAdvice, powerFigures, powerTitle } from '../src/ui/figures.ts';
import { plantCard, plantWords } from '../src/ui/plant-words.ts';
import { PRICES, tools } from './main-harness.mjs';
import { worker } from './worker-harness.mjs';

const last = (t, type) => t.messages.findLast((m) => m.type === type);

test('the board says when to build each plant, and what it gives', async () => {
  const t = await tools();
  t.reply({ type: 'cityReset', speed: 0, prices: PRICES });
  const ids = ['coal', 'solar', 'wind', 'gas', 'geothermal', 'nuclear'].map((k) => `plant-${k}`);
  const lines = [...ids, 'battery'].map((id) => {
    const line = t.elements[id].getAttribute('data-tip').match(/\n\+ (Best .+)\n− .+\nCosts /)?.[1];
    assert.ok(line, id);
    return line;
  });
  assert.equal(new Set(lines).size, 7);
  assert.match(
    t.elements['plant-solar'].getAttribute('data-tip'),
    /up to 8,000 by day, nothing at night/,
  );
  assert.match(
    t.elements.battery.getAttribute('data-tip'),
    /Holds 32,000: 2,285 an hour through a 14-hour night/,
  );
});

test('the words follow the sim’s facts', () => {
  const p = PRICES.plants;
  assert.match(plantWords(p[PlantKind.Coal]), /36,000, day and night\. Very dirty air, some noise/);
  assert.match(plantWords(p[PlantKind.Gas]), /when the rest falls short\. Fuel costs \$2 an hour/);
  assert.match(plantWords(p[PlantKind.Wind]), /800 to 4,000 with the wind\. Clean and quiet/);
});

test('a battery card says what it holds and how long it lasts', () => {
  const card = (p) =>
    plantCard({ kind: 6, upkeep: 5, fuel: 0, joined: true, ...p }, PRICES.plants[6]);
  const giving = card({ output: 2000, stored: 16000 });
  assert.equal(giving.sub, '50% full');
  assert.deepEqual(giving.facts.slice(0, 3), [
    ['Holds', '16,000 of 32,000'],
    ['Giving', '2,000'],
    ['Empty in', 'about 8 h'],
  ]);
  assert.deepEqual(card({ output: -4000, stored: 16000 }).facts[2], ['Full in', 'about 4 h']);
  assert.match(card({ output: 0, stored: 0, joined: false }).alert, /power line/);
});

test('batteries count toward what is available, and the panel says how they stand', () => {
  const p = {
    ...{ supply: 0, starter: 150, used: 500, demand: 500, unpowered: 0, waiting: 0 },
    ...{ reserve: 0, lasts: 0, batteriesShort: false },
  };
  const helping = {
    ...p,
    stored: 4000,
    capacity: 8000,
    discharging: 350,
    charging: 0,
    fuel: 0,
    lasts: 540,
  };
  assert.equal(powerFigures(helping).short, false);
  assert.equal(batteryText(helping), '50% full, giving 350, about 9 h left');
  assert.equal(batteryText({ ...helping, discharging: 0 }), '50% full');
  // What they could give until morning shows how comfortable the night is.
  assert.deepEqual(
    [350, 850].map((reserve) => powerFigures({ ...helping, reserve }).text),
    ['100%', '50%'],
  );
  // A drained grid keeps a few units, too little for the next building.
  const empty = { ...helping, stored: 40, discharging: 4, unpowered: 3 };
  assert.match(powerAdvice(empty), /batteries are empty.*Build another plant/);
  assert.doesNotMatch(powerAdvice({ ...empty, stored: 2000 }), /empty/);
});

test('the advice follows what the sim says is missing', () => {
  const p = {
    ...{ supply: 8000, starter: 150, used: 700, demand: 700, unpowered: 0, waiting: 190 },
    ...{ stored: 8000, capacity: 8000, discharging: 0, charging: 0, fuel: 0 },
    ...{ reserve: 571, lasts: 0, batteriesShort: true },
  };
  assert.match(powerAdvice(p), /Build a battery/);
  assert.match(powerAdvice({ ...p, batteriesShort: false }), /Build a plant/);
  assert.match(powerAdvice({ ...p, unpowered: 9 }), /Build batteries/);
  assert.deepEqual(powerTitle(p), ['More power needed', true]);
  const charging = { ...p, stored: 0, batteriesShort: false, batteriesCharging: true };
  for (const unpowered of [0, 9]) {
    const now = { ...charging, unpowered };
    assert.deepEqual(powerTitle(now), ['Batteries are charging', unpowered > 0]);
    assert.match(powerAdvice(now), /Batteries fill when .* There is nothing to build\./);
    assert.doesNotMatch(powerAdvice(now), /Build/);
  }
});

test('a click on a plant shows its card, and the sim answers for it', async () => {
  const t = await worker(0, 3);
  t.ready();
  await t.init;
  const { plants: prices, water } = last(t, 'cityReset').prices;
  assert.equal(prices[PlantKind.Battery].nightHours, 14);
  assert.deepEqual({ ...water[0].pump }, { inland: 6000, river: 9000 });
  assert.equal(water[1].towerCapacity, 60000);
  assert.equal(prices.length, 7);
  assert.ok(prices[PlantKind.Gas].fuel > 0 && prices[PlantKind.Battery].capacity > 0);
  await t.send({ type: 'placePlant', kind: PlantKind.Geothermal, x: -200, y: -200 });
  await t.send({ type: 'inspectPlant', x: -205, y: -200, selection: 4 });
  const { plant, selection } = last(t, 'plant');
  assert.equal(selection, 4);
  assert.equal(plant.kind, PlantKind.Geothermal);
  assert.equal(plant.joined, false);
  assert.equal(plant.output, 6000);
  await t.send({ type: 'deleteRoad', x: -200, y: -200 });
  assert.equal(last(t, 'plant').plant, null);
});
