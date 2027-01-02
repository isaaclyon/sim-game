import assert from 'node:assert/strict';
import test from 'node:test';
import { tools } from './main-harness.mjs';

test('lighting receives sim snapshot time and never advances from animation frames', async () => {
  const t = await tools();
  const snapshot = (time) => ({
    type: 'frame',
    agents: new Float32Array(),
    signals: new Float32Array(),
    stats: { secondOfDay: time },
    tickMs: 0,
  });
  t.reply(snapshot(64800));
  assert.deepEqual(t.lightingTimes, [64800]);
  t.key(' ');
  t.clock.now += 10000;
  // Supply the HUD fields before exercising animation frames.
  t.reply({
    ...snapshot(64800),
    stats: {
      secondOfDay: 64800,
      population: 0,
      children: 0,
      commuters: 0,
      unemployed: 0,
      unemploymentPercent: 0,
      driving: 0,
      walking: 0,
      cycling: 0,
      parked: 0,
      tripsCompleted: 0,
      despawnedStuck: 0,
      pathsFailed: 0,
      despawnedByEdit: 0,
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
      balance: 100_000,
      taxes: 0,
      homeTaxes: 0,
      fares: 0,
      jobTaxes: 0,
      grant: 0,
      upkeep: 0,
      running: 0,
      utilities: 0,
    },
  });
  t.frame();
  t.frame();
  assert.deepEqual(t.lightingTimes, [64800, 64800]);
  t.reply(snapshot(0));
  assert.equal(t.lightingTimes.at(-1), 0, 'midnight is taken directly from the sim');
});

test('the menu holds the daylight and lets it go', async () => {
  const t = await tools();
  assert.equal(t.dayHeld(), false);
  t.elements['daylight-setting'].onclick();
  assert.equal(t.dayHeld(), true);
  assert.equal(t.elements['daylight-setting'].getAttribute('aria-pressed'), 'true');
  t.elements['daylight-setting'].onclick();
  assert.equal(t.dayHeld(), false);
});
