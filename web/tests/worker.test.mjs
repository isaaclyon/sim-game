import assert from 'node:assert/strict';
import test from 'node:test';
import { worker } from './worker-harness.mjs';

test('normal worker frames report residents separately from cars', async () => {
  const w = await worker(0);
  w.ready();
  await w.init;
  const frame = () => w.messages.findLast((msg) => msg.type === 'frame');
  assert.equal(frame().stats.population, 0);
  assert.equal(frame().stats.agents, 0);
  // An empty town wants a little of everything (ADR 0025).
  const { residential, commercial, industrial } = frame().stats.demand;
  assert.ok(residential > 0 && commercial > 0 && industrial > 0);
  await w.send({ type: 'fillBlock', x: 50, y: 50, zone: 1 });
  for (let i = 0; i < 1200; i++) w.advance(101);
  assert.ok(frame().stats.population > 0);
  assert.equal(frame().stats.driving, 0);
  assert.ok(frame().stats.demand.residential < residential, 'residents fill housing demand');
});

// Through the homes themselves: a road behind them takes none (ADR 0086). Snap flags 0 keep the
// drawn points exactly where they are (ADR 0038).
const BUILDS = {
  buildRoad: [75, -100, 0, 75, 350, 0],
  buildCurve: [60, -100, 0, 80, 125, 0, 60, 350, 0],
};
for (const type of ['buildRoad', 'buildCurve', 'deleteRoad', 'buildGrid', 'setRoadClass']) {
  test(`${type} publishes reduced population and unemployment immediately when occupied homes are cut while paused`, async () => {
    const w = await worker(0);
    w.ready();
    await w.init;
    await w.water();
    await w.send({ type: 'fillBlock', x: 50, y: 50, zone: 2 });
    for (let i = 0; i < 1200; i++) w.advance(101);
    await w.send({ type: 'setSpeed', speed: 0 });
    const before = w.messages.findLast((msg) => msg.type === 'frame');
    assert.ok(before.stats.population > 0);
    const frames = w.messages.filter((msg) => msg.type === 'frame').length;
    const roads = w.messages.findLast((msg) => msg.type === 'roads').segments;
    // Road 3 is a street with a home within reach of bus lanes.
    const i = type === 'setRoadClass' ? 15 : 0;
    const at = { x: (roads[i] + roads[i + 2]) / 2, y: (roads[i + 1] + roads[i + 3]) / 2 };
    const click = {
      deleteRoad: { type, ...at },
      setRoadClass: { type, ...at, class: 8 },
      buildGrid: { type, points: [60, -60, 0, 60, 60, 0], cell: 120, cursor: [180, 180], class: 0 },
    }[type] ?? { type: 'buildRoad', points: BUILDS[type], class: 0, chain: type === 'buildCurve' };
    await w.send({ ...click, id: 98 });
    assert.equal(
      w.messages.findLast((m) => m.type === 'buildResult')?.retry,
      true,
      'unshown losses keep the draft in hand',
    );
    const preview = w.messages.findLast((m) => m.revision === 98);
    const shown = preview.lost ?? preview.clearance;
    assert.ok(shown[0] > 0);
    const wrong = shown.slice();
    wrong[2] += 1;
    await w.send({ ...click, id: 99, shown: wrong });
    assert.equal(
      w.messages.findLast((m) => m.type === 'buildResult' && m.id === 99)?.retry,
      true,
      'same number but a different footprint',
    );
    assert.equal(
      w.messages.findLast((m) => m.type === 'frame'),
      before,
    );
    await w.send({ ...click, id: 100, shown });
    if (type.startsWith('build')) {
      const result = w.messages.findLast((m) => m.type === 'buildResult');
      assert.equal(result.success, true);
      if (type === 'buildCurve') assert.deepEqual([...result.control], [80, 125]);
    }
    assert.equal(w.messages.filter((msg) => msg.type === 'frame').length, frames + 1);
    const after = w.messages.findLast((msg) => msg.type === 'frame');
    assert.notEqual(after, before, 'paused construction must publish new statistics');
    assert.equal(after.stats.tick, before.stats.tick);
    assert.ok(after.stats.population < before.stats.population);
    const adults = after.stats.population - after.stats.children;
    assert.ok(after.stats.unemployed <= adults);
    assert.notEqual(after.stats.unemployed, before.stats.unemployed);
    assert.equal(
      after.stats.unemploymentPercent,
      adults === 0 ? 0 : Math.fround((after.stats.unemployed * 100) / adults),
    );
  });
}

test('curve preview, build and bulldoze agree across the worker boundary while paused', async () => {
  const w = await worker();
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  const before = w.messages.find((msg) => msg.type === 'roads').segments;
  const points = [-1000, -1000, 0, -900, -900, 0, -800, -1000, 0];
  await w.send({ type: 'previewRoad', points, plan: true, revision: 10 });
  const preview = w.messages.at(-1);
  assert.equal(preview.revision, 10);
  assert.ok(preview.stops.length > 6);
  assert.deepEqual([...preview.points], [-1000, -1000, -900, -900, -800, -1000]);
  assert.equal(preview.guides.length, 0, 'no snapping asked for');
  await w.send({ type: 'buildRoad', points, class: 0, id: 20 });
  const result = w.messages.at(-1);
  assert.equal(result.type, 'buildResult');
  assert.equal(result.id, 20);
  assert.equal(result.success, true);
  assert.deepEqual([...result.end], [-800, -1000]);
  const added = w.messages.findLast((msg) => msg.type === 'roads').segments.slice(before.length);
  assert.equal(added.length / 5, preview.stops.length / 3 - 1);
  await w.send({ type: 'previewBulldoze', x: -900, y: -950, revision: 11 });
  const selected = w.messages.at(-1);
  assert.equal(selected.revision, 11);
  assert.equal(selected.segment.length / 2, added.length / 5 + 1);
  for (let i = 0; i < added.length / 5; i++) {
    assert.deepEqual(
      [...selected.segment.slice(i * 2, i * 2 + 4)],
      [...added.slice(i * 5, i * 5 + 4)],
    );
  }
  await w.send({ type: 'deleteRoad', x: -900, y: -950 });
  assert.deepEqual(w.messages.findLast((msg) => msg.type === 'roads').segments, before);
  assert.equal(w.messages.at(-1).type, 'frame');
  assert.equal(w.messages.at(-1).stats.tick, 0);
  await w.send({ type: 'buildRoad', points, class: 0, id: 21 });
  assert.equal(w.messages.at(-1).success, true, 'a deleted curve does not block rebuilding');
  assert.deepEqual(
    w.messages.findLast((msg) => msg.type === 'roads').segments.slice(before.length),
    added,
  );
  const count = w.messages.length;
  await w.send({ type: 'buildRoad', points, class: 0, id: 22 });
  assert.equal(w.messages.length, count + 1, 'refused builds do not publish a changed network');
  assert.equal(w.messages.at(-1).id, 22);
  assert.equal(w.messages.at(-1).success, false);
  assert.equal(w.messages.at(-1).end, null);
});

test('previews and builds guide points the same way across the worker boundary', async () => {
  const w = await worker(0);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  // Leaving a road's end nearly square to it, all snapping on: 90° and a whole 8 m cell.
  const all = 7;
  await w.send({ type: 'buildRoad', points: [-1000, -1000, 0, -900, -1000, 0], class: 0, id: 1 });
  const points = [-900, -1000, all, -897, -939, all];
  await w.send({ type: 'previewRoad', points, plan: true, revision: 3 });
  const preview = w.messages.at(-1);
  assert.deepEqual([...preview.points], [-900, -1000, -900, -936]);
  assert.equal(preview.guides.length, 4, 'one guide line');
  assert.equal(preview.length, 64);
  assert.equal(Math.round(preview.angle), 90);
  // One angle mark, at the start: the end joins nothing. Square to the road it leaves.
  assert.deepEqual(
    [...preview.angles].map((v) => Math.round(v) + 0),
    [-900, -1000, -1, 0, 0, 1],
  );
  assert.deepEqual([...preview.stops.slice(-3, -1)], [-900, -936]);
  await w.send({ type: 'buildRoad', points, class: 0, id: 2 });
  assert.deepEqual([...w.messages.at(-1).end], [-900, -936]);
  // A curve's control point is only guided, not planned.
  await w.send({ type: 'previewRoad', points, plan: false, revision: 4 });
  assert.equal(w.messages.at(-1).stops.length, 0);
  assert.equal(w.messages.at(-1).angles.length, 6, 'the start mark, but none at the control point');
});

test('every preview request gets a reply even during WASM initialization', async () => {
  const w = await worker();
  for (const points of [null, [0, 0, 7], [0, 0, 7, 100, 0, 7], [0, 0, 7, 50, 50, 7, 100, 0, 7]]) {
    await w.send(
      points
        ? { type: 'previewRoad', points, plan: true, revision: 7 }
        : { type: 'previewBulldoze', x: 0, y: 0, revision: 7 },
    );
    assert.equal(w.messages.at(-1)?.revision, 7);
    const reply = w.messages.pop();
    assert.equal((reply.segment ?? reply.stops).length, 0);
  }
  w.ready();
  await w.init;
  const roads = w.messages.find((msg) => msg.type === 'roads').segments;
  const x = (roads[0] + roads[2]) / 2;
  const y = (roads[1] + roads[3]) / 2;
  await w.send({ type: 'previewBulldoze', x, y, revision: 8 });
  assert.equal(w.messages.at(-1).segment.length, 4);
  await w.send({ type: 'setSpeed', speed: 0 });
  await w.send({ type: 'deleteRoad', x, y });
  assert.equal(w.messages.at(-9).type, 'roads');
  assert.equal(w.messages.at(-9).segments.length, roads.length - 5);
  assert.equal(w.messages.at(-8).type, 'power', 'grids follow roads (ADR 0041)');
  assert.equal(w.messages.at(-7).type, 'water', 'so do water networks (ADR 0052)');
  assert.equal(w.messages.at(-5).type, 'sidewalks', 'so do its walkers (ADR 0096)');
  assert.equal(w.messages.at(-6).type, 'traffic', 'the traffic view drops the road (ADR 0057)');
  assert.equal(w.messages.at(-4).type, 'services', 'and service gaps follow power');
  assert.equal(w.messages.at(-3).type, 'schoolView', 'and school areas follow roads (ADR 0055)');
  assert.equal(w.messages.at(-2).type, 'parking', 'and curb parking follows roads (ADR 0097)');
  assert.equal(w.messages.at(-1).type, 'frame', 'paused edits refresh cars and signals');
  assert.equal(w.messages.at(-1).stats.tick, 0, 'deletion does not advance time');
});

test('the worker sends the zone grid on start and after each paint that changes it', async () => {
  const w = await worker();
  w.ready();
  await w.init;
  const first = w.messages.find((msg) => msg.type === 'zones');
  const [x0, y0, cell, cols, rows] = first.layout;
  assert.equal(cell, 8);
  assert.equal(first.cells.length, cols * rows);
  assert.ok(first.cells.every((c) => c === 0));
  // Residential high density over the first 3 x 2 cells.
  await w.send({ type: 'paintZone', ax: x0, ay: y0, bx: x0 + 24, by: y0 + 16, zone: 2 });
  const painted = w.messages.findLast((msg) => msg.type === 'zones');
  assert.notEqual(painted, first);
  assert.equal(w.messages.at(-1).type, 'frame', 'zoning can add alleys, which can move cars');
  assert.deepEqual([...painted.cells.slice(0, 4)], [2, 2, 2, 0]);
  assert.deepEqual([...painted.cells.slice(cols, cols + 4)], [2, 2, 2, 0]);
  assert.equal(painted.cells[2 * cols], 0);
  const count = w.messages.length;
  await w.send({ type: 'paintZone', ax: x0, ay: y0, bx: x0 + 24, by: y0 + 16, zone: 2 });
  assert.equal(w.messages.length, count, 'a paint that changes nothing sends nothing');
  await w.send({ type: 'paintZone', ax: x0, ay: y0, bx: x0 + 24, by: y0 + 16, zone: 12 });
  assert.equal(w.messages.length, count, 'unknown zones are refused');
});

test('a click fills the block under it, and its lots are sent', async () => {
  const w = await worker();
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  const lots = w.messages.find((msg) => msg.type === 'lots');
  assert.equal(lots.rings.length, 0, 'no lots before zoning');
  // The generated town's first block lies between its first two parallel roads.
  const roads = w.messages.find((msg) => msg.type === 'roads').segments;
  const [x0, y0] = [Math.min(roads[0], roads[2]), Math.min(roads[1], roads[3])];
  const [x, y] = [x0 + 50, y0 + 50];
  await w.send({ type: 'previewZones', pick: 0, path: [x, y], zone: 1, revision: 3 });
  const outline = w.messages.at(-1);
  assert.equal(outline.type, 'zonePreview');
  assert.equal(outline.revision, 3);
  assert.ok(outline.outlines[0] >= 4, 'a closed block has at least four corners');
  assert.ok(outline.changes.length > 0, 'and ground to zone');
  const outside = { pick: 0, path: [x0 - 500, y0 - 500], zone: 1 };
  await w.send({ type: 'previewZones', ...outside, revision: 4 });
  assert.equal(w.messages.at(-1).outlines.length, 0, 'no block outside the town');
  const count = w.messages.length;
  await w.send({ type: 'sweepZone', ...outside });
  assert.equal(w.messages.length, count, 'filling outside every block changes nothing');
  await w.send({ type: 'sweepZone', pick: 0, path: [x, y], zone: 1 });
  const zones = w.messages.findLast((msg) => msg.type === 'zones');
  assert.ok(zones.cells.some((c) => c === 1));
  const cut = w.messages.findLast((msg) => msg.type === 'lots');
  assert.ok(cut.rings.length > 0);
  // Every ring is a point count of at least three, then that many points, end to end.
  let i = 0;
  while (i < cut.rings.length) {
    assert.ok(cut.rings[i] >= 3);
    i += 1 + 2 * cut.rings[i];
  }
  assert.equal(i, cut.rings.length);
  assert.equal(w.messages.at(-1).type, 'frame');
  assert.equal(w.messages.at(-1).stats.tick, 0, 'filling does not advance time');
});

test('frames carry the sim-owned day clock, which pause holds and speed scales', async () => {
  const w = await worker();
  w.ready();
  await w.init;
  const clock = () => {
    const { stats } = w.messages.findLast((msg) => msg.type === 'frame');
    return [stats.day, stats.secondOfDay];
  };
  // A tick is f32 0.1 s, a hair over 100 ms, so give each step a little slack.
  w.advance(1001);
  assert.deepEqual(clock(), [1, 6 * 3600 + 18], 'one second at 1x is 18 clock seconds');
  await w.send({ type: 'setSpeed', speed: 0 });
  const frames = w.messages.length;
  w.advance(5000);
  assert.equal(w.messages.length, frames, 'paused: no ticks, no new frames');
  await w.send({ type: 'setSpeed', speed: 3 });
  for (let i = 0; i < 10; i++) w.advance(101);
  assert.deepEqual(clock(), [1, 6 * 3600 + 72], 'one real second at 3x is 54 clock seconds');
});
