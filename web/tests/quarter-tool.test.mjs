import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { Era } from '../src/protocol.ts';
import { QuarterKind } from '../src/protocol-quarter.ts';
import { quarterCommand } from '../src/quarter-worker.ts';
import { QUARTERS } from '../src/ui/quarter-items.ts';
import { PLANS } from '../src/ui/quarter-plans.ts';
import { unlockEra } from '../src/ui/unlocks.ts';
import { PRICES, tools } from './main-harness.mjs';

const CORNERS = [
  [0, 0],
  [300, 0],
  [300, 200],
  [0, 200],
];
const asked = (t) => t.messages.filter((m) => m.type === 'previewQuarter');
const laid = (t) => t.messages.filter((m) => m.type === 'layOut');
const plan = (request, over = {}) => ({
  type: 'quarterPreview',
  revision: request.revision,
  refusal: 0,
  cost: 40000,
  affordable: true,
  growth: 0,
  length: 4200,
  roads: new Float32Array(),
  zones: new Float32Array(),
  retry: false,
  ...over,
});
const sign = (t) => t.elements['road-readout'].textContent;

/** The tool with a closed outline and its first question sent. */
async function outlined(kind = 'neighborhood') {
  const t = await tools();
  t.build(kind);
  for (const [x, y] of CORNERS) t.click(x, y);
  t.click(...CORNERS[0]);
  return t;
}

test('clicks draw an outline, which asks once closed, and builds what is shown', async () => {
  const t = await tools();
  t.build('neighborhood');
  for (const [x, y] of CORNERS) t.click(x, y);
  assert.equal(asked(t).length, 0, 'nothing is asked while it is open');
  assert.ok(t.elements['quarter-build'].parentNode.hidden, 'nor is there anything to build');
  t.click(...CORNERS[0]);
  const [request] = asked(t);
  assert.deepEqual([request.kind, [...request.outline]], [1, CORNERS.flat()]);
  assert.ok(!t.elements['quarter-build'].parentNode.hidden);
  t.pressId('quarter-build');
  assert.equal(laid(t).length, 0, 'not before the plan is on screen');
  t.reply(plan(request));
  assert.match(sign(t), /\$40,000.*4\.2 km/);
  t.key('Enter');
  t.key('Enter');
  const [order, ...more] = laid(t);
  assert.equal(more.length, 0, 'one press too many builds nothing more');
  assert.deepEqual([order.seed, order.cost, order.kind], [request.seed, 40000, 1]);
  t.reply({ type: 'quarterBuilt', revision: order.revision });
  assert.ok(t.elements['quarter-build'].parentNode.hidden, 'ready for the next outline');
});

test('another version or kind keeps the outline, and is not built unseen', async () => {
  const t = await outlined();
  const first = asked(t)[0];
  t.reply(plan(first));
  t.key('k');
  const second = asked(t)[1];
  assert.notEqual(second.seed, first.seed);
  assert.deepEqual([...second.outline], [...first.outline]);
  t.key('Enter');
  assert.equal(laid(t).length, 0);
  t.reply(plan(second));
  t.elements['category-quarters'].click();
  t.build('old-town');
  const third = asked(t)[2];
  assert.deepEqual([third.kind, third.seed], [0, second.seed]);
});

test('one question at a time, and only the last one is answered', async () => {
  const t = await outlined();
  t.key('k');
  t.key('k');
  assert.equal(asked(t).length, 1);
  t.reply(plan(asked(t)[0], { cost: 1 }));
  assert.equal(asked(t).length, 2);
  assert.ok(!sign(t).includes('$1'), 'the first version is no longer wanted');
});

test('a refusal or a price out of reach is said and not built', async () => {
  const t = await outlined();
  t.reply(plan(asked(t)[0], { refusal: 2, cost: 0 }));
  assert.match(sign(t), /Too small/);
  t.key('Enter');
  t.key('k');
  t.reply(plan(asked(t)[1], { affordable: false }));
  assert.match(sign(t), /Not enough money/);
  t.key('Enter');
  assert.equal(laid(t).length, 0);
});

test('Esc drops the plan, then takes back corners, then puts the tool away', async () => {
  const t = await outlined();
  t.key('Escape');
  assert.ok(t.elements['quarter-build'].parentNode.hidden);
  t.click(10, 10);
  t.key('Escape');
  assert.equal(t.elements.neighborhood.getAttribute('aria-pressed'), 'true');
  t.key('Escape');
  assert.equal(t.elements.neighborhood.getAttribute('aria-pressed'), 'false');
});

test('another city drops the outline and what was asked of the old one', async () => {
  const t = await outlined();
  t.reply({ type: 'cityReset', speed: 0, prices: PRICES });
  t.build('neighborhood');
  for (const [x, y] of CORNERS) t.click(x, y);
  t.key('Enter');
  assert.equal(asked(t).length, 2, 'does not wait for the old city');
});

test('the worker builds the plan at the price shown, or answers with a fresh one', () => {
  const sent = [];
  const built = [];
  const sim = {
    quarter_draft: () => new Float32Array([0, 500, 1, 90, 2, 1, 0, 0, 7, 8, 9]),
    lay_out: (...args) => built.push(args) > 0,
  };
  const ask = { type: 'layOut', kind: 0, outline: [0, 0, 9, 0, 9, 9], seed: 3, revision: 4 };
  assert.equal(
    quarterCommand(sim, { ...ask, cost: 400 }, (m) => sent.push(m)),
    false,
  );
  assert.equal(built.length, 0);
  assert.ok(sent[0].retry && sent[0].cost === 500);
  assert.deepEqual([[...sent[0].roads], [...sent[0].zones]], [[7, 8], [9]]);
  assert.equal(
    quarterCommand(sim, { ...ask, cost: 500 }, (m) => sent.push(m)),
    true,
  );
  assert.deepEqual(sent[1], { type: 'quarterBuilt', revision: 4 });
});

test('every kind the sim knows is on the board, once, with a picture and the era it needs', () => {
  const items = QUARTERS.items.map((i) => i.tool.quarter);
  const kinds = Object.values(QuarterKind);
  assert.deepEqual(
    [...items].sort((a, b) => a - b),
    kinds,
  );
  const names = Object.keys(QuarterKind);
  const source = ['single', 'mixed']
    .map((f) => readFileSync(`${import.meta.dirname}/../../crates/sim/src/quarter/kinds/${f}.rs`))
    .join('\n');
  for (const { tool } of QUARTERS.items) {
    assert.ok(PLANS[tool.quarter], names[tool.quarter]);
    const constant = names[tool.quarter].replace(/(?<=.)([A-Z])/g, '_$1').toUpperCase();
    const [, era] = source.match(
      new RegExp(`const ${constant}: Kind = Kind \\{\\s*era: Era::(\\w+)`),
    );
    assert.equal(unlockEra(tool), Era[era], `${constant} waits for the same era in the sim`);
  }
});

test('G leaves the plan to developers, unless no street leads to it', async () => {
  const t = await outlined();
  const grown = () => t.messages.filter((m) => m.type === 'growArea');
  t.reply(plan(asked(t)[0], { growth: 7 }));
  t.key('g');
  assert.equal(grown().length, 0);
  t.reply(plan(asked(t)[0]));
  t.key('g');
  assert.deepEqual([...grown()[0].outline], CORNERS.flat());
  assert.equal(laid(t).length, 0);
});
