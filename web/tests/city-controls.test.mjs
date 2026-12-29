import assert from 'node:assert/strict';
import { test } from 'node:test';
import { PRICES, tools } from './main-harness.mjs';

const status = (overrides = {}) => ({
  type: 'cityStatus',
  ready: true,
  busy: false,
  dirty: false,
  savedAt: 1000,
  error: null,
  ...overrides,
});

test('city buttons wait for startup; saving is acknowledged only by worker status', async () => {
  const t = await tools();
  const save = t.elements['save-city'];
  assert.equal(save.disabled, true);
  t.reply(status({ busy: true }));
  assert.equal(save.disabled, true);
  assert.match(t.elements['save-status'].textContent, /Saving/);
  t.reply(status({ dirty: true, savedAt: null }));
  assert.equal(t.elements.menu.hidden, true, 'the menu waits for the ☰ button');
  t.pressId('menu-button');
  assert.equal(t.elements.menu.hidden, false);
  assert.equal(t.elements['menu-button'].attributes['aria-expanded'], 'true');
  t.press(save);
  assert.deepEqual({ ...t.messages.at(-1) }, { type: 'saveCity' });
  assert.match(t.elements['save-status'].textContent, /Unsaved/);
  t.key('Escape');
  assert.equal(t.elements.menu.hidden, true, 'Esc closes the menu');
  const badge = t.elements['save-badge'];
  t.reply(status({ error: 'Browser storage is full.', dirty: true }));
  t.frame();
  assert.match(t.elements['save-status'].textContent, /full/);
  assert.match(badge.textContent, /full/);
  assert.equal(badge.hidden, false, 'a failed save shows on the top sign');
  assert.equal(t.elements.menu.hidden, true, 'without opening the menu');
  assert.equal(save.disabled, false);
  t.reply(status());
  t.frame();
  assert.match(t.elements['save-status'].textContent, /Saved/);
  assert.equal(badge.hidden, true, 'a save that worked takes no room');
});

test('a new town is chosen by its map and starts only from its own button', async () => {
  const t = await tools();
  t.reply(status({ ready: false, error: 'Saved city is damaged.' }));
  const button = t.elements['new-city'];
  const panel = t.elements['new-town'];
  assert.equal(button.disabled, false, 'a broken save can be replaced');
  assert.equal(panel.hidden, true);
  button.onclick();
  assert.equal(panel.hidden, false);
  const kinds = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0];
  const asked = t.messages.slice(-10);
  assert.ok(
    asked.every((m, i) => m.type === 'previewMap' && m.map === kinds[i]),
    'every map but the flat one has a picture, and choosing starts nothing',
  );
  const cards = t.elements['new-town-maps'].children;
  const pressed = () => kinds.filter((_, i) => cards[i].attributes['aria-pressed'] === 'true');
  assert.deepEqual(pressed(), [1]);

  const reply = { type: 'mapPreview', bounds: [0, 0, 4000, 4000], heights: new Int16Array() };
  const ys = [1000, 1500, 2000, 2500, 3000];
  const banks = [...ys.map((y) => [2400, y]), ...ys.reverse().map((y) => [2300, y])];
  const river = new Float32Array([banks.length, ...banks.flat()]);
  const picture = (i) => cards[i].children[0].querySelector('path')?.getAttribute('d') ?? '';
  t.reply({ ...reply, map: 3, seed: asked[2].seed + 1, river });
  assert.equal(picture(2), '', 'an answer about another map is not shown');
  t.reply({ ...reply, map: 3, seed: asked[2].seed, river });
  assert.match(picture(2), /^M/);
  assert.equal(picture(0), '');

  cards[2].onclick();
  assert.deepEqual(pressed(), [3]);
  t.elements['another-map'].onclick();
  const second = t.messages.at(-1);
  assert.deepEqual([second.type, second.map], ['previewMap', 3]);
  assert.notEqual(second.seed, asked[2].seed);
  t.elements['new-town-start'].onclick();
  assert.deepEqual({ ...t.messages.at(-1) }, { type: 'newCity', map: 3, seed: second.seed });
  assert.equal(panel.hidden, true);

  const before = t.messages.length;
  button.onclick();
  assert.equal(t.messages.length, before + 1, 'only the map used up is asked for again');
  assert.deepEqual(pressed(), [3]);
  cards[10].onclick();
  assert.equal(t.elements['another-map'].disabled, true);
  t.elements['new-town-start'].onclick();
  assert.equal(t.messages.at(-1).map, 0);
});

test('city reset clears tools, follow and interpolation, and synchronizes pause controls', async () => {
  const t = await tools();
  t.cars.at = 3;
  t.click(5, 5);
  const selection = t.messages.at(-1).selection;
  t.reply({
    type: 'citizen',
    selection,
    citizen: {
      id: 1,
      agent: 3,
      name: 'Ada',
      resident: true,
      home: null,
      job: null,
      location: null,
      destination: null,
      activity: 0,
      driving: true,
      onFoot: false,
      cycling: false,
      complaints: [],
    },
  });
  t.key('f');
  assert.equal(t.cars.following.at(-1), true);
  const frame = {
    type: 'frame',
    agents: new Float32Array(5),
    signals: new Float32Array(),
    stats: {
      day: 1,
      secondOfDay: 43200,
      population: 0,
      children: 0,
      unemployed: 0,
      unemploymentPercent: 0,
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
      utilities: 0,
      driving: 0,
      parked: 0,
      walking: 0,
      cycling: 0,
      walksCompleted: 0,
      tripsCompleted: 0,
      despawnedStuck: 0,
      pathsFailed: 0,
      despawnedByEdit: 0,
    },
    tickMs: 0,
  };
  t.reply(frame);
  t.pressId('category-roads');
  t.build('street');
  assert.equal(t.canvas.style.cursor, 'crosshair');
  t.reply({ type: 'cityReset', speed: 0, prices: PRICES });
  assert.equal(t.canvas.style.cursor, '');
  assert.equal(t.elements['items-roads'].hidden, true, 'the build menu closes');
  assert.deepEqual({ ...t.messages.at(-1) }, { type: 'setSpeed', speed: 0 });
  assert.equal(t.elements['speed-0'].attributes['aria-pressed'], 'true', 'pause shows');
  assert.equal(t.elements['speed-1'].attributes['aria-pressed'], 'false');
  assert.equal(t.previews.filter((p) => p.type === 'zoningVisible').at(-1).visible, false);
  t.reply(frame);
  t.frame();
  assert.equal(
    t.cars.draws.at(-1)[0],
    undefined,
    'new city does not interpolate from the old city',
  );
  assert.equal(t.cars.following.at(-1), false);
});
