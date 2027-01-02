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
  assert.match(t.elements['save-status'].textContent, /Not saved yet/);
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

const settle = () => new Promise(setImmediate);

test('a new town is chosen by preset, sliders or randomize and starts from its button', async () => {
  const t = await tools();
  t.reply(status({ ready: false, error: 'Saved city is damaged.' }));
  const panel = t.elements['menu-new'];
  assert.equal(t.elements['new-town-start'].disabled, false, 'a broken save can be replaced');
  assert.equal(panel.hidden, false, 'and the menu opens where that is done');
  const first = t.messages.at(-1);
  assert.equal(first.type, 'previewMap');
  assert.equal(first.map, 1);

  const presets = t.elements['new-town-maps'].children;
  const pressed = () =>
    presets.filter((p) => p.attributes['aria-pressed'] === 'true').map((p) => p.textContent);
  assert.deepEqual(pressed(), ['River']);

  const reply = {
    type: 'mapPreview',
    bounds: [0, 0, 4000, 4000],
    heights: new Int16Array(),
    climate: { warmth: 50, lushness: 60, forest: 45 },
    rail: new Float32Array(),
  };
  const ys = [1000, 1500, 2000, 2500, 3000];
  const banks = [...ys.map((y) => [2400, y]), ...ys.reverse().map((y) => [2300, y])];
  const river = new Float32Array([banks.length, ...banks.flat()]);
  const picture = () =>
    t.elements['new-town-preview'].querySelector('path')?.getAttribute('d') ?? '';
  const show = (data) => t.page.maps.onmessage({ data: { ...reply, river, ...data } });
  show({ map: 1, seed: first.seed, rev: first.rev - 1 });
  assert.equal(picture(), '', 'a stale preview answer is ignored');
  show({ map: 1, seed: first.seed, rev: first.rev });
  assert.match(picture(), /^M/);

  // Clicking a biome preset sends custom settings.
  const desert = presets.find((p) => p.textContent === 'Desert');
  desert.onclick();
  const desertMsg = t.messages.at(-1);
  assert.equal(desertMsg.type, 'previewMap');
  assert.ok(
    desertMsg.settings && desertMsg.settings.warmth > 80 && desertMsg.settings.lushness < 20,
  );

  // One map is made at a time: the next is asked for once the last is here.
  const answer = ({ map, seed, rev }) => show({ map, seed, rev, rough: true });
  answer(desertMsg);

  // Randomize generates new custom settings and seed.
  t.elements['randomize-map'].onclick();
  const randMsg = t.messages.at(-1);
  assert.equal(randMsg.type, 'previewMap');
  assert.ok(randMsg.settings);
  t.elements['another-map'].onclick();
  assert.equal(t.messages.at(-1), randMsg);
  answer(randMsg);
  const second = t.messages.at(-1);
  assert.equal(second.type, 'previewMap');
  assert.notEqual(second.seed, randMsg.seed);

  t.pressId('new-town-start');
  await settle();
  const started = t.messages.at(-1);
  assert.equal(started.type, 'newCity');
  assert.equal(started.seed, second.seed);
  assert.deepEqual(started.settings, randMsg.settings);
  assert.equal(t.elements.menu.hidden, true);
  assert.equal(t.page.maps, undefined, 'nothing is left making maps');

  // On a flat map a new seed still moves the road from outside.
  t.pressId('menu-button');
  t.pressId('menu-tab-new');
  const flat = presets.find((p) => p.textContent === 'Flat');
  flat.onclick();
  assert.equal(t.messages.at(-1).map, 0);
  assert.equal(t.elements['another-map'].disabled, false);
  t.pressId('new-town-start');
  await settle();
  assert.equal(t.messages.at(-1).map, 0);
  assert.equal(t.messages.at(-1).settings, undefined);
});

test('a new town has a highway, a railway or both, never neither', async () => {
  const t = await tools();
  t.reply(status());
  t.pressId('menu-button');
  t.pressId('menu-tab-new');
  const on = () =>
    ['highway', 'railway'].filter(
      (way) => t.elements[`new-town-${way}`].attributes['aria-pressed'] === 'true',
    );
  const note = () => t.elements['new-town-ways-note'].textContent;
  const answer = (rail) => {
    const { map, seed, rev } = t.messages.findLast((m) => m.type === 'previewMap');
    const land = { bounds: [0, 0, 4000, 4000], heights: new Int16Array(), river: [] };
    const climate = { warmth: 50, lushness: 60, forest: 45 };
    const data = { type: 'mapPreview', map, seed, rev, ...land, climate, rail, rough: false };
    t.page.maps.onmessage({ data });
  };
  const line = new Float32Array([0, 0, 4000, 4000]);
  answer(line);
  t.pressId('new-town-highway');
  assert.deepEqual(on(), ['railway']);
  assert.equal(t.messages.at(-1).connections, 2);
  answer(new Float32Array());
  assert.match(note(), /gets a highway/);
  t.pressId('new-town-railway');
  assert.deepEqual(on(), ['highway'], 'the last one off switches the other on');
  assert.equal(t.messages.at(-1).connections, 1);
  answer(new Float32Array());
  assert.equal(note(), '', 'nobody asked for a railway');
  t.pressId('new-town-railway');
  assert.deepEqual(on(), ['highway', 'railway']);
  t.pressId('new-town-highway');
  t.pressId('new-town-start');
  await settle();
  assert.equal(t.messages.at(-1).type, 'newCity');
  assert.equal(t.messages.at(-1).connections, 2);
});

test('maps to look at are made only while their page is open', async () => {
  const t = await tools();
  t.reply(status());
  t.pressId('menu-button');
  assert.equal(t.page.maps, undefined);
  t.pressId('menu-tab-new');
  const asked = t.messages.at(-1);
  assert.equal(asked.type, 'previewMap');
  t.pressId('menu-tab-settings');
  assert.equal(t.page.maps, undefined, 'leaving the page ends a map that is half made');
  t.pressId('menu-tab-new');
  assert.equal(t.messages.at(-1).type, 'previewMap', 'and coming back asks again');
  assert.notEqual(t.messages.at(-1), asked);
  t.key('Escape');
  assert.equal(t.page.maps, undefined);
});

test('the file of a town that no longer opens can be had beside the reason', async () => {
  const t = await tools();
  const lost = { ready: false, error: 'This town is from an older version.' };
  t.reply(status({ ...lost, refusedFile: false }));
  assert.equal(t.elements['download-old'].hidden, true, 'nothing could be read');
  t.reply(status({ ...lost, refusedFile: true }));
  assert.match(t.elements['new-town-trouble'].textContent, /older version.*replaces it/);
  t.pressId('download-old');
  assert.equal(t.messages.at(-1).type, 'exportCity');
  t.reply({ type: 'cityFile', bytes: new Uint8Array([1, 2]), error: null });
  await settle();
  assert.match(t.page.downloads.at(-1).name, /\.city$/);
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
      commuters: 0,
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
      running: 0,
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
