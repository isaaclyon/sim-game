import assert from 'node:assert/strict';
import test from 'node:test';
import { buildBuildingGeometry } from '../src/building-kit/index.ts';
import { archetype } from '../src/building-kit/kit.ts';
import { MeshBuilder } from '../src/building-kit/mesh.ts';
import { stoopAt } from '../src/building-kit/townhouses.ts';
import { lotGeometry } from '../src/lot-scenery/geometry.ts';
import { Clearance } from '../src/scenery/clearance.ts';

const W = 5.6;
const rect = (x, z, w, d) => [
  [x, z],
  [x + w, z],
  [x + w, z + d],
  [x, z + d],
];
/** House `k` of a row whose fronts are on z = 5.5, on a lot from the street at z = 0. */
const house = (k) => ({
  zone: 11,
  height: 10.7 + (k % 3) * 0.25,
  roof: 0,
  front: 0,
  ring: rect(k * W, 5.5, W, 15),
});
const record = (b) => [b.zone, b.height, b.roof, b.front, 1, b.ring.length, ...b.ring.flat()];

test('trim on the front never reaches into the next house, so shared walls cannot flicker', () => {
  for (let k = 0; k < 60; k++) {
    const g = buildBuildingGeometry(new Float32Array(record(house(k))));
    const p = g.getAttribute('position');
    let reach = 0;
    for (let i = 0; i < p.count; i++) {
      const [x, z] = [p.getX(i) - k * W, p.getZ(i)];
      if (z > 5.49) continue;
      reach = Math.max(reach, 5.5 - z);
      assert.ok(x >= -0.01 && x <= W + 0.01, `house ${k} keeps its trim to its own front, ${x}`);
    }
    assert.ok(reach > 1.2 && reach < 2.5, 'a stoop comes out to the street, inside the front area');
  }
});

test('neighbours come in runs of one stone, with some of their own', () => {
  const names = Array.from({ length: 200 }, (_, k) => archetype(house(k)).split('-')[0]);
  const same = names.filter((n, k) => k > 0 && n === names[k - 1]).length;
  assert.ok(same > 90, `${same} of 199 match the house before`);
  assert.ok(same < 180, `${same} of 199`);
  assert.deepEqual([...new Set(names)].sort(), ['brick', 'brownstone', 'cream']);
});

test('front railings leave the stoop open, and the garden stays on its lot', () => {
  for (let k = 0; k < 20; k++) {
    const b = house(k);
    const mb = new MeshBuilder();
    lotGeometry(mb, rect(k * W, 0, W, 40), b, new Clearance(), mb);
    const p = mb.geometry().getAttribute('position');
    const door = k * W + stoopAt(b);
    let railing = 0;
    for (let i = 0; i < p.count; i++) {
      const [x, y, z] = [p.getX(i), p.getY(i), p.getZ(i)];
      assert.ok(x >= k * W - 0.05 && x <= (k + 1) * W + 0.05, `lot ${k}: x ${x - k * W}`);
      assert.ok(z >= -0.05 && z <= 40.05, `lot ${k}: z ${z}`);
      if (y > 0.5 && z < 1) {
        railing++;
        assert.ok(Math.abs(x - door) > 0.5, 'nobody climbs a railing to the door');
      }
    }
    assert.ok(railing > 0, 'railings along the pavement');
  }
});
