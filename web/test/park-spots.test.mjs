import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Pose, SHADES, settle, spotsOf } from '../src/park-spots.ts';
import { ParkKind } from '../src/protocol.ts';

/** `ParkKind::capacity` in the sim. */
const ROOM = { Pocket: 12, Park: 96, Plaza: 64, Playground: 24, Beach: 120 };
const crowd = (n, from = 0) =>
  Array.from({ length: n }, (_, i) => ({ id: from + i * 7, child: i % 5 === 0 }));

test('every public space has a place for all it holds, inside its site', () => {
  const half = [7, 22, 14, 9, 16];
  for (const [name, room] of Object.entries(ROOM)) {
    const { spots, seats } = spotsOf(ParkKind[name]);
    assert.equal(spots.length, room, name);
    assert.ok(seats > 0 && seats < room, name);
    for (const { x, z } of spots)
      assert.ok(Math.max(Math.abs(x), Math.abs(z)) < half[ParkKind[name]]);
  }
});

test('nobody stands in a parasol or sits on the boards', () => {
  const { spots, seats } = spotsOf(ParkKind.Beach);
  for (const { x, z, pose } of spots.slice(seats)) {
    assert.notEqual(pose, Pose.Lie);
    assert.ok(Math.abs(x) > 1.8 || z < 0.8);
    for (const s of SHADES) assert.ok(Math.hypot(x - s.x, z - s.z) > 1);
  }
});

test('people have places of their own, and keep them as others come and go', () => {
  const plan = spotsOf(ParkKind.Beach);
  const first = settle(crowd(60), plan, new Map());
  assert.equal(first.size, 60);
  assert.equal(new Set(first.values()).size, 60);
  const later = settle([...crowd(40, 1001), ...crowd(60).slice(20)], plan, first);
  assert.equal(new Set(later.values()).size, 80);
  for (const { id } of crowd(60).slice(20)) assert.equal(later.get(id), first.get(id));
  assert.equal(settle(crowd(200), plan, new Map()).size, 120, 'the rest are not drawn');
});
