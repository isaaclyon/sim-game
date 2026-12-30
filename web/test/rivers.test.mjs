import assert from 'node:assert/strict';
import test from 'node:test';
import { River } from '../src/scenery/river.ts';
import { riverMeshes } from '../src/scenery/river-bed.ts';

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

test('each arm runs on past its own side of the map', () => {
  const arms = river.beyond(20000);
  assert.equal(arms.length, 3);
  const starts = arms.map(([a, b]) => [(a[0][0] + b[0][0]) / 2, (a[0][1] + b[0][1]) / 2].join());
  assert.deepEqual(starts.sort(), ['0,450', '1550,2000', '650,2000']);
  for (const [low, high] of arms)
    for (const [k, p] of low.entries()) {
      const middle = [(p[0] + high[k][0]) / 2, (p[1] + high[k][1]) / 2];
      if (k > 0) assert.ok(river.distance(...middle) < -45);
    }
  // Side by side, they stay apart.
  assert.ok(river.distance(1100, 5000) > 0 && river.distance(1100, 2100) > 300);
  for (const bank of river.outline(1000)) {
    const [a, b] = bank;
    const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const left = [a[0] - ((b[1] - a[1]) / l) * 10, a[1] + ((b[0] - a[0]) / l) * 10];
    assert.ok(river.distance(...left) < 0, `${bank[0]}`);
  }
});

test('islands are left out of the water', () => {
  const [, opening] = riverMeshes(river, 500, -9);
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
  // The sea fills the bottom of the map, with an islet near its shore.
  const shore = [
    [0, 0],
    [2000, 0],
    [2000, 500],
    [1000, 700],
    [0, 500],
  ];
  const islet = [
    [900, 350],
    [900, 450],
    [1100, 450],
    [1100, 350],
  ];
  const sea = new River(new Float32Array([...flat(shore), ...flat(islet)]), EDGES);
  assert.equal(sea.seaAt(1000, 700), 1);
  assert.equal(sea.beyond(5000).length, 0, 'it is no river');
  assert.equal(sea.seasBeyond(5000).length, 1);
  for (const p of [
    [1000, -3000],
    [-4000, 0],
    [6000, -2000],
    [1000, -1],
  ])
    assert.ok(sea.distance(...p) < -100, `${p} is out at sea`);
  for (const p of [
    [-3000, 2500],
    [5000, 2500],
    [1000, 3000],
  ])
    assert.ok(sea.distance(...p) > 100, `${p} is land`);
  for (const bank of sea.outline(1000)) {
    const [a, b] = bank;
    const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const left = [a[0] - ((b[1] - a[1]) / l) * 10, a[1] + ((b[0] - a[0]) / l) * 10];
    assert.ok(sea.distance(...left) < 0, `${bank[0]}`);
    assert.ok(Math.min(...sea.seaside(bank)) > 0.5, 'all of it is seashore, behind the islet too');
  }
  for (const bank of river.outline(1000))
    assert.equal(Math.max(...river.seaside(bank)), 0, 'a river has none');
});

test('a peninsula widens into a mainland past the map', () => {
  // Land 1000 m wide leaves by the top; the sea has the other three sides.
  const [x0, y0, x1, y1] = EDGES;
  const [a, b] = [(x0 + x1) / 2 - 500, (x0 + x1) / 2 + 500];
  const shore = [
    [x0, y1],
    [x0, y0],
    [x1, y0],
    [x1, y1],
    [b, y1],
    [b, (y0 + y1) / 2],
    [a, (y0 + y1) / 2],
    [a, y1],
  ];
  const sea = new River(new Float32Array(flat(shore)), EDGES);
  const middle = (a + b) / 2;
  for (const side of [-1, 1]) {
    assert.ok(sea.distance(middle + side * 5000, y1 + 6000) > 300, 'mainland');
    assert.ok(sea.distance(middle + side * 5000, y1 + 200) < -100, 'sea beside the neck');
    assert.ok(sea.distance(middle + side * 5000, y0 - 3000) < -100, 'open sea');
  }
  // However far it is drawn, what is filled as sea is what is counted as sea.
  for (const reach of [800, 5000, 45000]) {
    const [ring] = sea.seasBeyond(reach);
    const holds = (x, y) =>
      ring.reduce((inside, [ax, ay], i) => {
        const [bx, by] = ring[(i + 1) % ring.length];
        return ay > y !== by > y && x < ax + ((y - ay) * (bx - ax)) / (by - ay) ? !inside : inside;
      }, false);
    for (const out of [100, 700, 4000, 30000])
      for (const across of [-40000, -9000, -700, 0, 700, 9000, 40000]) {
        if (out >= reach || Math.abs(across) >= reach) continue;
        const [x, y] = [middle + across, y1 + out];
        const d = sea.distance(x, y);
        if (Math.abs(d) > 30) assert.equal(holds(x, y), d < 0, `${reach}: ${across}, ${out}`);
      }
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
  );
  const water = riverMeshes(sea, 500, -9)[2].geometry;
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
