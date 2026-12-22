import assert from 'node:assert/strict';
import test from 'node:test';
import { tools } from './main-harness.mjs';

test('a tool explains itself the first three times, then says only what matters', async () => {
  const t = await tools();
  const hint = () => t.elements['build-hint'].textContent;
  for (let i = 0; i < 3; i++) {
    t.key('b');
    assert.match(hint(), /Click a highlighted road/, `lesson ${i + 1}`);
    t.key('b');
  }
  t.key('b');
  assert.equal(hint(), '', 'the fourth time it is known');
  t.key('r');
  assert.match(hint(), /Click the road start/, 'another tool has its own lessons');
  t.key('Escape');
  for (let i = 0; i < 4; i++) {
    t.key('r');
    t.key('Escape');
  }
  t.key('r');
  assert.equal(hint(), '');
  t.click(0, 0);
  t.click(100, 0);
  t.reply({ type: 'buildResult', id: t.messages.at(-1).id, success: false });
  assert.match(hint(), /^Cannot build here/, 'a refusal is always said');
  assert.doesNotMatch(hint(), /Shift/);
});
