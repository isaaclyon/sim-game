// Gardens carry the city's trees; ordinary streets only have a stray one here and there.
import assert from 'node:assert/strict';
import test from 'node:test';
import { MeshBuilder } from '../src/building-kit/mesh.ts';
import { inside } from '../src/building-kit/polygon.ts';
import { lotGeometry } from '../src/lot-scenery/geometry.ts';
import { yardTrees } from '../src/lot-scenery/yard-trees.ts';
import { Clearance } from '../src/scenery/clearance.ts';
import { avenueTrees, streetTrees } from '../src/scenery/trees.ts';

const rect = (x, y, w, d) => [
  [x, y],
  [x + w, y],
  [x + w, y + d],
  [x, y + d],
];
/** Site `i` in a row of lots along a street whose asphalt ends at y = -2.5. */
const site = (i, zone = 1) => ({
  lot: rect(i * 28, 0, 28, 40),
  b: { zone, height: 6, roof: 0, front: 0, era: 1, ring: rect(i * 28 + 8, 6, 12, 11) },
});
const street = () => {
  const c = new Clearance();
  c.setRoads(new Float32Array([-100, -6.5, 1500, -6.5, 0]));
  return c;
};
const middle = (s) => [(s[0][0] + s[4][0]) / 2, (s[0][1] + s[4][1]) / 2];

test('most gardens have trees, inside the lot and off the building, sidewalk and door', () => {
  for (const zone of [1, 2, 3]) {
    let planted = 0;
    for (let i = 0; i < 40; i++) {
      const { lot, b } = site(i, zone);
      const trees = yardTrees(new MeshBuilder(), lot, b, street(), null, false);
      if (trees.length) planted++;
      for (const shape of trees) {
        for (const p of shape) assert.ok(inside(p, lot) && !inside(p, b.ring));
        assert.ok(street().roadGap(...middle(shape)) >= 4.6, 'crown off the sidewalk');
      }
    }
    assert.ok(planted >= 30, `zone ${zone}: ${planted} of 40`);
  }
});

test('the same trees stand near and far, and whatever the state of the garden', () => {
  for (let i = 0; i < 10; i++) {
    const { lot, b } = site(i);
    const at = (care, far) =>
      yardTrees(new MeshBuilder(), lot, { ...b, care }, street(), null, far);
    assert.deepEqual(at(0, false), at(0, true));
    assert.deepEqual(at(0, false), at(-1, false));
  }
});

test('a garden seen from afar draws its trees and nothing else above ground', () => {
  let drawn = 0;
  for (let i = 0; i < 10; i++) {
    const { lot, b } = site(i);
    const [props, trees] = [new MeshBuilder(), new MeshBuilder({ compact: true })];
    const ground = new MeshBuilder({ compact: true, far: true });
    lotGeometry(props, lot, b, street(), ground, undefined, i, trees);
    assert.equal(props.geometry().getAttribute('position').count, 0);
    if (trees.geometry().getAttribute('position').count) drawn++;
  }
  assert.ok(drawn >= 7);
});

test('an ordinary street has a few stray trees, a tree-lined one many', () => {
  const count = (cls, plant) => {
    const c = new Clearance();
    const roads = new Float32Array([0, 0, 3000, 0, cls]);
    c.setRoads(roads);
    c.setZones(new Uint8Array(400 * 40).fill(1), new Float32Array([-100, -160, 8, 400, 40]));
    return plant(roads, c).length;
  };
  const strays = count(0, streetTrees);
  assert.ok(strays >= 30 && strays <= 100, `${strays} strays in 3 km`);
  assert.ok(count(3, avenueTrees) > 5 * strays);
});
