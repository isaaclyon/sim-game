// Buildings under construction (ADR 0117): what the page draws while the sim counts down to opening.
import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { crew, round } from '../src/building-kit/builders.ts';
import { MeshBuilder } from '../src/building-kit/mesh.ts';
import { craneSpot, drawSite, planSite } from '../src/building-kit/site-model.ts';
import { openSpans } from '../src/building-kit/site-room.ts';
import { SiteLayer } from '../src/building-kit/sites.ts';

const block = (zone, height, x, size = 12) =>
  new Float32Array([zone, height, 0, 0, 1, 4, x, 0, x + size, 0, x + size, size, x, size]);

/** A snapshot of records with their IDs, and `[id, from, until]` per site. */
function snapshot(records, ids, sites) {
  return {
    type: 'buildings',
    paintOnly: false,
    data: new Float32Array(records.flatMap((r) => [...r])),
    ids: new Uint32Array(ids),
    looks: new Int8Array(ids.length),
    stalls: new Uint8Array(ids.length).fill(1),
    sites: new Float64Array(sites.flat()),
  };
}

const layer = () => new SiteLayer(new THREE.MeshBasicMaterial());
const down = (x) => new THREE.Raycaster(new THREE.Vector3(x, 200, 5), new THREE.Vector3(0, -1, 0));

test('every kind of building can be drawn at every stage', () => {
  for (const zone of [1, 2, 3, 4, 5, 6, 9, 10, 11, 14, 15])
    for (const height of [6, 24]) {
      const plan = planSite(block(zone, height, 0, 18));
      for (let p = 0; p <= 1; p += 0.05) {
        const mb = new MeshBuilder({ compact: true });
        drawSite(mb, plan, p);
        const at = mb.geometry().getAttribute('position').array;
        assert.ok(at.length > 0 && at.every(Number.isFinite), `zone ${zone} at ${p}`);
      }
    }
});

test('a site climbs as work goes on, and only tall ones get a crane', () => {
  const plan = planSite(block(2, 24, 0, 18));
  const top = (p) => {
    const mb = new MeshBuilder({ compact: true });
    drawSite(mb, plan, p);
    const g = mb.geometry();
    g.computeBoundingBox();
    return g.boundingBox.max.y;
  };
  assert.ok(top(0.05) < 6 && top(0.3) > top(0.15) && top(0.97) >= 24);
  assert.ok(craneSpot(plan));
  assert.equal(craneSpot(planSite(block(1, 6, 0))), null);
});

test('sites are left out of the finished buildings until they open', () => {
  const sites = layer();
  const opened = [];
  sites.onFinished = (id) => opened.push(id);
  const both = [block(1, 6, 0), block(1, 6, 40)];
  const rest = sites.split(snapshot(both, [3, 7], [[7, 0, 100]]), false);
  assert.deepEqual([...rest.ids], [3]);
  assert.deepEqual([...rest.data], [...both[0]]);
  assert.equal(rest.stalls.length, 1);
  assert.deepEqual([...sites.finished(new Int8Array([1, -1]))], [1]);
  sites.setTime({ tick: 50, secondOfDay: 43200 });
  sites.animate(0);
  assert.equal(sites.hit(down(46)).id, 7);
  assert.equal(sites.hit(down(6)), null);

  assert.deepEqual([...sites.split(snapshot(both, [3, 7], []), true).ids], [3, 7]);
  assert.deepEqual(opened, [7]);
  assert.equal(sites.hit(down(46)), null);
});

test('a site that is demolished does not open, and another city takes nothing over', () => {
  const sites = layer();
  const opened = [];
  sites.onFinished = (id) => opened.push(id);
  sites.split(snapshot([block(1, 6, 0)], [7], [[7, 0, 100]]), true);
  sites.split(snapshot([], [], []), true);
  sites.split(snapshot([block(1, 6, 0)], [7], [[7, 0, 100]]), true);
  sites.split(snapshot([block(2, 30, 90)], [7], [[7, 0, 100]]), false);
  sites.setTime({ tick: 50, secondOfDay: 43200 });
  sites.animate(0);
  assert.equal(sites.hit(down(6)), null);
  assert.equal(sites.hit(down(96)).id, 7);
  assert.deepEqual(opened, []);
});

test('there is no scaffolding or fence where a neighbour stands', () => {
  const ring = [
    [0, 0],
    [12, 0],
    [12, 10],
    [0, 10],
  ];
  const next = ring.map(([x, y]) => [x + 12, y]);
  const half = ring.map(([x, y]) => [x - 12.5, y / 2]);
  const open = openSpans(ring, [next, half]);
  assert.deepEqual([open[0], open[1], open[2]], [[[0, 12]], [], [[0, 12]]]);
  assert.equal(open[3].length, 1, 'beside the shorter neighbour, only past it');
  assert.ok(open[3][0][0] === 0 && open[3][0][1] > 4 && open[3][0][1] < 6);

  const top = (sites) => {
    const mb = new MeshBuilder({ compact: true });
    const plan = planSite(block(11, 9, 0));
    if (sites) plan.open = [[], [], [], []];
    drawSite(mb, plan, 0.7);
    return mb.indexCount;
  };
  assert.ok(top(true) < top(false));
});

test('people work where there is something to stand on, and walk back and forth', () => {
  for (const [zone, height] of [
    [1, 6],
    [2, 24],
    [5, 9],
  ]) {
    const plan = planSite(block(zone, height, 0, 18));
    for (let p = 0; p < 1; p += 0.05)
      for (const { a, b, y } of crew(plan, 7, p)) {
        assert.ok([...a, ...b, y].every(Number.isFinite));
        assert.ok(y >= 0 && y <= height + 0.3, `${y} at ${p}`);
      }
    assert.ok(crew(plan, 7, 0.3).length > 1);
  }
  assert.deepEqual(round(11, 5).back, false);
  assert.equal(round(11, 12).at, 11);
  assert.equal(round(11, 12).walks, false);
  assert.ok(round(11, 20).back && round(11, 20).at < 11);
});
