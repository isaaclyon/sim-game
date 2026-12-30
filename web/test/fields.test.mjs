import assert from 'node:assert/strict';
import test from 'node:test';
import { liftAt, setRelief } from '../src/relief.ts';
import { biomeOf } from '../src/scenery/biome.ts';
import { fieldIndex, samples } from '../src/scenery/fields.ts';
import { Land } from '../src/scenery/land.ts';

const EXTENT = [-3000, -3000, 9000, 9000];

test('fields lie in farms, off water and woods, and never over each other', () => {
  const land = new Land(EXTENT);
  assert.ok(land.fields.length > 200, `${land.fields.length}`);
  const middle = ({ corners: [a, , c] }) => [(a[0] + c[0]) / 2, (a[1] + c[1]) / 2];
  for (const f of land.fields) {
    for (const [x, y] of samples(f)) assert.ok(land.waterDistance(x, y) > 30 && !land.woods(x, y));
    const [x, y] = middle(f);
    assert.ok(land.inField(x, y));
    const near = land.fields.filter((g) => {
      const [u, v] = middle(g);
      return Math.hypot(u - x, v - y) < 420;
    });
    assert.ok(near.length >= 3, 'no field lies alone');
    for (const g of near) if (g !== f) assert.ok(!fieldIndex([g])(x, y), 'fields overlap');
  }
});

test('nobody farms a hillside or the snow', () => {
  // Level to x = 3000, then a hillside of 1 in 5, then a plateau 200 m up.
  const [cols, cell] = [121, 100];
  const height = (x) => Math.min(Math.max(x - 3000, 0) / 5, 200);
  const cm = new Int16Array(cols * cols);
  for (let k = 0; k < cm.length; k++) cm[k] = height(EXTENT[0] + (k % cols) * cell) * 100;
  setRelief(cm, EXTENT);
  const mild = new Land(EXTENT);
  const cold = new Land(EXTENT, null, biomeOf({ warmth: 20, lushness: 60, forest: 45 }));
  const on = (land, from, to) =>
    land.fields.filter((f) => samples(f).some(([x]) => x > from && x < to)).length;
  assert.equal(on(mild, 3050, 3950), 0);
  assert.ok(on(mild, -3000, 3000) > 0 && on(mild, 4100, 9000) > 0);
  assert.ok(on(cold, -3000, 3000) > 0);
  assert.equal(on(cold, 4100, 9000), 0, `snow lies at ${liftAt(6000, 0)} m`);
  setRelief(new Int16Array(), []);
});

test('the road from outside ends in woods', () => {
  const tail = new Float32Array([3, -800, 0, -1100, 40, -1450, 60]);
  const land = new Land(EXTENT, null, biomeOf(), tail);
  for (let k = 1; k < 7; k += 2) assert.ok(land.woods(tail[k], tail[k + 1]));
  const open = new Land(EXTENT);
  assert.equal(land.woods(3000, 3000), open.woods(3000, 3000));
});
