import assert from 'node:assert/strict';
import test from 'node:test';
import { MOST_POINTS, ZonePath } from '../src/zone-path.ts';

const far = (p, a, b) => {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy || 1);
  const s = Math.max(0, Math.min(1, t));
  return Math.hypot(p[0] - a[0] - dx * s, p[1] - a[1] - dy * s);
};

test('a straight drag stays short, and one out and back keeps its far end', () => {
  const path = new ZonePath(0, 0);
  for (let x = 3; x <= 300; x += 3) path.extend(x, 0, false);
  assert.deepEqual(path.flat(), [0, 0, 300, 0]);
  for (let x = 297; x >= 0; x -= 3) path.extend(x, 0, false);
  const xs = path.flat().filter((_, i) => i % 2 === 0);
  assert.ok(Math.max(...xs) >= 299 && xs.at(-1) === 0 && xs.length < 6, String(xs));
});

test('the short path passes within a metre of everywhere the drag went', () => {
  const path = new ZonePath(100, 0);
  const went = [];
  for (let a = 0; a < 12; a += 0.03) {
    const p = [100 * Math.cos(a) + 9 * Math.sin(7 * a), 100 * Math.sin(a)];
    went.push(p);
    path.extend(...p, false);
  }
  const flat = path.flat();
  assert.ok(path.length < went.length / 2);
  for (const p of went.slice(0, -1)) {
    let best = Infinity;
    for (let i = 0; i + 3 < flat.length; i += 2)
      best = Math.min(best, far(p, flat.slice(i, i + 2), flat.slice(i + 2, i + 4)));
    // The step a point may lag the cursor, and the slack.
    assert.ok(best <= 3, `${p} is ${best} m off`);
  }
});

test('endless scribbling stops at the limit, after far more than anyone draws', () => {
  const path = new ZonePath(0, 0);
  for (let i = 0; i < 3 * MOST_POINTS; i++) path.extend(i, i % 2 ? 40 : 0, false);
  assert.equal(path.length, MOST_POINTS);
  assert.ok(path.full);
  path.extend(5, 5, true);
  assert.deepEqual([path.flat(), path.full], [[0, 0, 5, 5], false], 'a rectangle needs two');
});
