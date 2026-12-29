import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { ParkLayer } from '../src/park-layer.ts';
import { ParkKind } from '../src/protocol.ts';
import { parkCard } from '../src/ui/park-items.ts';
import { tools } from './main-harness.mjs';
import { worker } from './worker-harness.mjs';

const last = (w, type) => w.messages.findLast((m) => m.type === type);

test('public space prices, preview, stable picking, inspection and removal', async () => {
  const w = await worker(0);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  const { prices } = last(w, 'cityReset');
  const kind = ParkKind.Plaza;
  assert.deepEqual(
    { ...prices.parks[kind] },
    { cost: 1800, upkeep: 55, open: 6, close: 24, visitors: 64 },
  );
  const spot = { x: -10, y: 60, kind };
  await w.send({ type: 'previewPark', ...spot, revision: 7 });
  const preview = last(w, 'parkPreview');
  assert.equal(preview.reason, 0);
  assert.equal(preview.outline.length, 10);
  await w.send({ type: 'placePark', ...spot });
  const { parks, ids } = last(w, 'parks');
  assert.equal(parks.length, 6);
  assert.equal(parks[0], kind);
  const layer = new ParkLayer(new THREE.MeshLambertMaterial());
  layer.set(parks, ids);
  const ray = new THREE.Raycaster(
    new THREE.Vector3(parks[1], 30, parks[2]),
    new THREE.Vector3(0, -1, 0),
  );
  assert.equal(layer.hit(ray)?.id, ids[0]);
  await w.send({ type: 'inspectBuilding', building: ids[0], selection: 3 });
  const { building } = last(w, 'building');
  assert.equal(building.park, kind);
  assert.equal(building.visitors, 0);
  assert.equal(building.warm, undefined, 'only a beach has its days');
  const beach = { park: ParkKind.Beach, visitors: 7, warm: true };
  const facts = Object.fromEntries(parkCard(beach, prices).facts);
  assert.equal(facts['Here now'], '7 of 120 people');
  assert.match(facts.Today, /Warm/);
  assert.equal(building.zone, 12);
  assert.equal(building.ground.length, 8);
  await w.send({ type: 'deleteRoad', x: parks[1], y: parks[2] });
  const removed = last(w, 'parks');
  layer.set(removed.parks, removed.ids);
  assert.equal(layer.hit(ray), null);
  await w.send({ type: 'undo', id: 2 });
  assert.deepEqual([...last(w, 'parks').parks], [...parks]);
  assert.notEqual(last(w, 'parks').ids[0], ids[0]);
  const t = await tools();
  t.reply({ type: 'cityReset', speed: 0, prices });
  t.pressId('category-services');
  t.build('plaza');
  assert.match(t.elements['strip-current'].textContent, /Plaza\$1,800, then \$55 an hour/);
  t.move(30, 40);
  const ask = last(t, 'previewPark');
  assert.equal(ask.kind, kind);
  t.reply({ type: 'parkPreview', revision: ask.revision, reason: 3, outline: preview.outline });
  assert.match(t.elements['build-hint'].textContent, /in the water/);
});
