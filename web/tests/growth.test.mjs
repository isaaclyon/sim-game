// Growth areas (ADR 0119): leaving outlined land to developers, and answering what they ask.
import assert from 'node:assert/strict';
import test from 'node:test';
import { readGrowth } from '../src/growth-worker.ts';
import { tools } from './main-harness.mjs';

const none = new Float32Array();
const proposal = {
  reason: 0,
  wanted: 24,
  lots: 9,
  cost: 4200,
  affordable: true,
  length: 212,
  strain: 1,
  at: [50, 60],
  roads: new Float32Array([0, 2, 0, 0, 90, 0]),
  zones: new Float32Array([0, 0, 40, 30, 13]),
};
const area = (over = {}) => ({
  id: 3,
  kind: 1,
  phase: 5,
  wait: 0,
  done: 2,
  blocks: 16,
  outline: new Float32Array([0, 0, 200, 0, 200, 200]),
  roads: none,
  proposal,
  ...over,
});
const growth = (...areas) => ({ type: 'growth', areas });
const signs = (t) => t.elements.notices.children.map((el) => el.textContent);
const answers = (t) => t.messages.filter((m) => m.type === 'answerArea');

test('the card says what is asked and why, and sends the answer once', async () => {
  const t = await tools();
  t.reply(growth(area()));
  t.frame();
  const { elements } = t;
  const sign = elements.notices.children.find((el) => /more homes/.test(el.textContent));
  assert.match(sign.textContent, /Neighborhood: 24 people are looking for a home/);
  sign.onclick();
  assert.equal(elements['growth-card'].hidden, false);
  assert.match(elements['growth-plan'].textContent, /210 m of street.*about 9 houses/);
  assert.match(elements['growth-strain'].textContent, /power/);
  elements['growth-yes'].onclick();
  assert.deepEqual({ ...answers(t)[0] }, { type: 'answerArea', area: 3, phase: 5, answer: 0 });
  assert.ok(elements['growth-yes'].disabled, 'until the sim has answered');
  t.reply(growth(area({ phase: 6, wait: 3, proposal: null })));
  assert.ok(elements['growth-yes'].hidden);
  t.reply(growth());
  assert.equal(elements['growth-card'].hidden, true, 'a finished area has no card');
  t.frame();
  assert.ok(!signs(t).some((s) => /Neighborhood/.test(s)));
});

test('areas are read back as the sim packs them', () => {
  const packed = [3, 1, 5, 0, 2, 16, 1, 4, 6, 0, 24, 9, 4200, 1, 212, 1, 50, 60, 6, 5];
  const data = [...packed, 1, 2, 3, 4, 0, 2, 9, 9, 8, 8, 0, 2, 0, 0, 90, 0, 0, 0, 40, 30, 13];
  const quiet = [4, 0, 0, 1, 0, 9, 0, 2, 0, 7, 7];
  const { areas } = readGrowth({ growth_areas: () => new Float32Array([...data, ...quiet]) });
  assert.equal(areas.length, 2);
  assert.deepEqual(areas[0].proposal, proposal);
  assert.deepEqual([...areas[0].outline], [1, 2, 3, 4]);
  assert.deepEqual([areas[1].wait, areas[1].proposal, [...areas[1].outline]], [1, null, [7, 7]]);
});
