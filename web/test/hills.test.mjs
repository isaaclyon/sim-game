import assert from 'node:assert/strict';
import test from 'node:test';
import { hillHeight, hillsGeometry } from '../src/scenery/hills.ts';
import { Land } from '../src/scenery/land.ts';
import { waterGeometry } from '../src/scenery/terrain.ts';

const EXTENT = [-3000, -3000, 9000, 9000];
const land = new Land(EXTENT);
const REACH = 40000;
const { geometry, groves } = hillsGeometry(land, REACH, 5000);
const position = geometry.getAttribute('position');

test('land reaches the full distance on every side and rises into hills', () => {
  geometry.computeBoundingBox();
  const { min, max } = geometry.boundingBox;
  assert.ok(min.x < EXTENT[0] - REACH && min.z < EXTENT[1] - REACH);
  assert.ok(max.x > EXTENT[2] + REACH && max.z > EXTENT[3] + REACH);
  assert.ok(max.y > 200 && max.y < 1500, `${max.y}`);
  assert.equal(min.y, 0);
});

test('hills meet the countryside level and never rise on it', () => {
  for (let t = -3000; t <= 9000; t += 250) {
    assert.equal(hillHeight(land, t, -3000), 0);
    assert.equal(hillHeight(land, 9000, t), 0);
    assert.ok(hillHeight(land, t, 9100) < 5);
  }
  assert.equal(hillHeight(land, 3000, 3000), 0);
});

test('no triangle rises over the river as it runs through the hills', () => {
  const index = geometry.getIndex();
  for (let i = 0; i < index.count; i += 3) {
    const [a, b, c] = [0, 1, 2].map((k) => {
      const v = index.getX(i + k);
      return [position.getX(v), position.getY(v), position.getZ(v)];
    });
    if (a[1] + b[1] + c[1] === 0) continue;
    const area = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
    const [from, to] = [Math.min(a[2], b[2], c[2]), Math.max(a[2], b[2], c[2])];
    for (let y = from; y <= to; y += 20)
      for (const x of [land.riverX(y) - 28, land.riverX(y) + 28]) {
        const u = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (y - a[2])) / area;
        const v = ((b[0] - a[0]) * (y - a[2]) - (x - a[0]) * (b[2] - a[2])) / area;
        if (u < 0 || v < 0 || u + v > 1) continue;
        const height = a[1] + u * (b[1] - a[1]) + v * (c[1] - a[1]);
        assert.ok(height < 1e-3, `${height} m over the river at ${y}`);
      }
  }
});

test('groves grow beyond the countryside, clear of water', () => {
  assert.ok(groves.length > 200, `${groves.length}`);
  for (const g of groves) {
    assert.ok(g.x < EXTENT[0] || g.x > EXTENT[2] || g.y < EXTENT[1] || g.y > EXTENT[3]);
    assert.ok(land.waterDistance(g.x, g.y) >= g.radius);
  }
});

test('the river runs on past the countryside without moving inside it', () => {
  const water = waterGeometry(land, 10000);
  water.computeBoundingBox();
  assert.ok(water.boundingBox.min.z <= -13000 && water.boundingBox.max.z >= 19000);
});
