import assert from 'node:assert/strict';
import test from 'node:test';

import { baysOf, setBays, standing } from '../src/bay-places.ts';
import { BayBit, Fault, packStrip, StripKind, TurnBit } from '../src/protocol-designs.ts';
import { setDesigns } from '../src/road-designs.ts';
import { buildDividers } from '../src/road-dividers.ts';
import { buildRoadMarkings } from '../src/road-markings.ts';
import { asBuilt, drawn, settled } from '../src/ui/design-turns.ts';

const { Car, Median } = StripKind;
const { Left, On, Right } = TurnBit;
const lane = (back = false, turns = 0) => ({ kind: Car, back, width: 32, turns });
const median = (turns = 0, width = 30) => ({ kind: Median, back: false, width, turns });
const both = BayBit.On | BayBit.Back;
const avenue = (m) => [lane(true), lane(true), m, lane(), lane()];
const quote = (turns, fault = Fault.None, strip = -1) => ({ fault, strip, turns });
const room = [On | Right, On, both, On, On | Right];

test('a wide median gets left-turn lanes by itself, until the player decides', () => {
  const wide = avenue(median());
  const got = settled({ strips: wide }, quote(room));
  assert.equal(got[2].turns, both);
  assert.equal(settled({ strips: got }, quote(room)), null, 'and then it stays');
  const without = got.map((s, i) => (i === 2 ? { ...s, turns: 0, decided: true } : s));
  assert.equal(settled({ strips: without }, quote(room)), null);
  assert.equal(
    settled({ strips: asBuilt(wide) }, quote(room)),
    null,
    'nor on a road that was there',
  );
  const narrow = settled({ strips: got }, quote([], Fault.TurnLanePlace, 2));
  assert.equal(narrow[2].turns, 0);
});

test('a lane given a turn takes it from those it would cross', () => {
  const strips = [lane(true), lane(true), lane(), lane(), lane()];
  const now = [On | Right, On | Left, On | Left, On, On | Right];
  const turns = (at, to) => drawn(strips, at, now, to).map((s) => s.turns);
  assert.deepEqual(turns(2, On | Right), [0, 0, On | Right, Right, Right]);
  assert.deepEqual(turns(4, Left), [0, 0, Left, Left, Left]);
  assert.deepEqual(turns(3, On | Left), [0, 0, Left, On | Left, On | Right]);
  assert.deepEqual(turns(0, On | Left), [On | Left, Left, 0, 0, 0], 'coming back, right is left');
  assert.deepEqual(turns(2, 0), [0, 0, 0, 0, 0]);
});

/** A cross of two avenues with turn lanes at the middle, begun 45 m out. */
function cross() {
  const strips = avenue(median(both));
  const flat = strips.flatMap((s) => [s.kind, packStrip(s), s.width]);
  const half = 7.9;
  const lefts = [half, half - 3.2, 1.5, -1.5, -4.7].map((m) => Math.round(-m * 100));
  setDesigns({
    layouts: new Uint8Array([1, 0, strips.length, ...flat]),
    names: ['Avenue'],
    sections: new Int16Array([790, 990, 990, 5, ...lefts]),
  });
  const segments = new Float32Array(
    [
      [-150, 0, 0, 0],
      [0, 0, 150, 0],
      [0, -150, 0, 0],
      [0, 0, 0, 150],
    ].flatMap((r) => [...r, 16]),
  );
  const into = [-300, 105, 1];
  const out = [45, 300, 4];
  setBays(segments, new Float32Array([...into, ...out, ...into, ...out]));
  return segments;
}

test('a turn lane lies in the median at the end its cars come to', async () => {
  const { lookOf } = await import('../src/road-designs.ts');
  const segments = cross();
  const look = lookOf(16);
  const [into, out] = [0, 1].map((k) => baysOf(segments, k, look, look.strips[2]));
  assert.deepEqual(into, [{ back: false, right: false, begins: 105 }]);
  assert.deepEqual(out, [{ back: true, right: false, begins: 45 }]);
  assert.deepEqual(standing(into), [-Infinity, 105]);
  assert.deepEqual(standing(out), [45, Infinity]);
  assert.deepEqual(baysOf(segments, 0, look, look.strips[1]), []);
});

test('its paint and what is left of the median face up, and nothing stands in it', () => {
  const segments = cross();
  const paint = buildRoadMarkings(segments);
  const at = paint.getAttribute('position');
  const index = paint.getIndex().array;
  for (let i = 0; i < index.length; i += 3) {
    const [a, b, c] = [0, 1, 2].map((k) => [at.getX(index[i + k]), at.getZ(index[i + k])]);
    const area = (b[1] - a[1]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[1] - a[1]);
    assert.ok(area > -1e-3, `triangle ${i / 3} at ${a} faces down`);
  }
  const stone = buildDividers(segments).getAttribute('position');
  for (let i = 0; i < stone.count; i++) {
    const [x, z] = [stone.getX(i), stone.getZ(i)];
    const full = Math.abs(z) < 1.4 && x > -37 + 0.01 && x < -14;
    assert.ok(!full, `stone at ${x}, ${z}`);
  }
});
