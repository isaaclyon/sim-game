// Tree-lined streets (ADR 0062) carry trees on both sides wherever they run.
import assert from 'node:assert/strict';
import test from 'node:test';
import { Clearance } from '../src/scenery/clearance.ts';
import { avenueTrees, streetTrees } from '../src/scenery/trees.ts';
import { placeStreetlights } from '../src/streetlights.ts';

const [STREET, TREE_LINED] = [0, 3];

function place(segments) {
  const roads = new Float32Array(segments);
  const clearance = new Clearance();
  clearance.setRoads(roads);
  return { roads, trees: avenueTrees(roads, clearance), other: streetTrees(roads, clearance) };
}

test('a tree-lined street has a tree every 10 m on both sidewalks, zoned or not', () => {
  const { trees, other } = place([0, 0, 200, 0, TREE_LINED]);
  assert.equal(trees.length, 40);
  assert.equal(trees.filter((t) => t.y > 0).length, 20);
  for (const t of trees) assert.ok(Math.abs(Math.abs(t.y) - 5.2) < 1e-6, 'on the sidewalk');
  assert.equal(other.length, 0, 'not planted twice');
  assert.equal(place([0, 0, 200, 0, STREET]).trees.length, 0);
});

test('spacing carries across the short samples of a curve', () => {
  const samples = [];
  for (let x = 0; x < 200; x += 4) samples.push(x, 0, x + 4, 0, TREE_LINED);
  const xs = (list) => list.map((t) => Math.round(t.x)).sort((a, b) => a - b);
  assert.deepEqual(xs(place(samples).trees), xs(place([0, 0, 200, 0, TREE_LINED]).trees));
});

test('trees keep out of the lamps and off crossing roads', () => {
  const { roads, trees } = place([
    ...[-100, 0, 0, 0, TREE_LINED],
    ...[0, 0, 100, 0, TREE_LINED],
    ...[0, -100, 0, 0, STREET],
    ...[0, 0, 0, 100, STREET],
  ]);
  const lamps = placeStreetlights(roads);
  assert.ok(trees.length > 20 && lamps.length > 0);
  for (const t of trees) {
    assert.ok(Math.abs(t.x) > 4.9, `tree on the crossing at ${t.x}`);
    for (let i = 0; i < lamps.length; i += 3)
      assert.ok(Math.hypot(t.x - lamps[i], t.y - lamps[i + 1]) > 3);
  }
});
