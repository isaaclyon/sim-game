import assert from 'node:assert/strict';
import test from 'node:test';
import { Opening } from '../src/ui/opening.ts';

function open(t) {
  const frames = [];
  const saved = globalThis.requestAnimationFrame;
  globalThis.requestAnimationFrame = (f) => frames.push(f);
  t.after(() => {
    globalThis.requestAnimationFrame = saved;
  });
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const worker = new EventTarget();
  const cover = { done: false, gone: false, remove: () => (cover.gone = true) };
  cover.classList = { add: (name) => (cover.done = name === 'done') };
  new Opening(cover, worker);
  return {
    cover,
    say: (data) => worker.dispatchEvent(new MessageEvent('message', { data })),
    draw: () => frames.splice(0).map((f) => f()),
  };
}
const status = (ready, busy) => ({ type: 'cityStatus', ready, busy });

test('the cover stays until the town has been drawn', (t) => {
  const { cover, say, draw } = open(t);
  for (const data of [status(false, true), { type: 'roads' }, status(true, false)]) say(data);
  draw();
  draw();
  assert.equal(cover.done, false);
  say({ type: 'frame' });
  draw();
  assert.equal(cover.done, false, 'the first picture comes with this frame');
  draw();
  assert.equal(cover.done, true);
  t.mock.timers.tick(1000);
  assert.equal(cover.gone, true);
});

test('a town that cannot be opened lifts it too, to show why', (t) => {
  const { cover, say, draw } = open(t);
  say(status(false, true));
  say(status(false, false));
  draw();
  draw();
  assert.equal(cover.done, true);
});
