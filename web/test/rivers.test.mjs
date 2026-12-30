import assert from 'node:assert/strict';
import test from 'node:test';
import { MapKind } from '../src/protocol-land.ts';
import { River } from '../src/scenery/river.ts';
import { riverMeshes } from '../src/scenery/river-bed.ts';
import { realLand } from '../tests/real-land.mjs';

/** Two arms 100 m wide leave a 2 km map by its top and one by its left side, round an island:
 * outlines with the river on their left, as the sim sends them. */
const EDGES = [0, 0, 2000, 2000];
const OUTER = [
  [0, 400],
  [1600, 400],
  [1600, 2000],
  [1500, 2000],
  [1500, 1200],
  [700, 1200],
  [700, 2000],
  [600, 2000],
  [600, 500],
  [0, 500],
];
const ISLAND = [
  [800, 600],
  [800, 1100],
  [1400, 1100],
  [1400, 600],
];
const flat = (ring) => [ring.length, ...ring.flat()];
const river = new River(new Float32Array([...flat(OUTER), ...flat(ISLAND)]), EDGES);

test('distances hold round islands, forks and corners', () => {
  assert.equal(river.distance(300, 450), -50);
  assert.equal(river.distance(300, 300), 100);
  assert.equal(river.distance(1100, 850), 250, 'the island is land');
  assert.equal(river.distance(1450, 850), -50, 'and the water past it is not');
  assert.ok(Math.abs(river.distance(1700, 300) - Math.hypot(100, 100)) < 1e-9);
  assert.ok(Math.abs(river.distance(790, 590) + Math.hypot(10, 10)) < 1e-9);
  assert.equal(river.distance(1100, 1900), 400, 'land between two arms');
});

/** The bank's left side is wet, all along. */
function wetOnTheLeft(water) {
  for (const bank of water.outline())
    for (let i = 1; i < bank.length; i += 7) {
      const [a, b] = [bank[i - 1], bank[i]];
      const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
      if (l < 1) continue;
      const at = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
      const off = (by) => [at[0] - ((b[1] - a[1]) / l) * by, at[1] + ((b[0] - a[0]) / l) * by];
      assert.ok(water.distance(...off(8)) < 0, `${at}`);
    }
}

test('each arm of a delta runs on past its own side of the map', () => {
  const { river: delta, edges } = realLand(MapKind.Delta, 3);
  const past = ([x, y]) => x < edges[0] || y < edges[1] || x > edges[2] || y > edges[3];
  const arms = delta.outline().filter((bank) => past(bank[0]) || past(bank.at(-1)));
  assert.ok(arms.length >= 3, `${arms.length}`);
  for (const bank of arms)
    for (const [i, p] of bank.entries())
      if (i > 0)
        assert.ok(Math.hypot(p[0] - bank[i - 1][0], p[1] - bank[i - 1][1]) < 1500, 'no leaps');
  wetOnTheLeft(delta);
});

test('islands are left out of the water', () => {
  const [, opening] = riverMeshes(river, -9);
  const [position, index] = [opening.geometry.getAttribute('position'), opening.geometry.index];
  const covers = (x, y) => {
    for (let i = 0; i < index.count; i += 3) {
      const [a, b, c] = [0, 1, 2].map((k) => {
        const v = index.getX(i + k);
        return [position.getX(v), position.getZ(v)];
      });
      const side = (p, q) => (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]);
      const sides = [side(a, b), side(b, c), side(c, a)];
      if (sides.every((s) => s > 0) || sides.every((s) => s < 0)) return true;
    }
    return false;
  };
  assert.ok(covers(307, 453) && covers(1451, 853) && covers(1551, 1703));
  assert.ok(!covers(1101, 853) && !covers(1101, 1703));
});

test('the sea goes on past the map and its coast runs on from both ends', () => {
  for (const [map, seed] of [
    [MapKind.Coast, 3],
    [MapKind.Peninsula, 7],
  ]) {
    const { river: sea, edges, outline } = realLand(map, seed);
    wetOnTheLeft(sea);
    // Where the map's edge is wet so is the ground just past it, and where it is dry that is dry.
    const inside = new River(outline, edges);
    const [x0, y0, x1, y1] = edges;
    let [wet, dry] = [0, 0];
    for (let t = 0.02; t < 1; t += 0.02) {
      const [x, y] = [x0 + (x1 - x0) * t, y0 + (y1 - y0) * t];
      for (const [p, q] of [
        [
          [x, y0 + 1],
          [x, y0 - 90],
        ],
        [
          [x, y1 - 1],
          [x, y1 + 90],
        ],
        [
          [x0 + 1, y],
          [x0 - 90, y],
        ],
        [
          [x1 - 1, y],
          [x1 + 90, y],
        ],
      ]) {
        const d = inside.distance(...p);
        if (Math.abs(d) < 200) continue;
        assert.equal(sea.distance(...q) < 0, d < 0, `${map}: ${q}`);
        if (d < 0) wet++;
        else dry++;
      }
    }
    assert.ok(wet > 20 && dry > 10, `${wet} wet, ${dry} dry`);
    const shores = sea.outline().map((bank) => Math.max(...sea.seaside(bank)));
    assert.ok(shores.includes(1), 'it has a seashore');
  }
  for (const bank of river.outline())
    assert.equal(Math.max(...river.seaside(bank)), 0, 'a river has none');
});

test('a bank that leaves the map runs on in one line, so its sand and shallows do too', () => {
  const lands = [
    [MapKind.HillyCoast, 205],
    [MapKind.Peninsula, 101],
    [MapKind.WideRiver, 101],
    [MapKind.Hills, 309],
    [MapKind.Delta, 7],
    [[30, 0, 45, 80, 75, 50, 15, 55], 205],
    [[15, 0, 0, 60, 70, 20, 90, 10], 205],
  ];
  for (const [map, seed] of lands) {
    const { river, edges } = realLand(map, seed);
    let crossings = 0;
    for (const bank of river.outline()) {
      const at = ([x, y]) =>
        Math.min(x - edges[0], y - edges[1], edges[2] - x, edges[3] - y).toFixed(1);
      const [start, end] = [bank[0], bank.at(-1)];
      const closed = start[0] === end[0] && start[1] === end[1];
      if (!closed)
        for (const p of [start, end]) assert.ok(at(p) < -100, `${map} ${seed} stops at ${p}`);
      for (let i = 1; i + 1 < bank.length; i++) {
        if (Math.abs(at(bank[i])) > 0.1) continue;
        crossings++;
        const [ax, ay] = [bank[i][0] - bank[i - 1][0], bank[i][1] - bank[i - 1][1]];
        const [bx, by] = [bank[i + 1][0] - bank[i][0], bank[i + 1][1] - bank[i][1]];
        const turn = Math.atan2(ax * by - ay * bx, ax * bx + ay * by);
        assert.ok(Math.abs(turn) < 0.6, `${map} ${seed} turns by ${turn} at ${bank[i]}`);
      }
    }
    assert.ok(crossings >= 2, `${map} ${seed} has ${crossings}`);
  }
});

test('the shallows keep their width round sharp capes and coves', () => {
  // A cape 240 m long and 100 m wide at its foot, and coves on both sides of it.
  const at = [0, 300, 600, 800, 950, 1000, 1050, 1200, 1400, 1700, 2000];
  const far = [500, 500, 620, 700, 640, 400, 640, 700, 620, 500, 500];
  const line = [];
  for (let k = 0; k + 1 < at.length; k++)
    for (let t = 0; t < 1; t += 0.05)
      line.push([at[k] + (at[k + 1] - at[k]) * t, far[k] + (far[k + 1] - far[k]) * t]);
  const sea = new River(
    new Float32Array(flat([[0, 0], [2000, 0], [2000, 500], ...line.reverse()])),
    EDGES,
    // The sea past the map, then its shore to either side.
    new Float32Array(
      [
        [-9000, -9000, 11000, -9000, 11000, 500, 2000, 500, 2000, 0, 0, 0, 0, 500, -9000, 500],
        [0, 500, -9000, 500],
        [2000, 500, 11000, 500],
      ].flatMap((line, i) => [i ? -2 : -1, line.length / 2, ...line]),
    ),
  );
  const water = riverMeshes(sea, -9)[2].geometry;
  const [position, color] = [water.getAttribute('position'), water.getAttribute('color')];
  const index = (i) => (water.index ? water.index.getX(i) : i);
  const deep = [0, 1, 2].map((k) => color.getComponent(index(0), k));
  const shaded = (x, y) => {
    for (let i = 0; i < (water.index ?? position).count; i += 3) {
      const v = [0, 1, 2].map((k) => index(i + k));
      if ([0, 1, 2].every((k) => color.getComponent(v[0], k) === deep[k])) continue;
      const [a, b, c] = v.map((n) => [position.getX(n), position.getZ(n)]);
      const side = (p, q) => (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]);
      const sides = [side(a, b), side(b, c), side(c, a)];
      if (sides.every((s) => s >= 0) || sides.every((s) => s <= 0)) return true;
    }
    return false;
  };
  let seen = 0;
  for (let x = 603; x < 1400; x += 20)
    for (let y = 203; y < 700; y += 20) {
      const d = sea.distance(x, y);
      if (d > -20 || d < -145) continue;
      seen++;
      assert.ok(shaded(x, y), `${x}, ${y} is ${-d} m from the shore`);
    }
  assert.ok(seen > 200);
});
