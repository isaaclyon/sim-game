import assert from 'node:assert/strict';
import test from 'node:test';
import { LandRefusal, MAP_SIZE, MapKind, RoadClass } from '../src/protocol.ts';
import { tools } from './main-harness.mjs';
import { worker } from './worker-harness.mjs';

const latest = (w, type) => w.messages.findLast((m) => m.type === type);

/** A town by the river that `seed` makes, and the line across it nearest the map's middle. */
async function beside(seed) {
  const w = await worker(0, MAP_SIZE.cols, undefined, false, true);
  w.ready();
  await w.init;
  await w.send({ type: 'newCity', map: MapKind.River, seed });
  await w.send({ type: 'setSpeed', speed: 0 });
  const { river } = latest(w, 'land');
  const [x0, y0, x1, y1] = latest(w, 'roads').bounds;
  const middle = [(x0 + x1) / 2, (y0 + y1) / 2];
  // The outline point nearest the middle, and the way there.
  let best = [Infinity, 0, 0];
  for (let i = 1; i < 1 + 2 * river[0]; i += 2) {
    const d = Math.hypot(river[i] - middle[0], river[i + 1] - middle[1]);
    if (d < best[0]) best = [d, river[i], river[i + 1]];
  }
  const way = [(best[1] - middle[0]) / best[0], (best[2] - middle[1]) / best[0]];
  const at = (d) => [best[1] + way[0] * d, best[2] + way[1] * d, 0];
  return { w, at };
}

test('the river comes once a city, before its roads, and a flat map has none', async () => {
  const { w } = await beside(3);
  const order = w.messages.map((m) => m.type);
  const reset = order.lastIndexOf('cityReset');
  assert.ok(order.indexOf('land', reset) < order.indexOf('roads', reset));
  assert.ok(latest(w, 'land').river.length > 1000);
  const preview = await w.previewMap({ map: MapKind.River, seed: 3 });
  assert.deepEqual(
    [...preview.river],
    [...latest(w, 'land').river],
    'the picture shows this river',
  );
  await w.send({ type: 'newCity', map: MapKind.Flat, seed: 3 });
  assert.equal(latest(w, 'land').river.length, 0);
});

test('a draft over the river shows its bridge and price, and the build charges it', async () => {
  const { w, at } = await beside(3);
  const ask = (points) => ({ type: 'previewRoad', revision: 1, class: 0, plan: true, points });
  const across = [...at(-40), ...at(170)];
  await w.send(ask(across));
  const { land, cost } = latest(w, 'roadPreview');
  assert.equal(land.refusal, LandRefusal.None);
  assert.equal(land.bridges.length, 5);
  const [ax, ay, bx, by] = land.bridges;
  assert.ok(Math.abs(land.cost - 500 * Math.hypot(bx - ax, by - ay)) < 2);
  assert.ok(cost > land.cost && cost < land.cost + 5000);

  await w.send(ask([...at(-40), ...at(40)]));
  assert.equal(latest(w, 'roadPreview').land.refusal, LandRefusal.End);
  await w.send(ask(at(40)));
  assert.equal(latest(w, 'roadPreview').land.refusal, LandRefusal.End, 'nor can one start there');

  await w.send({ type: 'buildRoad', id: 1, points: across, class: 0 });
  assert.equal(latest(w, 'buildResult').success, true);
  assert.deepEqual([...latest(w, 'roads').bridges], [...land.bridges]);
  await w.send({ type: 'undo' });
  assert.equal(latest(w, 'roads').bridges.length, 0);
});

test('a first visit asks for a river', async () => {
  const t = await tools();
  assert.equal(t.messages[0].type, 'init');
  assert.equal(t.messages[0].map, MapKind.River);
  assert.equal(t.messages[0].cols, 76);
  assert.equal(t.messages[0].rows, 76);
});

test('the sign by the cursor prices the bridge, or says why there cannot be one', async () => {
  const t = await tools();
  t.reply({
    type: 'land',
    river: new Float32Array([3, 0, 0, 9, 0, 9, 9]),
    edges: new Float32Array([0, 0, 9, 9]),
  });
  assert.equal(t.previews.at(-1).river.length, 7);
  t.key('r');
  t.click(0, 0);
  t.move(200, 0);
  const ask = t.messages.findLast((m) => m.type === 'previewRoad');
  const bridges = new Float32Array([50, 0, 150, 0, RoadClass.Street]);
  const reply = {
    type: 'roadPreview',
    revision: ask.revision,
    points: new Float32Array([0, 0, 200, 0]),
    stops: new Float32Array([0, 0, 0, 200, 0, 0]),
    guides: new Float32Array(),
    angles: new Float32Array(),
    reclass: new Float32Array(),
    length: 200,
    angle: Number.NaN,
    cost: 52000,
    affordable: true,
    land: { refusal: 0, cost: 50000, bridges },
  };
  t.reply(reply);
  const sign = t.elements['road-readout'];
  assert.match(sign.textContent, /\$52,000/);
  assert.match(sign.textContent, /\$50,000 of it for the bridge/);
  assert.equal(t.previews.findLast((p) => p.type === 'road').bridges, bridges);
  t.move(120, 0);
  t.reply({
    ...reply,
    revision: t.messages.findLast((m) => m.type === 'previewRoad').revision,
    stops: new Float32Array(),
    cost: null,
    land: { refusal: LandRefusal.End, cost: 0, bridges: new Float32Array() },
  });
  assert.match(sign.textContent, /cannot end over the water/);
  assert.equal(sign.classList.contains('refused'), true);
});
