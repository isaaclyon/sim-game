import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { CLIMATE_SHARE, climateDesign } from '../src/building-kit/climate.ts';
import { buildBuildingGeometry } from '../src/building-kit/index.ts';
import { archetype } from '../src/building-kit/kit.ts';
import { BuildingLayer } from '../src/building-kit/layer.ts';
import { TEMPERATE } from '../src/protocol-land.ts';
import { regionOf } from '../src/scenery/biome.ts';

const REGIONS = ['alpine', 'desert'];
const rect = (x, z, w, d) => [
  [x, z],
  [x + w, z],
  [x + w, z + d],
  [x, z + d],
];
const ell = (x, z, s) =>
  [
    [0, 0],
    [2, 0],
    [2, 1],
    [1, 1],
    [1, 2],
    [0, 2],
  ].map(([a, b]) => [x + a * s, z + b * s]);
const record = (b) => [
  b.zone,
  b.height,
  0,
  b.front ?? 0,
  b.era ?? 1,
  b.ring.length,
  ...b.ring.flat(),
];
const draw = (b, options) =>
  buildBuildingGeometry(new Float32Array(record(b)), undefined, { region: b.region, ...options });
/** Uses that have designs of a climate, each with an ordinary size and height. */
const USES = [
  { zone: 1, era: 0, height: 3, w: 11, d: 10 },
  { zone: 1, era: 0, height: 6, w: 11, d: 10 },
  { zone: 1, era: 1, height: 3, w: 12, d: 11 },
  { zone: 1, era: 1, height: 6, w: 12, d: 11 },
  { zone: 2, era: 1, height: 15, w: 22, d: 18 },
  { zone: 3, era: 0, height: 4, w: 14, d: 12 },
  { zone: 3, era: 1, height: 8, w: 14, d: 12 },
  { zone: 11, era: 1, height: 9.7, w: 5.6, d: 12 },
];
const at = (use, k, region) => ({
  ...use,
  front: 0,
  region,
  ring: rect((k % 25) * 40, Math.floor(k / 25) * 40, use.w, use.d),
});

test('which buildings a climate brings: snow, cacti or none', () => {
  const climate = (warmth, lushness) => ({ ...TEMPERATE, warmth, lushness });
  assert.equal(regionOf(TEMPERATE), 'temperate');
  assert.equal(regionOf(climate(12, 60)), 'alpine');
  assert.equal(regionOf(climate(90, 8)), 'desert');
  assert.equal(regionOf(climate(90, 80)), 'temperate', 'a warm, lush map is no desert');
});

test('a temperate map draws every building as if climates had no designs', () => {
  for (const use of USES)
    for (let k = 0; k < 60; k++) {
      const plain = at(use, k);
      const temperate = { ...plain, region: 'temperate' };
      assert.equal(climateDesign(temperate), null);
      assert.equal(archetype(temperate), archetype(plain));
      if (k > 5) continue;
      const [a, b] = [draw(plain), draw(temperate)].map((g) => g.getAttribute('position').array);
      assert.deepEqual(a, b);
    }
});

for (const region of REGIONS)
  test(`${region} designs share the streets with the ordinary ones`, () => {
    for (const use of USES) {
      const own = new Set();
      let [local, total] = [0, 0];
      for (let k = 0; k < 500; k++) {
        const b = at(use, k, region);
        total++;
        const name = archetype(b);
        assert.equal(archetype({ ...b, ring: b.ring.map((p) => [...p]) }), name, 'stable');
        if (climateDesign(b)) {
          local++;
          own.add(name);
        } else
          assert.equal(name, archetype({ ...b, region: 'temperate' }), 'others stay as they are');
      }
      const share = local / total;
      assert.ok(Math.abs(share - CLIMATE_SHARE) < 0.12, `zone ${use.zone}: ${share}`);
      assert.ok(own.size >= (use.zone === 1 ? 5 : 2), `zone ${use.zone}: ${[...own]}`);
    }
  });

test('towers, stores, industry, shops with flats and offices are the same everywhere', () => {
  for (const [zone, height] of [
    [2, 40],
    [4, 9],
    [5, 9],
    [6, 14],
    [9, 16],
    [10, 30],
  ])
    for (const region of REGIONS)
      for (let k = 0; k < 40; k++)
        assert.equal(climateDesign(at({ zone, height, w: 20, d: 18 }, k, region)), null);
});

test('every climate design is sound on wide, narrow, tiny and concave lots', () => {
  const shapes = [
    (x, z) => rect(x, z, 22, 14),
    (x, z) => rect(x, z, 5, 14),
    (x, z) => rect(x, z, 3, 3),
    (x, z) => ell(x, z, 7),
    (x, z) => [
      [x, z],
      [x + 13, z + 1],
      [x + 9, z + 11],
      [x - 2, z + 8],
    ],
  ];
  for (const region of REGIONS)
    for (const use of USES)
      for (const [s, shape] of shapes.entries())
        for (let k = 0; k < 50; k++) {
          const b = {
            ...use,
            region,
            front: k % 4,
            ring: shape((k % 7) * 53, Math.floor(k / 7) * 53),
          };
          if (!climateDesign(b)) continue;
          const name = `${region} ${archetype(b)} shape ${s}`;
          const g = draw(b);
          const p = g.getAttribute('position').array;
          assert.ok(p.length > 0 && p.every(Number.isFinite), `${name}: finite`);
          const n = g.getAttribute('normal').array;
          assert.ok(n.every(Number.isFinite), `${name}: normals`);
          g.computeBoundingBox();
          const { min, max } = g.boundingBox;
          const [xs, zs] = [0, 1].map((i) => b.ring.map((q) => q[i]));
          const over = Math.max(
            Math.min(...xs) - min.x,
            max.x - Math.max(...xs),
            Math.min(...zs) - min.z,
            max.z - Math.max(...zs),
          );
          assert.ok(over < 2.05, `${name}: stays by its walls, not ${over} m out`);
          assert.ok(min.y > -0.01 && max.y < b.height + 9, `${name}: ${min.y} to ${max.y} high`);
          const tris = (o) => {
            const d = draw(b, o);
            return (d.index?.count ?? d.getAttribute('position').count) / 3;
          };
          assert.ok(tris() < 3500, `${name}: ${tris()} triangles`);
          assert.ok(tris({ far: true }) <= tris(), `${name}: no more from afar`);
        }
});

test('a new climate redraws standing tiles, and picking sees what is drawn', () => {
  const layer = new BuildingLayer(new THREE.MeshBasicMaterial());
  const houses = Array.from({ length: 6 }, (_, k) => ({
    ...USES[3],
    ring: rect(10 + k * 35, 10, 12, 11),
  }));
  const data = new Float32Array(houses.flatMap(record));
  const ids = new Uint32Array(houses.map((_, k) => k));
  const shape = () => {
    const g = layer.group.children[0].geometry;
    g.computeBoundingBox();
    return `${g.index?.count} ${JSON.stringify(g.boundingBox)}`;
  };
  const seen = {};
  for (const region of ['temperate', 'alpine', 'desert', 'temperate']) {
    layer.region = region;
    layer.update(data, ids);
    if (seen[region]) assert.equal(shape(), seen[region], 'and back');
    seen[region] = shape();
    const same = layer.group.children[0].geometry;
    layer.update(data, ids);
    assert.equal(layer.group.children[0].geometry, same, 'nothing changed, nothing rebuilt');
    // Down through the roof of each house, wherever its design puts it.
    layer.group.updateMatrixWorld(true);
    for (const [k, b] of houses.entries()) {
      const from = layer.group.localToWorld(new THREE.Vector3(b.ring[0][0] + 5, 60, 15));
      const to = layer.group.localToWorld(new THREE.Vector3(b.ring[0][0] + 5, 0, 15));
      assert.equal(layer.pick(new THREE.Raycaster(from, to.sub(from).normalize())), k);
    }
  }
  assert.equal(new Set(Object.values(seen)).size, 3, 'three climates, three streets');
});
