import assert from 'node:assert/strict';
import test from 'node:test';
import { zonePreview as answer, PRICES, tools } from './main-harness.mjs';

const roads = () => ({ type: 'roads', segments: new Float32Array(), bounds: [0, 0, 100, 100] });
test('city replacement cancels a pending zone preview and allows fresh requests', async () => {
  const t = await tools();
  t.key('z');
  t.move(10, 20);
  const old = t.messages.at(-1);
  t.reply({ type: 'cityReset', speed: 0, prices: PRICES });
  t.key('z');
  t.move(30, 40);
  const fresh = t.messages.at(-1);
  assert.equal(fresh.type, 'previewZones');
  assert.notEqual(fresh.revision, old.revision, 'does not wait for the old city to answer');
  const shown = t.previews.length;
  t.reply(answer(old));
  assert.equal(t.previews.length, shown, 'the old city outline stays hidden');
  t.reply(answer(fresh));
  assert.equal(t.previews.at(-1).type, 'zoning');
});

test('road changes refresh the hovered block and coalesce while a preview is pending', async () => {
  const t = await tools();
  t.key('z');
  t.move(10, 20);
  const first = t.messages.at(-1);
  t.reply(answer(first));
  t.reply(roads());
  const refresh = t.messages.at(-1);
  assert.notEqual(refresh, first);
  assert.deepEqual([refresh.type, ...refresh.path], ['previewZones', 10, 20]);
  t.reply(roads());
  t.reply(roads());
  assert.equal(t.messages.at(-1), refresh, 'waits for the pending answer');
  t.reply(answer(refresh));
  const queued = t.messages.at(-1);
  assert.notEqual(queued, refresh);
  assert.deepEqual([queued.type, ...queued.path], ['previewZones', 10, 20]);
  t.reply(answer(queued));
  const count = t.messages.length;
  t.key('Escape');
  t.reply(roads());
  assert.equal(t.messages.length, count, 'inactive zoning does not request previews');
});

const swept = (t) => t.messages.filter((m) => m.type === 'sweepZone');

test('a drag asks about its whole path and zones it once, on release', async () => {
  const t = await tools();
  t.key('z');
  t.down(10, 20);
  t.move(200, 20);
  t.move(200, 300);
  assert.equal(swept(t).length, 0, 'nothing changes before the release');
  t.reply(answer(t.messages.at(-1)));
  assert.deepEqual([...t.messages.at(-1).path], [10, 20, 200, 20, 200, 300]);
  t.up(200, 300);
  const [only, ...more] = swept(t);
  assert.equal(more.length, 0);
  assert.deepEqual([only.pick, only.zone], [0, 1]);
  assert.deepEqual([...only.path].slice(0, 6), [10, 20, 200, 20, 200, 300]);
});

test('Esc or a right press drops a drag and keeps the brush', async () => {
  const t = await tools();
  const drops = [
    () => t.key('Escape'),
    () => t.canvas.events.pointermove({ clientX: 100, clientY: 20, button: 2 }),
  ];
  t.key('z');
  for (const drop of drops) {
    t.down(10, 20);
    t.move(100, 20);
    drop();
    t.move(120, 20);
    assert.equal(t.previews.findLast((p) => p.type === 'zoning').preview, null);
    t.canvas.events.pointerup({ clientX: 120, clientY: 20, button: 2 });
    assert.equal(swept(t).length, 0);
    assert.equal(t.elements.houses.attributes['aria-pressed'], 'true');
  }
  t.click(10, 20, 2);
  assert.equal(t.elements.houses.attributes['aria-pressed'], 'false', 'then it puts it away');
});

test('K and the buttons switch between blocks, street sides, lots and a rectangle', async () => {
  const t = await tools();
  t.key('k');
  t.key('x');
  const on = (id) => t.elements[id].attributes['aria-pressed'] === 'true';
  assert.ok(on('zone-block'), 'K does nothing without a brush');
  t.key('k');
  assert.ok(on('zone-side') && !on('zone-block'));
  t.pressId('zone-lot');
  t.click(10, 20);
  assert.equal(swept(t).at(-1).pick, 2);
  t.key('u');
  assert.ok(on('zone-lot'), 'unzoning picks the same way');
  t.key('k');
  t.click(10, 20);
  assert.equal(swept(t).length, 1, 'a rectangle needs a drag');
  t.down(10, 20);
  t.move(50, 60);
  t.up(90, 80);
  assert.deepEqual([swept(t).at(-1).pick, swept(t).at(-1).zone], [3, 0]);
});

test('the strip says what a release would do besides', async () => {
  const t = await tools();
  t.key('z');
  t.move(10, 20);
  const hint = () => t.elements['build-hint'].textContent;
  const building = [9, 3, 0, 0, 8, 0, 8, 8];
  const say = (lists) => {
    t.move(10 * Math.random(), 20);
    t.reply({ ...answer(t.messages.findLast((m) => m.type === 'previewZones')), ...lists });
    return hint();
  };
  const changes = new Float32Array([0, 0, 8, 8, 0]);
  assert.match(say({}), /^Already zoned\. Zones whole blocks/);
  assert.match(say({ outlines: new Float32Array() }), /^Streets must enclose/);
  assert.match(
    say({
      changes,
      closing: new Float32Array([...building, ...building]),
      gone: new Float32Array(building),
      roads: new Float32Array([0, 0, 9, 9]),
    }),
    /demolishing 1 building\. 2 buildings will empty and close\./,
  );
  assert.match(say({ changes }), /^Zones whole blocks/);
});

test('a drag out and back zones what its preview showed; a shaky click only its block', async () => {
  const t = await tools();
  t.key('z');
  t.down(10, 20);
  t.move(200, 20);
  t.move(12, 20);
  t.reply(answer(t.messages.findLast((m) => m.type === 'previewZones')));
  const asked = t.messages.findLast((m) => m.type === 'previewZones');
  t.up(12, 20);
  assert.deepEqual([...swept(t).at(-1).path], [...asked.path]);
  assert.deepEqual([...asked.path], [10, 20, 200, 20, 12, 20]);
  t.down(10, 20);
  t.move(13, 20);
  t.up(12, 21);
  assert.deepEqual([...swept(t).at(-1).path], [10, 20]);
});

test('growth refreshes a held drag, and the release says which demolitions it showed', async () => {
  const t = await tools();
  t.key('z');
  t.down(10, 20);
  t.move(200, 20);
  const asked = () => t.messages.filter((m) => m.type === 'previewZones');
  const settle = (lists = {}) => {
    const n = asked().length;
    t.reply({ ...answer(asked().at(-1)), ...lists });
    if (asked().length > n) settle(lists);
  };
  settle();
  const grown = [
    { type: 'buildings', data: new Float32Array(), ids: new Uint32Array() },
    { type: 'zoneColors', loose: new Uint8Array(), lots: new Uint8Array() },
  ];
  const gone = new Float32Array([9, 3, 0, 0, 8, 0, 8, 8]);
  for (const msg of grown) {
    const before = asked().length;
    t.reply(msg);
    assert.equal(asked().length, before + 1, msg.type);
    assert.deepEqual([...asked().at(-1).path], [10, 20, 200, 20]);
    settle({ gone });
  }
  t.up(200, 20);
  assert.deepEqual([...swept(t).at(-1).gone], [...gone]);

  t.reply({ type: 'zoneRefused', demolished: 20 });
  const hint = () => t.elements['build-hint'].textContent;
  assert.match(hint(), /^Not zoned: it would now demolish 20 buildings\./);
  settle({ gone });
  assert.match(hint(), /^Not zoned/, 'the next preview does not hide why');
  t.down(10, 20);
  settle({ gone });
  assert.doesNotMatch(hint(), /Not zoned/);
});

test('agriculture previews a preparation and retires whole fields with a click', async () => {
  const t = await tools();
  t.pressId('category-zones');
  t.pressId('agriculture');
  t.pressId('farm-prepare');
  t.move(50, 60);
  const msg = t.messages.at(-1);
  assert.deepEqual([msg.type, msg.zone, msg.pick], ['previewZones', 20, 1]);
  t.reply({ ...answer(msg), farm: new Float32Array([1000, 75, 135]) });
  assert.match(t.elements['build-hint'].textContent, /75% fertile/);
  t.pressId('farm-retire');
  t.down(50, 60);
  t.up(50, 60);
  assert.equal(swept(t).at(-1).pick, 3);
});
