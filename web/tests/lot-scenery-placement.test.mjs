import assert from 'node:assert/strict';
import test from 'node:test';
import { access, reach } from '../src/lot-scenery/placement.ts';
import { Clearance } from '../src/scenery/clearance.ts';

const lot = [
  [0, 0],
  [20, 0],
  [20, 30],
  [0, 30],
];
const wall = (y) => ({ a: [5, y], L: 10, u: [1, 0], n: [0, -1] });

test('a wall a wider road left past the edge of its lot has no yard, not an endless one', () => {
  assert.equal(reach(lot, wall(8), 5, 0), 8);
  assert.equal(reach(lot, wall(-2), 5, 0), 0);
  assert.equal(access(lot, wall(-2), 5, 2, 0, [], new Clearance()), null);
});

test('gapsNear ends for any box, and still finds the roads near it', () => {
  const roads = new Clearance();
  roads.setRoads(new Float32Array([0, 0, 100, 0, 0, 0, 0, 0, 100, 0]));
  const near = roads.gapsNear([10, 10, 14, 14], 12);
  assert.equal(near(12, 10), roads.roadGap(12, 10));
  assert.equal(roads.gapsNear([1000, 1000, 1010, 1010], 12), null);
  const inf = Infinity;
  for (const far of [inf, -inf, 1e30, -1e30, Number.NaN])
    for (const box of [
      [far, far, far, far],
      [far, 0, far, 1],
      [0, far, 1, far],
    ])
      assert.equal(roads.gapsNear(box, 12), null, String(box));
  for (const far of [1e9, 1e30, inf]) {
    const all = roads.gapsNear([-far, -far, far, far], 12);
    assert.equal(all(12, 10), roads.roadGap(12, 10));
  }
});
