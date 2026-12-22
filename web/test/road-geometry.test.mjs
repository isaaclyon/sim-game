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

test('bends, T-junctions and crossings get a gap-free pad only at the shared endpoint', () => {
  for (const ends of [
    [
      [100, 0],
      [0, 100],
    ],
    [
      [60, 80],
      [80, 60],
    ],
    [
      [100, 0],
      [-100, 0],
      [0, 100],
    ],
    [
      [100, 0],
      [-100, 0],
      [0, 100],
      [0, -100],
    ],
  ]) {
    // Alternate endpoint order, as the sim may emit a join at either end of a road.
    const mesh = geometry(ends.map(([x, z], i) => (i % 2 ? [x, z, 0, 0, 10] : [0, 0, x, z, 10])));
    // Two roads meeting at a corner get a rounder pad: it is the visible outside of the bend.
    const sides = ends.length === 2 ? 48 : 12;
    assert.equal(mesh.getAttribute('position').count, ends.length * 6 + sides * 3);
    for (let i = 0; i < 360; i++) {
      const angle = (i * Math.PI) / 180;
      assert.ok(covers(mesh, 3.99 * Math.cos(angle), 3.99 * Math.sin(angle)));
    }
    mesh.dispose();
  }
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

test('main roads are wider, and junction pads fit the widest road', () => {
  const main = geometry([[0, 0, 100, 0, 1]]);
  assert.ok(covers(main, 50, 5.9));
  assert.ok(!covers(main, 50, 6.1));
  const street = geometry([[0, 0, 100, 0, 0]]);
  assert.ok(!covers(street, 50, 4.1));
  const junction = geometry([
    [0, 0, 100, 0, 1],
    [0, 0, 0, 100, 0],
  ]);
  for (let i = 0; i < 360; i++) {
    const angle = (i * Math.PI) / 180;
    assert.ok(covers(junction, 5.99 * Math.cos(angle), 5.99 * Math.sin(angle)));
  }
});

test('the sim rejects unknown road classes', () => {
  const sim = new Sim(1, 0, 0);
  assert.equal(build(sim, [0, 0, 100, 0], 8), 0);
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
    [p.count, mesh.index.count],
    [4 * 2 + 49, 6 * 2 + 48 * 3],
    'four corners per ribbon, one fan per pad',
  );
  assert.equal(Math.max(...Array.from({ length: 4 }, (_, i) => Math.abs(p.getZ(i)))), 8);
  assert.equal(c.getY(0), 1, 'main road colour');
  // The junction pad takes the wider main road's colour.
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
