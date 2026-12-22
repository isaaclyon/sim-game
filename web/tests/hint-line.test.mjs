import assert from 'node:assert/strict';
import test from 'node:test';
import { tools } from './main-harness.mjs';

test('a tool explains itself until it has been used three times, then gives only news', async () => {
  const t = await tools();
  const hint = () => t.elements['build-hint'].textContent;
  for (let i = 0; i < 5; i++) {
    t.key('r');
    t.key('Escape');
  }
  t.key('r');
  assert.match(hint(), /Click the road start/, 'only looking uses up no lessons');
  const refused = () => {
    t.click(0, 0);
    t.click(100, 0);
    t.reply({ type: 'buildResult', id: t.messages.at(-1).id, success: false });
  };
  for (let i = 0; i < 3; i++) {
    refused();
    assert.match(hint(), /^Cannot build here.*Shift/, `lesson ${i + 1}, to its end`);
    t.key('Escape');
    t.key('r');
  }
  assert.equal(hint(), '', 'the fourth time it is known');
  refused();
  assert.match(hint(), /^Cannot build here/, 'a refusal is always said');
  assert.doesNotMatch(hint(), /Shift/);
  t.key('v');
  assert.match(hint(), /Click the road start/, 'another shape has its own lessons');
});

test('each plant has its own lessons, as they are joined up differently', async () => {
  const t = await tools();
  for (let i = 0; i < 3; i++) {
    t.key('g');
    t.click(10 * i, 0);
    t.key('Escape');
  }
  t.key('g');
  assert.equal(t.elements['build-hint'].textContent, '', 'coal is known');
  t.key('g');
  assert.match(t.elements['build-hint'].textContent, /power line/, 'solar is not');
});
