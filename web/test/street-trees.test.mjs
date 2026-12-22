// Tree-lined streets (ADR 0062) carry trees on both sides wherever they run.
import assert from 'node:assert/strict';
import test from 'node:test';
import { Clearance } from '../src/scenery/clearance.ts';
import { avenueTrees, promenadeTrees, streetTrees, TreeLayer } from '../src/scenery/trees.ts';
import { placeStreetlights } from '../src/streetlights.ts';

const [STREET, TREE_LINED] = [0, 3];

function place(segments, lots = []) {
  const roads = new Float32Array(segments);
  const clearance = new Clearance();
  clearance.setRoads(roads);
  clearance.setLots(new Float32Array(lots));
  return { roads, trees: avenueTrees(roads, clearance), other: streetTrees(roads, clearance) };
}

test('a tree-lined street has a tree every 10 m on both sidewalks, zoned or not', () => {
  const { trees, other } = place([0, 0, 200, 0, TREE_LINED]);
  assert.equal(trees.length, 40);
  assert.equal(trees.filter((t) => t.y > 0).length, 20);
  for (const t of trees) assert.ok(Math.abs(Math.abs(t.y) - 4.5) < 1e-6, 'on the sidewalk');
  assert.equal(other.length, 0, 'not planted twice');
  assert.equal(place([0, 0, 200, 0, STREET]).trees.length, 0);
});

test('lots and dense buildings beside a tree-lined street leave its trees standing', () => {
  // Lots start at the asphalt, so they hold the sidewalk; dense walls start 0.8 m from it.
  const lot = (side) => [4, 0, 4 * side, 200, 4 * side, 200, 40 * side, 0, 40 * side];
  const road = [0, 0, 200, 0, TREE_LINED];
  const { trees } = place(road, [...lot(1), ...lot(-1)]);
  assert.deepEqual(trees, place(road).trees);
  const TRUNK = 0.22;
  for (const t of trees) {
    assert.ok(Math.abs(t.y) - TRUNK > 4, 'off the asphalt');
    assert.ok(Math.abs(t.y) + TRUNK < 4.8, 'clear of the walls');
  }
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

test('streets that meet do not plant two trees in one place', () => {
  const legs = [-120, 0, 0, 0, TREE_LINED, 0, 0, 120, 0, TREE_LINED];
  legs.push(0, -120, 0, 0, TREE_LINED, 0, 0, 0, 120, TREE_LINED);
  for (const segments of [legs, legs.slice(5, 15)]) {
    const { trees } = place(segments);
    assert.ok(trees.length > 20);
    for (const [i, a] of trees.entries())
      for (const b of trees.slice(i + 1)) assert.ok(Math.hypot(a.x - b.x, a.y - b.y) >= 5);
  }
});

test('every tree is drawn, however many there are', () => {
  const layer = new TreeLayer();
  const forest = (n) =>
    Array.from({ length: n }, (_, x) => ({
      x,
      y: 0,
      kind: x % 4 ? 'street' : 'conifer',
      scale: 1,
    }));
  for (const n of [0, 100, 40000, 100]) {
    layer.set(forest(n));
    const counts = layer.group.children
      .map((m) => m.geometry.instanceCount ?? m.count)
      .sort((a, b) => a - b);
    const conifers = Math.ceil(n / 4);
    assert.deepEqual(
      counts,
      [n, n - conifers, conifers * 2].sort((a, b) => a - b),
    );
  }
});

test('a pedestrian street has trees down its middle, clear of its ends and crossings', () => {
  const PEDESTRIAN = 6;
  const roads = new Float32Array([0, 0, 120, 0, PEDESTRIAN, 120, 0, 240, 0, STREET]);
  const trees = promenadeTrees(roads);
  assert.deepEqual(
    trees.map((t) => [t.x, t.y]),
    [20, 40, 60, 80, 100].map((x) => [x, 0]),
  );
  assert.equal(place([0, 0, 120, 0, PEDESTRIAN]).other.length, 0, 'none along its sides');
});
