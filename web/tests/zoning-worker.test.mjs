import assert from 'node:assert/strict';
import test from 'node:test';
import { worker } from './worker-harness.mjs';

/** An open town with everything unlocked and one block, `[0, 0]` to `[w, h]`. */
async function block(w, h) {
  const t = await worker(0, 1, undefined, false, true);
  t.ready();
  await t.init;
  const sides = [
    [0, 0, w, 0],
    [w, 0, w, h],
    [w, h, 0, h],
    [0, h, 0, 0],
  ];
  for (const [ax, ay, bx, by] of sides)
    await t.send({ type: 'buildRoad', id: 1, points: [ax, ay, 0, bx, by, 0], class: 0 });
  const last = (type) => t.messages.findLast((m) => m.type === type);
  const grow = async (steps) => {
    await t.send({ type: 'setSpeed', speed: 10 });
    for (let i = 0; i < steps; i++) t.advance(200);
    await t.send({ type: 'setSpeed', speed: 0 });
  };
  return { ...t, last, grow };
}

test('a release never demolishes homes that grew after its preview', async () => {
  const t = await block(300, 240);
  for (const at of [
    [150, 10],
    [290, 120],
    [150, 230],
    [10, 120],
  ])
    await t.send({ type: 'sweepZone', pick: 1, path: at, zone: 1 });
  const drag = { pick: 0, path: [110, 115, 190, 115], zone: 3 };
  await t.send({ type: 'previewZones', ...drag, revision: 1 });
  const early = t.last('zonePreview').gone;
  assert.equal(early.length, 0);
  await t.grow(700);
  const homes = t.last('buildings').ids.length;
  assert.ok(homes > 0);
  const zones = t.messages.filter((m) => m.type === 'zones').length;
  await t.send({ type: 'sweepZone', ...drag, gone: early });
  assert.ok(t.last('zoneRefused')?.demolished > 0, 'homes stand where the way in would go');
  assert.equal(t.last('buildings').ids.length, homes);
  assert.equal(t.messages.filter((m) => m.type === 'zones').length, zones, 'nothing zoned');

  await t.send({ type: 'previewZones', ...drag, revision: 2 });
  const { gone } = t.last('zonePreview');
  const refusals = t.messages.filter((m) => m.type === 'zoneRefused').length;
  await t.send({ type: 'sweepZone', ...drag, gone });
  assert.equal(t.messages.filter((m) => m.type === 'zoneRefused').length, refusals);
  assert.equal(
    t.last('buildings').ids.length,
    homes - t.messages.findLast((m) => m.type === 'zoneRefused').demolished,
  );
});

test('zone colours follow lots that townhouses recut as they grow', async () => {
  const t = await block(120, 120);
  await t.send({ type: 'sweepZone', pick: 0, path: [60, 60], zone: 1 });
  await t.grow(100);
  await t.send({ type: 'sweepZone', pick: 0, path: [60, 60], zone: 11 });
  const before = t.last('zoneColors').lots.length;
  await t.grow(700);
  const { lots } = t.last('zoneColors');
  assert.ok(lots.length > before, `${before} lots, then ${lots.length}`);
  let rings = 0;
  const all = t.last('lots').rings;
  for (let i = 0; i < all.length; i += 1 + 2 * all[i]) rings++;
  assert.equal(rings, lots.length);
});
