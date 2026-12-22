import assert from 'node:assert/strict';
import test from 'node:test';
import { movedPosts } from '../src/road-crossings.ts';
import { LAMPS, litLamps, POLE } from '../src/signal-layer.ts';

const bounds = (g) => {
  g.computeBoundingBox();
  return g.boundingBox;
};

test('each state lights the lamps drivers expect', () => {
  assert.deepEqual(litLamps(0), ['red']);
  assert.deepEqual(litLamps(1), ['green']);
  assert.deepEqual(litLamps(2), ['green', 'arrow']);
  assert.deepEqual(litLamps(7), ['red'], 'an unknown state shows red');
});

test('the post stands on the sidewalk and nothing hangs over the lanes', () => {
  const pole = bounds(POLE());
  assert.equal(pole.min.y, 0);
  assert.ok(pole.max.y > 3.5 && pole.max.y < 5, 'about as tall as a van and a half');
  // The sim's point is 6 m right of the centreline, the edge of a main road's asphalt.
  const red = bounds(LAMPS.red.geometry());
  assert.ok(pole.min.z > -2, 'on the sidewalk');
  assert.ok(pole.max.z < 1, 'over the gutter at most');
  assert.ok(red.max.x < 0, 'lamps face oncoming cars, which come from -x');
  const order = ['red', 'amber', 'green'].map((k) => bounds(LAMPS[k].geometry()).min.y);
  assert.ok(order[0] > order[1] && order[1] > order[2], 'red on top, green at the bottom');
  const arrow = bounds(LAMPS.arrow.geometry());
  assert.ok(arrow.min.z > red.max.z, 'the turn arrow is on the driver’s left');
});

test('a post moves off the asphalt only where a road joins at a sharp angle', () => {
  const star = (...angles) =>
    new Float32Array(
      angles.flatMap((deg, i) => {
        const a = (deg * Math.PI) / 180;
        return [0, 0, Math.cos(a) * 100, Math.sin(a) * 100, i < 2 ? 1 : 0];
      }),
    );
  assert.equal(movedPosts(star(0, 180, 90, 270), 6).length, 0);
  const moved = movedPosts(star(0, 180, 35, 215), 6);
  // Westbound on the main road: the street joins at its right, from 15 m out.
  const [x, y, nx, ny] = moved.find(([mx, my]) => Math.hypot(mx - 8, my - 6) < 0.01);
  assert.ok(nx > 15 && Math.abs(ny - y) < 1e-9 && nx > x);
});
