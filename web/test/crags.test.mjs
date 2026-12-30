import assert from 'node:assert/strict';
import test from 'node:test';
import { MapKind } from '../src/protocol-land.ts';
import { biomeOf } from '../src/scenery/biome.ts';
import { Crags } from '../src/scenery/crags.ts';
import { Land } from '../src/scenery/land.ts';
import { realLand } from '../tests/real-land.mjs';

const TAILS = new Float32Array([3, 100, 100, 100, 600, 100, 1100]);
const none = new Float32Array();
const corners = (g) => {
  const p = g.getAttribute('position');
  return Array.from({ length: p.count }, (_, i) => [p.getX(i), p.getY(i), p.getZ(i)]);
};

test('cliffs and boulders stand on rocky shores, by the water', () => {
  const { river, bounds } = realLand(MapKind.HillyCoast, 12);
  const crags = new Crags(new Land(bounds, river), none);
  const rock = river.outline().flatMap((bank) => bank.filter((p) => river.rock(p) > 0.3));
  const drawn = corners(crags.geometry(() => true));
  assert.ok(drawn.length > 1000 && drawn.length < 60000, `${drawn.length}`);
  for (const [x, , y] of drawn) {
    assert.ok(Math.abs(river.distance(x, y)) < 75, `${x}, ${y}`);
    assert.ok(
      rock.some(([a, b]) => Math.hypot(a - x, b - y) < 90),
      `${x}, ${y} is on sand`,
    );
  }
});

test('they make room for the town, and are made again only when it has changed', () => {
  const { river, bounds } = realLand(MapKind.HillyCoast, 12);
  const crags = new Crags(new Land(bounds, river), none);
  const [x0, x1] = [1500, 3000];
  const open = (x, _y, margin) => x < x0 - margin || x > x1 + margin;
  const drawn = corners(crags.geometry(open));
  assert.ok(drawn.length > 300);
  // Where a cliff ends its last triangles go into the ground on the way to the next place.
  for (const [x, y] of drawn) assert.ok(x < x0 || x > x1 || y < 0.1, `${x}`);
  assert.equal(crags.geometry(open), null);
  assert.equal(crags.geometry(() => false)?.getAttribute('position').count, 0);
});

test('only a desert hides its road behind rocks', () => {
  const at = (biome) => new Crags(new Land([0, 0, 1000, 1000], null, biome), TAILS);
  const desert = at(biomeOf({ warmth: 92, lushness: 8, forest: 5 })).geometry(() => true);
  assert.ok(corners(desert).length > 100);
  assert.equal(
    at(biomeOf()).geometry(() => true),
    null,
  );
});
