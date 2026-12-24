// Changing every road built to one class at once (ADR 0096): the sign that asks, and the worker.
import assert from 'node:assert/strict';
import test from 'node:test';

import { StripKind } from '../src/protocol-designs.ts';
import { tools } from './main-harness.mjs';
import { worker } from './worker-harness.mjs';

const { Car, Sidewalk } = StripKind;
const lane = (back) => ({ kind: Car, back, width: 40 });
const walk = (width) => ({ kind: Sidewalk, back: false, width });
const layout = (width) => ({
  main: false,
  strips: [walk(width), lane(true), lane(false), walk(width)],
});

test('the sign says what goes and what stays, and changes nothing until told to', async () => {
  const t = await tools();
  const street = new Uint8Array([0, 0, 2, 0, 1, 40, 0, 0, 40]);
  t.reply({
    type: 'presetDesigns',
    layouts: [street, ...Array(8).fill(new Uint8Array())],
    widths: new Uint8Array([
      28, 30, 50, 28, 30, 40, 10, 14, 24, 10, 14, 40, 6, 10, 40, 4, 4, 10, 20, 20, 60,
    ]),
    sections: new Int16Array([400, 600, 600, 0]),
    ready: { layouts: new Uint8Array(), names: [] },
  });
  t.pressId('category-roads');
  t.pressId('design-road');
  const last = (type) => t.messages.findLast((m) => m.type === type);
  const quote = { fault: 0, strip: -1, width: 11, room: 26, price: 18, upkeep: 0.18, notes: 0 };
  const answer = (roads) => {
    const more = { pavement: 2, reach: 15, beyond: 0, turns: [], roads };
    const { revision } = last('quoteDesign');
    t.reply({ type: 'designQuote', quote: { ...quote, ...more }, revision });
  };
  const { 'design-refit': open, 'road-refit': sign, 'refit-go': go } = t.elements;
  t.pressId('add-car');
  assert.equal(last('quoteDesign').from, 0, 'started from a street');
  answer(0);
  assert.ok(open.hidden, 'no road to change');
  answer(12);
  assert.ok(!open.hidden);
  assert.match(open.textContent, /12 roads built as Street/);
  t.pressId('design-refit');
  assert.ok(!sign.hidden && t.elements['road-designer'].hidden);
  assert.ok(go.disabled);
  const lost = new Float32Array([1, 3, 0, 0, 9, 0, 9, 9]);
  const preview = {
    type: 'refitPreview',
    roads: 11,
    cost: 4000,
    affordable: true,
    reclass: new Float32Array([2, 0, 0, 100, 0]),
    kept: new Float32Array([-4, 50, 60, -6, 3, 4, -4, 70, 80]),
    lost,
    cutOff: new Float32Array(),
    undoable: true,
  };
  t.reply({ ...preview, revision: -1 });
  assert.ok(go.disabled, 'an answer to an older question');
  t.reply({ ...preview, revision: last('previewRefit').revision });
  assert.match(sign.textContent, /11 roads for \$4,000/);
  assert.match(sign.textContent, /Demolishes 1 building\. Undo does not bring them back/);
  assert.match(
    sign.textContent,
    /3 roads will stay as they are:A school is in the way \(2\)Too little/,
  );
  const school = sign.querySelectorAll('.text-link')[0];
  for (const x of [50, 70, 50]) {
    school.onclick();
    assert.equal(t.previews.findLast((p) => p.type === 'showPoint').x, x, 'each in turn');
  }
  assert.ok(!last('refitRoads'));
  t.pressId('refit-go');
  const sent = last('refitRoads');
  assert.deepEqual([sent.class, sent.cost, sent.shown, sent.replace], [0, 4000, lost, false]);
  t.reply({ type: 'refitDone', class: 0 });
  assert.ok(sign.hidden);
});

test('the worker changes all the roads at the price shown, and only then', async () => {
  const w = await worker(0);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  const last = (type) => w.messages.findLast((m) => m.type === type);
  const classes = () => {
    const { segments } = last('roads');
    return Array.from({ length: segments.length / 5 }, (_, i) => segments[5 * i + 4]);
  };
  const streets = classes().filter((c) => c === 0).length;
  await w.send({ type: 'quoteDesign', layout: layout(40), revision: 1, from: 0 });
  assert.ok(last('designQuote').quote.roads >= streets);
  await w.send({ type: 'previewRefit', class: 0, layout: layout(40), revision: 2 });
  const seen = last('refitPreview');
  assert.equal(seen.revision, 2);
  assert.ok(seen.roads > 0 && seen.cost > 0);
  assert.ok(!last('designs').names.length, 'a preview keeps no design');
  const ask = {
    type: 'refitRoads',
    class: 0,
    layout: layout(40),
    name: 'Broad',
    replace: false,
    cost: seen.cost,
    shown: seen.lost,
  };
  if (!seen.affordable) {
    await w.send({ ...ask, revision: 3 });
    assert.equal(last('refitPreview').revision, 3, 'too dear: nothing changes');
    assert.ok(!last('refitDone'));
    return;
  }
  await w.send({ ...ask, cost: seen.cost - 1, revision: 4 });
  assert.equal(last('refitPreview').revision, 4, 'not at another price');
  assert.ok(!last('refitDone'));
  await w.send({ ...ask, revision: 5 });
  assert.equal(last('refitDone').class, 16);
  assert.deepEqual([...last('designs').names], ['Broad']);
  assert.ok(classes().includes(16));
  await w.send({ type: 'undo', id: 1 });
  assert.ok(!classes().includes(16));

  // Under its own name the wider one takes its place on the road board, until undo.
  const board = () => {
    const { layouts, names } = last('designs');
    const hidden = [];
    for (let at = 0; at < layouts.length; at += 3 + 3 * layouts[at + 2])
      hidden.push(layouts[at + 1]);
    return names.map((n, i) => (hidden[i] ? `(${n})` : n));
  };
  await w.send({ type: 'redo', id: 2 });
  await w.send({ type: 'previewRefit', class: 16, layout: layout(50), revision: 6 });
  const { cost, lost } = last('refitPreview');
  const wider = { ...ask, class: 16, layout: layout(50), replace: true, cost, shown: lost };
  await w.send({ ...wider, revision: 7 });
  assert.equal(last('refitDone').class, 18);
  assert.deepEqual(board(), ['(Broad)', 'Broad']);
  await w.send({ type: 'undo', id: 3 });
  assert.ok(classes().includes(16));
  assert.deepEqual(board(), ['Broad', '(Broad)']);
});

test('a design keeps its name when roads change to it, and one that roads keep stays listed', async () => {
  const t = await tools();
  const pack = (width) => new Uint8Array([0, 0, 2, 0, 1, width, 0, 0, width]);
  t.reply({
    type: 'presetDesigns',
    layouts: [pack(40), ...Array(8).fill(new Uint8Array())],
    widths: new Uint8Array(21).fill(30),
    sections: new Int16Array([400, 600, 600, 0]),
    ready: { layouts: new Uint8Array(), names: [] },
  });
  const flat = (strips) => strips.flatMap((s) => [s.kind, +s.back, s.width]);
  const section = [300, 500, 500, 2, -300, 0];
  const list = (...designs) =>
    t.reply({
      type: 'designs',
      layouts: new Uint8Array(designs.flatMap(([, s]) => [0, 0, s.length, ...flat(s)])),
      names: designs.map(([name]) => name),
      sections: new Int16Array(designs.flatMap(() => section)),
    });
  const last = (type) => t.messages.findLast((m) => m.type === type);
  const elm = [
    { kind: Car, back: true, width: 30 },
    { kind: Car, back: false, width: 30 },
  ];
  list(['Elm', elm]);
  t.pressId('category-roads');
  t.pressId('design-road');
  const tiles = t.elements['road-designer'].querySelectorAll('.tile');
  tiles.find((b) => /Elm/.test(b.attributes['aria-label'] ?? b.textContent)).onclick();
  t.pressId('add-car');
  const { from, layout: wide } = last('quoteDesign');
  assert.equal(from, 16);
  const empty = new Float32Array();
  const quote = { fault: 0, strip: -1, width: 11, room: 26, price: 18, upkeep: 0.18, notes: 0 };
  const more = { pavement: 2, reach: 15, beyond: 0, turns: [], roads: 2 };
  const change = (kept) => {
    const asked = last('quoteDesign').revision;
    t.reply({ type: 'designQuote', quote: { ...quote, ...more }, revision: asked });
    t.pressId('design-refit');
    const { revision } = last('previewRefit');
    const counts = { roads: 2, cost: 10, affordable: true, undoable: true };
    const lists = { reclass: empty, lost: empty, cutOff: empty, kept: new Float32Array(kept) };
    t.reply({ type: 'refitPreview', ...counts, ...lists, revision });
    t.pressId('refit-go');
    const { name, replace } = last('refitRoads');
    t.pressId('refit-back');
    return [name, replace];
  };
  assert.deepEqual(change([]), ['Elm', true], 'takes its place');
  assert.deepEqual(change([-4, 1, 2]), ['Elm 2', false], 'a road still has the old one');
  list(['Elm', elm], ['Oak', wide.strips]);
  assert.deepEqual(change([]), ['Oak', false], 'the town has it already');
});
