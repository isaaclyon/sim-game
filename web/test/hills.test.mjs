import assert from 'node:assert/strict';
import test from 'node:test';
import { MapKind } from '../src/protocol-land.ts';
import { liftAt, setRelief, wildLift } from '../src/relief.ts';
import { biomeOf } from '../src/scenery/biome.ts';
import { hillHeight, hillsGeometry } from '../src/scenery/hills.ts';
import { Land } from '../src/scenery/land.ts';
import { snowAt } from '../src/scenery/terrain.ts';
import { realLand } from '../tests/real-land.mjs';

const REACH = 48000;
/** A map of the sim's with the countryside the page lays out round it. */
function scene(map, seed, climate) {
  const { river, bounds } = realLand(map, seed);
  const [x0, y0, x1, y1] = bounds;
  const out = (x1 - x0) * 0.2;
  const land = new Land([x0 - out, y0 - out, x1 + out, y1 + out], river, biomeOf(climate));
  return { land, river, ...hillsGeometry(land, REACH, 4000) };
}
/** Calls `each` with the three corners of every triangle. */
function triangles(geometry, each) {
  const [position, index] = [geometry.getAttribute('position'), geometry.getIndex()];
  for (let i = 0; i < index.count; i += 3)
    each(
      ...[0, 1, 2].map((k) => {
        const v = index.getX(i + k);
        return [position.getX(v), position.getY(v), position.getZ(v)];
      }),
    );
}
/** The height of a triangle at a point, or null beside it. */
function over(a, b, c, x, y) {
  const area = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
  const u = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (y - a[2])) / area;
  const v = ((b[0] - a[0]) * (y - a[2]) - (x - a[0]) * (b[2] - a[2])) / area;
  return u < 0 || v < 0 || u + v > 1 ? null : a[1] + u * (b[1] - a[1]) + v * (c[1] - a[1]);
}

test('land runs on past the countryside, clear of its water, and rises into mountains', () => {
  const alpine = { warmth: 12, lushness: 70, forest: 85 };
  const { land, river, geometry, groves } = scene([35, 0, 60, 90, 70, 85, 12, 70], 3, alpine);
  const [x0, y0, x1, y1] = land.extent;
  geometry.computeBoundingBox();
  const { min, max } = geometry.boundingBox;
  // The fog is solid from 24 km on.
  const fog = 30000;
  assert.ok(min.x < x0 - fog && min.z < y0 - fog && max.x > x1 + fog && max.z > y1 + fog);
  assert.ok(max.y > 400 && max.y < 2500, `${max.y}`);

  // A river's middle, as far as its bed can be told from its banks, has water over it.
  const middles = river.outline().flatMap((bank) => bank.filter((_, i) => i % 20 === 0));
  const wet = middles.filter(([x, y]) => land.outside(x, y) > 0 && land.outside(x, y) < 9000);
  assert.ok(wet.length > 10, `${wet.length}`);
  let under = 0;
  triangles(geometry, (a, b, c) => {
    const xs = [a[0], b[0], c[0]];
    const ys = [a[2], b[2], c[2]];
    const box = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    for (const [x, y] of wet) {
      if (x < box[0] || x > box[1] || y < box[2] || y > box[3]) continue;
      const height = over(a, b, c, x, y);
      if (height === null) continue;
      under++;
      assert.ok(height < 4, `${height} m over a bank at ${x}, ${y}`);
    }
    // Under the countryside the first ring never sticks out.
    const [x, y] = [(xs[0] + xs[1] + xs[2]) / 3, (ys[0] + ys[1] + ys[2]) / 3];
    if (land.outside(x, y) < -20)
      assert.ok((a[1] + b[1] + c[1]) / 3 < Math.max(liftAt(x, y), 0) + 0.5, `${x}, ${y}`);
  });
  assert.ok(under > 10, `${under}`);

  assert.ok(groves.length > 1000 && groves.length < 60000, `${groves.length}`);
  for (const g of groves) {
    assert.ok(land.clumped(g.x, g.y) >= 0 && land.waterDistance(g.x, g.y) >= g.radius);
    assert.ok(snowAt(land.biome, g.height, [g.x, g.y], land.outside(g.x, g.y)) < 0.5);
  }
});

test('a flat map lies in a plain, with what the sim made round it far off', () => {
  const { land, river, geometry } = scene(MapKind.Flat, 3);
  assert.equal(river, null);
  assert.equal(land.waterDistance(0, 0), Infinity);
  const [x0, y0, x1, y1] = land.extent;
  for (let t = 0; t <= 1; t += 0.1)
    for (const [x, y] of [
      [x0 + (x1 - x0) * t, y0],
      [x1, y0 + (y1 - y0) * t],
    ])
      assert.ok(Math.abs(hillHeight(land, x, y)) < 0.01, `${x}, ${y}`);
  geometry.computeBoundingBox();
  assert.ok(geometry.boundingBox.max.y > 100);
  assert.equal(liftAt(0, 0), 0);
  assert.equal(wildLift(0, 0), 0);
});

test('trees and clumps share one ragged border', () => {
  setRelief(new Int16Array(), []);
  const land = new Land([0, 0, 13600, 13600]);
  const depth = [];
  for (let t = 3000; t < 10600; t += 200) {
    let x = 0;
    while (land.clumped(x, t) >= 0) x += 10;
    depth.push(x);
  }
  assert.ok(Math.min(...depth) > 100, 'inside the countryside');
  assert.ok(Math.max(...depth) - Math.min(...depth) > 300, 'and nowhere near straight');
});
