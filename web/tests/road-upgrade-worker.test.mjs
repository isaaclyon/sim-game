import assert from 'node:assert/strict';
import test from 'node:test';
import { worker } from './worker-harness.mjs';

test('drawing a main road over a street previews, charges and builds an upgrade (ADR 0048)', async () => {
  const w = await worker(0);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  const points = [-1000, -1000, 0, -800, -1000, 0];
  await w.send({ type: 'buildRoad', id: 1, points, class: 0 });
  assert.equal(w.messages.at(-1).success, true);

  await w.send({ type: 'previewRoad', points, plan: true, class: 0, revision: 1 });
  assert.equal(w.messages.at(-1).stops.length, 0, 'same class: nothing to build');
  await w.send({ type: 'previewRoad', points, plan: true, class: 1, revision: 2 });
  const preview = w.messages.at(-1);
  assert.ok(preview.stops.length > 0, 'main over a street plans an upgrade');
  assert.equal(preview.cost, 3000, '$15 per metre over 200 m');

  await w.send({ type: 'buildRoad', id: 2, points, class: 1 });
  assert.equal(w.messages.at(-1).success, true);
});

test('a draft along a road previews the roads it would change to its class (ADR 0048)', async () => {
  const w = await worker(0);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  const points = [-1000, -1000, 0, -800, -1000, 0];
  await w.send({ type: 'buildRoad', id: 1, points, class: 1 });
  assert.equal(w.messages.at(-1).success, true);

  await w.send({ type: 'previewRoad', points, plan: true, class: 0, revision: 1 });
  const along = w.messages.at(-1);
  assert.deepEqual(
    [...along.reclass],
    [2, -1000, -1000, -800, -1000],
    'the main road turns street',
  );
  assert.equal(along.cost, 0, 'downgrading is free');

  const open = [-1000, -600, 0, -800, -600, 0];
  await w.send({ type: 'previewRoad', points: open, plan: true, class: 0, revision: 2 });
  const fresh = w.messages.at(-1);
  assert.ok(fresh.stops.length > 0);
  assert.equal(fresh.reclass.length, 0, 'open ground changes no road');
});

test('clicking a road previews its centreline and price, then changes its class in place (ADR 0050)', async () => {
  const w = await worker(0);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  await w.send({ type: 'buildRoad', id: 1, points: [-1000, -1000, 0, -800, -1000, 0], class: 0 });
  assert.equal(w.messages.at(-1).success, true);
  const roads = () => w.messages.findLast((m) => m.type === 'roads');
  const segments = roads().segments.length;

  await w.send({ type: 'previewRoadClass', x: -900, y: -995, class: 0, revision: 1 });
  let preview = w.messages.at(-1);
  assert.equal(preview.type, 'roadClassPreview');
  assert.equal(preview.revision, 1);
  assert.equal(preview.segment.length, 0, 'already a street: nothing to change');
  assert.equal(preview.cost, null);

  await w.send({ type: 'previewRoadClass', x: -900, y: -995, class: 1, revision: 2 });
  preview = w.messages.at(-1);
  assert.deepEqual([...preview.segment], [-1000, -1000, -800, -1000], 'the road that would change');
  assert.equal(preview.cost, 3000, '$15 per metre over 200 m');
  assert.equal(preview.affordable, true);

  const balance = () => w.messages.findLast((m) => m.type === 'frame').stats.balance;
  const funds = balance();
  const before = w.messages.length;
  await w.send({ type: 'setRoadClass', x: -900, y: -995, class: 1 });
  const after = roads();
  assert.ok(w.messages.indexOf(after) >= before, 'the new roads were sent');
  assert.equal(after.segments.length, segments, 'the same road, in place');
  assert.equal(after.segments.at(-1), 1, 'drawn as a main road');
  assert.equal(balance(), funds - 3000);

  await w.send({ type: 'commandLog' });
  assert.match(w.messages.at(-1).text, /\n\d+ class -900 -995 main\n/);
});

test('a pump blocks a wider road in both previews and on both clicks (ADR 0079)', async () => {
  const w = await worker(0);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  const points = [-1000, -1000, 0, -800, -1000, 0];
  await w.send({ type: 'buildRoad', id: 1, points, class: 0 });
  await w.send({ type: 'placeWater', kind: 0, x: -900, y: -995 });
  const road = { x: -900, y: -1000, class: 1 };
  await w.send({ type: 'previewRoadClass', ...road, revision: 1 });
  assert.deepEqual([...w.messages.at(-1).clearance.slice(0, 2)], [-2, 4]);
  await w.send({ type: 'previewRoad', points, plan: true, class: 1, revision: 2 });
  assert.deepEqual([...w.messages.at(-1).clearance.slice(0, 2)], [-2, 4]);
  const frames = w.messages.length;
  await w.send({ type: 'setRoadClass', ...road });
  await w.send({ type: 'buildRoad', points, id: 2, class: 1 });
  assert.equal(w.messages.at(-1).success, false);
  assert.equal(
    w.messages.slice(frames).some((m) => m.type === 'roads'),
    false,
  );
});

test('a pump blocks a new road and a grid street, and nothing beside it (ADR 0085)', async () => {
  const w = await worker(0);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  const front = [-1000, -1000, 0, -800, -1000, 0];
  await w.send({ type: 'buildRoad', id: 1, points: front, class: 0 });
  await w.send({ type: 'placeWater', kind: 0, x: -900, y: -990 });
  const through = [-900, -1000, 0, -900, -880, 0];
  await w.send({ type: 'previewRoad', points: through, plan: true, class: 0, revision: 1 });
  const said = w.messages.at(-1);
  assert.ok(said.stops.length > 0, 'the road is still drawn');
  assert.deepEqual([...said.clearance.slice(0, 2)], [-2, 4]);
  assert.equal(said.clearance.length, 10);
  await w.send({ type: 'buildRoad', points: through, id: 2, class: 0 });
  assert.equal(w.messages.at(-1).success, false);

  // A street is 6 m to the outside of its sidewalk.
  const wall = Math.max(...said.clearance.filter((_, i) => i >= 2 && i % 2 === 0));
  const beside = [wall + 6, -1000, 0, wall + 6, -940, 0];
  await w.send({ type: 'previewRoad', points: beside, plan: true, class: 0, revision: 3 });
  assert.equal(w.messages.at(-1).clearance, undefined);

  const edge = [-1060, -1080, 0, -980, -1080, 0];
  const grid = { class: 0, cell: 80, points: edge, cursor: [-820, -920] };
  await w.send({ type: 'previewGrid', revision: 2, ...grid });
  const plan = w.messages.at(-1);
  assert.deepEqual([...plan.clearance], [...said.clearance]);
  assert.ok(plan.dropped.length > 0 && plan.dropped.length % 4 === 0);
  await w.send({ type: 'buildGrid', id: 3, ...grid });
  assert.equal(w.messages.at(-1).success, true, 'the rest builds');
});
