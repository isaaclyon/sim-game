import assert from 'node:assert/strict';
import { test } from 'node:test';
import { River } from '../src/scenery/river.ts';
import { WATER_Y } from '../src/scenery/river-bed.ts';
import { Streams } from '../src/scenery/streams.ts';

// A river along the south of the map, its shore at y = 100, and a stream down to it from the north.
const EDGES = [0, 0, 1000, 1000];
const river = new River(new Float32Array([4, 1000, 100, 0, 100, 0, 0, 1000, 0]), EDGES);
const points = [];
for (let y = 600; y >= 40; y -= 40) points.push(500, y, 2);
const streams = new Streams(new Float32Array([points.length / 3, ...points]));
const all = () => 1;

/** `[x, height, y]` per corner. */
function corners(geometry) {
  const p = geometry.getAttribute('position');
  return Array.from({ length: p.count }, (_, i) => [p.getX(i), p.getY(i), p.getZ(i)]);
}

test('a stream crosses the sand and runs down the bank into the water, wider there', () => {
  const { water, mouths, culverts } = streams.geometry(() => true, all, river, 0);
  assert.ok(corners(water).some(([, , y]) => y <= 100));
  const foot = corners(mouths).filter(([, height]) => height === WATER_Y);
  assert.ok(foot.length > 0);
  // The water lies six metres in from the edge of the bank.
  assert.ok(foot.every(([, , y]) => y < 94.5 && y > 88));
  const xs = foot.map(([x]) => x);
  assert.ok(Math.max(...xs) - Math.min(...xs) > 6);
  assert.equal(corners(culverts).length, 0);
});

test('a stream goes into a culvert just where a road or a lot begins, and comes out beyond', () => {
  const road = (_, y) => y < 330 || y > 347;
  const { water, culverts } = streams.geometry(road, all, river, 0);
  assert.ok(corners(water).every(([, , y]) => y <= 330.1 || y >= 346.9));
  const walls = corners(culverts).map(([, , y]) => y);
  assert.ok(walls.some((y) => Math.abs(y - 330) < 1) && walls.some((y) => Math.abs(y - 347) < 1));
  assert.ok(walls.every((y) => Math.abs(y - 330) < 2 || Math.abs(y - 347) < 2));
});

test('no wall stands where a stream only fades from sight', () => {
  const fade = (_, y) => Math.min(Math.max((y - 300) / 100, 0), 1);
  const { culverts } = streams.geometry((_, y) => y > 300, fade, river, 0);
  assert.equal(corners(culverts).length, 0);
});
