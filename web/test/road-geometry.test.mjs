import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import * as THREE from 'three';
import { initSync, Sim } from '../src/pkg/sim_wasm.js';
import { buildRoadGeometry } from '../src/road-geometry.ts';

initSync({ module: readFileSync(new URL('../src/pkg/sim_wasm_bg.wasm', import.meta.url)) });

function geometry(roads) {
  return buildRoadGeometry(new Float32Array(roads.flat())).toNonIndexed();
}

function covers(mesh, x, z) {
  const p = mesh.getAttribute('position');
  for (let i = 0; i < p.count; i += 3) {
    // A triangle without area would seem to cover every point in line with it.
    const area =
      (p.getX(i + 1) - p.getX(i)) * (p.getZ(i + 2) - p.getZ(i)) -
      (p.getZ(i + 1) - p.getZ(i)) * (p.getX(i + 2) - p.getX(i));
    if (Math.abs(area) < 1e-6) continue;
    const sides = [0, 1, 2].map((j) => {
      const a = i + j;
      const b = i + ((j + 1) % 3);
      return (p.getX(b) - p.getX(a)) * (z - p.getZ(a)) - (p.getZ(b) - p.getZ(a)) * (x - p.getX(a));
    });
    if (sides.every((s) => s <= 1e-5)) return true;
  }
  return false;
}

test('ribbons have eight-metre width in any direction and face up', () => {
  for (const [x, z] of [
    [100, 0],
    [0, 100],
    [60, 80],
    [-60, -80],
  ]) {
    const mesh = geometry([[0, 0, x, z, 10]]);
    const p = mesh.getAttribute('position');
    assert.equal(p.count, 6);
    for (let i = 0; i < p.count; i++) {
      assert.equal(p.getY(i), 0);
      assert.ok(Math.abs(Math.abs((x * p.getZ(i) - z * p.getX(i)) / 100) - 4) < 1e-5);
    }
    for (let i = 0; i < p.count; i += 3) {
      const crossY =
        (p.getZ(i + 1) - p.getZ(i)) * (p.getX(i + 2) - p.getX(i)) -
        (p.getX(i + 1) - p.getX(i)) * (p.getZ(i + 2) - p.getZ(i));
      assert.ok(crossY > 0);
    }
    assert.ok(covers(mesh, x / 2, z / 2));
    assert.ok(!covers(mesh, -x / 10, -z / 10));
    mesh.dispose();
  }
});

/** Roads of `[angle in degrees, class]` leaving the origin; every other one runs toward it. */
const star = (...arms) =>
  arms.map(([deg, cls], i) => {
    const a = (deg * Math.PI) / 180;
    const far = [Math.cos(a) * 100, Math.sin(a) * 100];
    return i % 2 ? [...far, 0, 0, cls] : [0, 0, ...far, cls];
  });

test('a bend gets a gap-free round pad, only at the shared endpoint', () => {
  const mesh = geometry(star([0, 0], [90, 0]));
  assert.equal(mesh.getAttribute('position').count, 2 * 6 + 48 * 3);
  for (let i = 0; i < 360; i++) {
    const angle = (i * Math.PI) / 180;
    assert.ok(covers(mesh, 3.99 * Math.cos(angle), 3.99 * Math.sin(angle)));
  }
  mesh.dispose();
});

test('the kerb runs straight past the far side of a T', () => {
  for (const side of [0, 1]) {
    const mesh = geometry(star([0, 1], [180, 1], [90, side]));
    for (let x = -12; x <= 12; x += 0.5) {
      assert.ok(covers(mesh, x, -5.99), `gap at ${x}`);
      assert.ok(!covers(mesh, x, -6.02), `bump at ${x}`);
    }
  }
});

test('kerbs round every corner of a junction, square, sharp or wide', () => {
  for (const arms of [
    [
      [0, 0],
      [180, 0],
      [90, 0],
      [270, 0],
    ],
    [
      [0, 1],
      [180, 1],
      [90, 0],
      [270, 7],
    ],
    [
      [0, 1],
      [180, 1],
      [35, 0],
    ],
    [
      [0, 1],
      [72, 0],
      [144, 1],
      [216, 0],
      [288, 7],
    ],
  ]) {
    const roads = star(...arms);
    for (const extra of [0, 2]) {
      const mesh = buildRoadGeometry(new Float32Array(roads.flat()), extra).toNonIndexed();
      const p = mesh.getAttribute('position');
      // Every triangle faces up: the outline never folds over itself.
      for (let i = 0; i < p.count; i += 3) {
        const area =
          (p.getZ(i + 1) - p.getZ(i)) * (p.getX(i + 2) - p.getX(i)) -
          (p.getX(i + 1) - p.getX(i)) * (p.getZ(i + 2) - p.getZ(i));
        assert.ok(area > -1e-4, `${JSON.stringify(arms)} folds`);
      }
    }
  }
  const square = geometry(star([0, 0], [180, 0], [90, 0], [270, 0]));
  assert.ok(covers(square, 4.4, 4.4), 'asphalt past where the kerbs would meet');
  // People wait 5 m from both centrelines, and dense buildings start 4.8 m from them.
  assert.ok(!covers(square, 4.8, 4.8), 'but not to where people stand');
});

test('the bigger road shows whole where a smaller one joins it', () => {
  const colors = [0, 1, 2, 3, 4, 5, 6, 7, 8].map((v) => new THREE.Color(v / 9, 0, 0));
  /** The class drawn last, so on top, at a point. */
  const top = (roads, x, z) => {
    const mesh = buildRoadGeometry(new Float32Array(roads.flat()), 0, colors).toNonIndexed();
    const [p, c] = [mesh.getAttribute('position'), mesh.getAttribute('color')];
    let cls = null;
    for (let i = 0; i < p.count; i += 3) {
      const one = new THREE.BufferGeometry();
      one.setAttribute(
        'position',
        new THREE.Float32BufferAttribute(p.array.slice(i * 3, i * 3 + 9), 3),
      );
      if (covers(one, x, z)) cls = Math.round(c.getX(i) * 9);
    }
    return cls;
  };
  for (const deg of [90, 50, 25])
    for (const order of [1, -1]) {
      const roads = star([0, 1], [180, 1], [deg, 0]).slice();
      if (order < 0) roads.reverse();
      for (let x = -40; x <= 40; x += 1.3)
        for (const z of [-5.8, 0.2, 5.8]) assert.equal(top(roads, x, z), 1, `${deg}° at ${x},${z}`);
    }
  // A main road that ends at a street stops at its kerb.
  const tee = star([0, 0], [180, 0], [90, 1]);
  for (let x = -12; x <= 12; x += 1.1)
    for (const z of [-3.8, 0.2, 3.8]) assert.equal(top(tee, x, z), 0);
  assert.equal(top(tee, 0, 12), 1);
});

test('a main road narrows into a street without a step', () => {
  const mesh = geometry(star([0, 1], [180, 0]));
  const edge = (x) => {
    let z = 0;
    while (z < 20 && covers(mesh, x, z + 0.05)) z += 0.05;
    return z;
  };
  let last = edge(-14);
  assert.ok(Math.abs(last - 4) < 0.1);
  for (let x = -13.5; x <= 2; x += 0.5) {
    const now = edge(x);
    assert.ok(now >= last - 1e-6 && now - last < 0.2, `step of ${now - last} m at ${x}`);
    last = now;
  }
  assert.ok(Math.abs(last - 6) < 0.1);
});

/** Builds through unsnapped `[x, y]` points; the guided end's length, 0 if refused. */
const build = (sim, xy, cls = 0) =>
  sim.build_draft(new Float32Array(xy.flatMap((v, i) => (i % 2 ? [v, 0] : [v]))), cls).length;

test('sampled roads preserve exact shared endpoints for asphalt pads', () => {
  for (const curved of [false, true]) {
    const sim = new Sim(1, 0, 0);
    assert.equal(build(sim, curved ? [-100, -100, -50, -20, 0.1, 0.1] : [-100, -100, 0.1, 0.1]), 2);
    const first = sim.road_segments();
    assert.equal(build(sim, [0.1, 0.1, 100, -100]), 2);
    const segments = sim.road_segments();
    assert.deepEqual(
      [...segments.slice(first.length - 3, first.length - 1)],
      [...segments.slice(first.length, first.length + 2)],
    );
    const mesh = buildRoadGeometry(segments).toNonIndexed();
    const n = segments.length / 5;
    assert.equal(mesh.getAttribute('position').count, n * 6 + (n - 2) * 6 + 48 * 3);
    assert.ok(covers(mesh, 0.1, 3.9), 'the shared junction has no shoulder gap');
    mesh.dispose();
    sim.free();
  }
});

test('a curve’s kerb is smooth and has no gaps, whichever way it bends', () => {
  for (const way of [1, -1]) {
    // A quarter circle of radius 30 in steps of 5 degrees; every other segment runs backwards.
    const at = (i) => [
      Math.sin((i * Math.PI) / 36) * 30,
      way * (1 - Math.cos((i * Math.PI) / 36)) * 30,
    ];
    const roads = Array.from({ length: 18 }, (_, i) =>
      i % 2 ? [...at(i + 1), ...at(i), 0] : [...at(i), ...at(i + 1), 0],
    );
    const mesh = geometry(roads);
    for (let deg = 1; deg < 90; deg += 0.5) {
      const a = (deg * Math.PI) / 180;
      const from = (r) => [Math.sin(a) * r, way * (30 - Math.cos(a) * r)];
      assert.ok(covers(mesh, ...from(33.9)) && covers(mesh, ...from(26.1)), `gap at ${deg}`);
      assert.ok(!covers(mesh, ...from(34.02)), `bump at ${deg}`);
      assert.ok(!covers(mesh, ...from(25.9)), `inner bump at ${deg}`);
    }
    mesh.dispose();
  }
});

test('a slight bend in a main road has asphalt out to where its edge lines meet', () => {
  const turn = (19 * Math.PI) / 180;
  const mesh = geometry([
    [-40, 0, 0, 0, 1],
    [0, 0, Math.cos(turn) * 40, Math.sin(turn) * 40, 1],
  ]);
  const point = 6 / Math.cos(turn / 2) - 0.01;
  assert.ok(covers(mesh, Math.sin(turn / 2) * point, -Math.cos(turn / 2) * point));
  mesh.dispose();
});

test('main roads are wider', () => {
  const main = geometry([[0, 0, 100, 0, 1]]);
  assert.ok(covers(main, 50, 5.9));
  assert.ok(!covers(main, 50, 6.1));
  const street = geometry([[0, 0, 100, 0, 0]]);
  assert.ok(!covers(street, 50, 4.1));
});

test('the sim rejects unknown road classes', () => {
  const sim = new Sim(1, 0, 0);
  assert.equal(build(sim, [0, 0, 100, 0], 9), 0);
  assert.equal(build(sim, [0, 0, 100, 0], 1), 2);
  assert.equal(sim.road_segments()[4], 1, 'snapshot carries the class');
  sim.free();
});

test('empty and zero-length roads produce no invalid triangles', () => {
  for (const roads of [[], [[5, 5, 5, 5, 10]]]) {
    assert.equal(geometry(roads).getAttribute('position').count, 0);
  }
});

test('replacement snapshots do not retain old pads', () => {
  const junction = geometry([
    [0, 0, 100, 0, 10],
    [0, 0, 0, 100, 10],
  ]);
  const replacement = geometry([[0, 0, 100, 0, 10]]);
  assert.ok(covers(junction, -2, -2));
  assert.ok(!covers(replacement, -2, -2));
});

test('sidewalk width and class colours', async () => {
  const { Color } = await import('three');
  const colors = [new Color(1, 0, 0), new Color(0, 1, 0), new Color(0, 0, 1)];
  const mesh = buildRoadGeometry(new Float32Array([0, 0, 100, 0, 1, 0, 0, 0, 100, 2]), 2, colors);
  const p = mesh.getAttribute('position');
  const c = mesh.getAttribute('color');
  assert.equal(c.count, p.count);
  assert.deepEqual(
    [p.count > 4 * 2, mesh.index.count > 6 * 2],
    [true, true],
    'four corners per ribbon, then the corner between them',
  );
  assert.equal(Math.max(...Array.from({ length: 4 }, (_, i) => Math.abs(p.getZ(i)))), 8);
  assert.equal(c.getY(0), 1, 'main road colour');
  // The corner takes the wider main road's colour.
  assert.equal(c.getY(p.count - 1), 1);
});

test('a crossing is paved for walkers unless two roads with cars meet there', () => {
  const colors = [0, 1, 2, 3, 4, 5, 6].map((v) => new THREE.Color(v / 6, 0, 0));
  const [walk, street] = [6, 0];
  const pad = (...classes) => {
    const ways = [
      [0, 0, 50, 0],
      [0, 0, -50, 0],
      [0, 0, 0, 50],
    ];
    const roads = classes.flatMap((cls, i) => [...ways[i], cls]);
    const g = buildRoadGeometry(new Float32Array(roads), 0, colors);
    const c = g.getAttribute('color');
    return Math.round(c.getX(c.count - 1) * 6);
  };
  assert.equal(pad(walk, walk, street), walk);
  assert.equal(pad(walk, street, street), street);
  assert.equal(pad(street, street, walk), street);
  assert.equal(pad(walk, walk), walk);
});

test('an alley is drawn under the road it joins, whichever was built first', () => {
  const main = [0, 0, 100, 0, 1];
  const alley = [0, 0, 100, 20, 2];
  for (const roads of [
    [main, alley],
    [alley, main],
  ]) {
    const mesh = buildRoadGeometry(new Float32Array(roads.flat()));
    const first = roads.indexOf(alley) * 4;
    const ribbon = [...mesh.index.array.slice(0, 6)];
    assert.ok(ribbon.every((v) => v >= first && v < first + 4));
  }
});
