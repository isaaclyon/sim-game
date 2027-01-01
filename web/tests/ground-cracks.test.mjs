// Steep ground is drawn with smaller triangles than the rest. Where the two meet, both must use the
// same points: heights are looked up per point, so a point on one side only would open a crack.
import assert from 'node:assert/strict';
import test from 'node:test';
import { biomeOf } from '../src/scenery/biome.ts';
import { Land } from '../src/scenery/land.ts';
import { groundChunks } from '../src/scenery/terrain.ts';
import { realLand } from './real-land.mjs';

const CELL = 28;

/** The ground's triangles as the shader puts them together, three `[x, y]` each. */
function triangles(geometry) {
  const [ab, cd, corner] = ['ab', 'cd', 'position'].map((name) => geometry.getAttribute(name));
  const out = [];
  for (let n = 0; n < geometry.instanceCount; n++) {
    const four = [
      [ab.getX(n), ab.getY(n)],
      [ab.getZ(n), ab.getW(n)],
      [cd.getX(n), cd.getY(n)],
      [cd.getZ(n), cd.getW(n)],
    ];
    for (let i = 0; i < 6; i += 3) out.push([0, 1, 2].map((k) => four[corner.getX(i + k)]));
  }
  return out;
}

const LANDS = [
  ['the first cracked map', [40, 94, 100, 100, 0, 80, 20, 100], 22770076],
  ['the second', [60, 50, 80, 90, 45, 70, 60, 30], 101],
  ['alpine', [30, 0, 45, 80, 75, 50, 15, 55], 205],
  ['desert', [15, 0, 0, 60, 70, 20, 90, 10], 205],
  ['hilly coast', 9, 205],
];

for (const [name, map, seed] of LANDS)
  test(`no edge of the ground on ${name} is whole on one side and halved on the other`, () => {
    const { edges, river } = realLand(map, seed);
    const extent = [edges[0] - 1700, edges[1] - 1700, edges[2] + 1700, edges[3] + 1700];
    const land = new Land(extent, river, biomeOf());
    const patches = [...groundChunks(land, CELL)]
      .reverse()
      .map((p) => p.build())
      .filter(Boolean);
    assert.ok(patches.length > 1);
    const all = patches.flatMap((patch) => {
      const trianglesHere = triangles(patch);
      const { center, radius } = patch.boundingSphere;
      for (const triangle of trianglesHere)
        for (const [x, y] of triangle) assert.ok(Math.hypot(x - center.x, y - center.z) <= radius);
      return trianglesHere;
    });
    const ids = new Map();
    const id = ([x, y]) => {
      const key = `${x},${y}`;
      if (!ids.has(key)) ids.set(key, ids.size);
      return ids.get(key);
    };
    // Each edge is used once each way, by the triangles on its two sides.
    const used = new Map();
    let [area, small] = [0, 0];
    for (const [a, b, c] of all) {
      const twice = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
      if (twice === 0) continue; // The spare half of a pair.
      area += Math.abs(twice) / 2;
      if (Math.abs(twice) < (CELL * CELL) / 2) small++;
      for (const [p, q] of [
        [a, b],
        [b, c],
        [c, a],
      ]) {
        const key = `${id(p)}>${id(q)}`;
        assert.ok(!used.has(key), `the edge ${p} to ${q} is used twice one way`);
        used.set(key, [p, q]);
      }
    }
    assert.ok(small > 100, 'some of it is steep');
    // Only the rim of the ground, and of the open water left out of it, has nothing beyond.
    const [x0, y0, x1, y1] = [Math.floor, Math.floor, Math.ceil, Math.ceil].map(
      (round, i) => round(extent[i] / CELL) * CELL,
    );
    let rim = 0;
    for (const [key, [p, q]] of used) {
      if (used.has(key.split('>').reverse().join('>'))) continue;
      const on = (at) => at[0] <= x0 || at[0] >= x1 || at[1] <= y0 || at[1] >= y1;
      if (on(p) && on(q)) {
        rim++;
        continue;
      }
      const middle = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
      assert.ok(land.waterDistance(...middle) < 0, `a crack from ${p} to ${q}`);
    }
    assert.ok(rim > 0 && area > 1e6);
  });
