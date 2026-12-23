import assert from 'node:assert/strict';
import test from 'node:test';

import { tools } from './main-harness.mjs';

const last = (t, type) => t.messages.findLast((m) => m.type === type);

function show(t, history) {
  t.reply({
    type: 'frame',
    agents: new Float32Array(),
    signals: new Float32Array(),
    tickMs: 0,
    stats: { secondOfDay: 0 },
    history,
  });
}

/** A clearance list of `n` buildings. */
const losses = (n) =>
  new Float32Array([n, ...Array.from({ length: n }, (_, i) => [3, i, 0, i, 9, i + 1, 0]).flat()]);

const NONE = { undo: null, redo: null, undoRefund: null, redoCost: null, redoAffordable: false };

test('the undo and redo buttons name the step and its money (ADR 0051)', async () => {
  const t = await tools();
  const { undo, redo } = t.elements;
  assert.equal(undo.disabled, true, 'a city not started yet has nothing to undo');
  show(t, NONE);
  assert.equal(undo.attributes['aria-label'], 'Nothing to undo');
  assert.equal(redo.disabled, true);

  show(t, { ...NONE, undo: 'coal', undoRefund: 20000, redo: 'road', redoCost: 1200 });
  assert.equal(undo.disabled, false);
  assert.equal(undo.attributes['aria-label'], 'Undo: place coal plant');
  assert.match(undo.getAttribute('data-tip'), /Gives back \$20,000\.\nKey: Ctrl\+Z$/);
  assert.equal(redo.attributes['aria-label'], 'Redo: build road');
  assert.match(redo.getAttribute('data-tip'), /Costs \$1,200, more than the city has\./);
  assert.ok(redo.classList.contains('short'), 'an unaffordable redo is marked');
  show(t, { ...NONE, redo: 'bulldoze', redoCost: 0, redoAffordable: true });
  assert.match(redo.getAttribute('data-tip'), /Costs nothing\./);
  assert.ok(!redo.classList.contains('short'));
});

test('buttons and Ctrl+Z, Cmd+Shift+Z send undo and redo in any tool', async () => {
  const t = await tools();
  show(t, { ...NONE, undo: 'road', undoRefund: 500, redo: 'grid', redoCost: 9000 });
  t.pressId('undo');
  assert.equal(last(t, 'undo').id, 1);
  t.key('z', { ctrlKey: true });
  assert.equal(last(t, 'undo').id, 2);
  t.key('Z', { metaKey: true, shiftKey: true });
  assert.equal(last(t, 'redo').id, 3);
  // Not while typing, and Ctrl+Alt+Z is left alone.
  const sent = t.messages.length;
  t.key('z', { ctrlKey: true, target: t.elements['share-url'] });
  t.key('z', { ctrlKey: true, altKey: true });
  assert.equal(t.messages.length, sent);

  // A road being drawn starts again once undo changed the map under it.
  t.key('r');
  t.click(10, 10);
  t.move(30, 10);
  const ask = last(t, 'previewRoad');
  assert.equal(ask.points.length, 6, 'a start clicked, and the cursor');
  t.reply({
    type: 'roadPreview',
    revision: ask.revision,
    points: new Float32Array([10, 10, 30, 10]),
    stops: new Float32Array([10, 10, 0, 30, 10, 0]),
    guides: new Float32Array(),
    angles: new Float32Array(),
    length: 20,
    angle: Number.NaN,
    reclass: new Float32Array(),
  });
  t.key('z', { ctrlKey: true });
  t.reply({ type: 'historyResult', id: 4, ok: true });
  t.move(40, 10);
  assert.equal(last(t, 'previewRoad').points.length, 3, 'the clicked start was dropped');
  assert.equal(t.elements.straight.attributes['aria-pressed'], 'true', 'the tool stays in use');
});

test('a refused undo is marked, and hovering previews what would change', async () => {
  const t = await tools();
  show(t, { ...NONE, undo: 'station', undoRefund: 6000 });
  t.pressId('undo');
  t.reply({ type: 'historyResult', id: 1, ok: false });
  assert.ok(t.elements.undo.classList.contains('refused'));

  t.elements.undo.events.pointerenter();
  const ask = last(t, 'previewHistory');
  assert.equal(ask.redo, false);
  const remove = new Float32Array([2, 0, 0, 10, 0]);
  const restore = new Float32Array();
  t.reply({
    type: 'historyPreview',
    redo: true,
    ok: true,
    remove,
    restore,
    revision: ask.revision,
  });
  assert.equal(
    t.previews.findLast((p) => p.type === 'history'),
    undefined,
    'not this button',
  );
  t.reply({
    type: 'historyPreview',
    redo: false,
    ok: false,
    remove,
    restore,
    revision: ask.revision,
  });
  assert.deepEqual(t.previews.at(-1), { type: 'history', remove, restore, ok: false });
  // A new step asks again for the button still under the pointer.
  show(t, { ...NONE, undo: 'road', undoRefund: 100 });
  assert.ok(last(t, 'previewHistory').revision > ask.revision);
  t.elements.undo.events.pointerleave();
  assert.equal(t.previews.at(-1).remove.length, 0, 'leaving hides it');
  // Undoing the last step disables the button, which ends its preview without a leave.
  t.elements.undo.events.pointerenter();
  const asks = () => t.messages.filter((m) => m.type === 'previewHistory').length;
  const asked = asks();
  show(t, NONE);
  assert.equal(t.previews.at(-1).remove.length, 0);
  show(t, { ...NONE, undo: 'line', undoRefund: 10 });
  assert.equal(asks(), asked, 'a later step does not preview without a hover');
});

test('a destructive shortcut needs its list seen, and moving cancels', async () => {
  const t = await tools();
  show(t, { ...NONE, redo: 'class', redoAffordable: true, redoCost: 200 });
  const press = () => {
    t.key('Z', { metaKey: true, shiftKey: true });
    return last(t, 'redo');
  };
  const warn = (id, count) =>
    t.reply({
      type: 'historyPreview',
      keyId: id,
      revision: 0,
      redo: true,
      ok: true,
      remove: new Float32Array(),
      restore: new Float32Array(),
      clearance: losses(count),
    });
  assert.equal(press().shown.length, 0);
  warn(1, 2);
  assert.deepEqual(press().shown, losses(2));
  warn(2, 3);
  t.event('pointermove');
  assert.equal(press().shown.length, 0);
  warn(3, 3);
  assert.deepEqual(press().shown, losses(3));
  t.elements.redo.events.pointerenter();
  const { revision } = last(t, 'previewHistory');
  t.reply({
    type: 'historyPreview',
    revision,
    redo: true,
    ok: true,
    remove: new Float32Array(),
    restore: new Float32Array(),
    clearance: losses(3),
  });
  assert.match(t.elements.redo.getAttribute('data-tip'), /Demolishes 3 buildings/);
});

test('steps in a row from one spot each show what they would demolish', async () => {
  const t = await tools();
  const status = { ...NONE, undo: 'zone', undoRefund: 0 };
  const { undo } = t.elements;
  const asks = () => t.messages.filter((m) => m.type === 'previewHistory').length;
  const answer = (n) =>
    t.reply({
      type: 'historyPreview',
      revision: last(t, 'previewHistory').revision,
      redo: false,
      ok: true,
      remove: new Float32Array(),
      restore: new Float32Array(),
      clearance: n ? losses(n) : new Float32Array(),
    });
  show(t, status);
  undo.events.pointerenter();
  answer(0);
  assert.doesNotMatch(undo.getAttribute('data-tip'), /Costs/, 'zoning is always free');
  // A click takes the focus and `main.ts` gives it back; the pointer never left.
  undo.events.focus();
  t.pressId('undo');
  undo.events.blur();
  const before = asks();
  t.reply({ type: 'historyResult', id: last(t, 'undo').id, ok: true });
  show(t, status);
  assert.equal(asks(), before + 1, 'the next step is asked about, though it reads the same');

  // Clicked before the answer: nothing has been shown, so nothing counts as shown.
  t.pressId('undo');
  assert.equal(last(t, 'undo').shown.length, 0);
  t.reply({
    type: 'historyPreview',
    keyId: last(t, 'undo').id,
    revision: 0,
    redo: false,
    ok: true,
    remove: new Float32Array(),
    restore: new Float32Array(),
    clearance: losses(18),
  });
  const notice = t.document.querySelector('.history-confirm');
  assert.equal(notice.textContent, 'Press again to demolish 18 buildings.');
  t.pressId('undo');
  assert.deepEqual(last(t, 'undo').shown, losses(18));

  t.reply({ type: 'historyResult', id: last(t, 'undo').id, ok: true });
  answer(2);
  assert.match(undo.getAttribute('data-tip'), /Demolishes 2 buildings/);
  t.key('z', { ctrlKey: true });
  assert.deepEqual(last(t, 'undo').shown, losses(2), 'the shortcut sees the hover too');
});

test('after a click or a shortcut the next count stays readable, its tip being away', async () => {
  for (const use of [(t) => t.pressId('undo'), (t) => t.key('z', { ctrlKey: true })]) {
    const t = await tools();
    const { undo } = t.elements;
    const notice = () => t.document.querySelector('.history-confirm');
    const answer = (n) =>
      t.reply({
        type: 'historyPreview',
        revision: last(t, 'previewHistory').revision,
        redo: false,
        ok: true,
        remove: new Float32Array(),
        restore: new Float32Array(),
        clearance: losses(n),
      });
    show(t, { ...NONE, undo: 'zone', undoRefund: 0 });
    undo.events.pointerenter();
    answer(0);
    use(t);
    // A list that comes while the tip is away was never read: it must not be demolished yet.
    t.document.getElementById('tip').hidden = true;
    t.reply({ type: 'historyResult', id: last(t, 'undo').id, ok: true });
    answer(18);
    assert.equal(notice().hidden, false);
    assert.equal(notice().textContent, 'Press again to demolish 18 buildings.');
    use(t);
    assert.deepEqual(last(t, 'undo').shown, losses(18), 'read, so it may go');

    t.reply({ type: 'historyResult', id: last(t, 'undo').id, ok: true });
    answer(4);
    undo.events.pointerleave();
    assert.equal(notice().hidden, true, 'gone with the pointer');
    use(t);
    assert.equal(last(t, 'undo').shown.length, 0, 'and no longer counts as read');
  }
});

test('undoing a zone says which buildings will empty, and needs no second press', async () => {
  const t = await tools();
  show(t, { ...NONE, undo: 'zone', undoRefund: 0 });
  assert.equal(t.elements.undo.attributes['aria-label'], 'Undo: zone land');
  t.elements.undo.events.pointerenter();
  t.reply({
    type: 'historyPreview',
    revision: last(t, 'previewHistory').revision,
    redo: false,
    ok: true,
    remove: new Float32Array(),
    restore: new Float32Array(),
    zones: new Float32Array([0, 0, 8, 8, 0]),
    closing: new Float32Array([6, 3, 0, 0, 4, 0, 4, 4, 6, 3, 9, 0, 13, 0, 13, 4]),
    clearance: new Float32Array(),
  });
  assert.match(t.elements.undo.getAttribute('data-tip'), /2 buildings will empty and close\./);
  t.key('z', { ctrlKey: true });
  t.reply({ type: 'historyResult', id: last(t, 'undo').id, ok: true });
  show(t, { ...NONE, undo: 'unzone', undoRefund: 0 });
  assert.equal(t.elements.undo.attributes['aria-label'], 'Undo: unzone land');
});

test('a redo a placed piece stops says so on hover and on the shortcut (ADR 0085)', async () => {
  const t = await tools();
  show(t, { ...NONE, redo: 'road', redoAffordable: true, redoCost: 200 });
  const clearance = new Float32Array([-4, 4, 0, 0, 9, 0, 9, 9, 0, 9]);
  const answer = {
    type: 'historyPreview',
    redo: true,
    ok: false,
    remove: new Float32Array(),
    restore: new Float32Array([2, 0, 0, 100, 0]),
    clearance,
  };
  t.elements.redo.events.pointerenter();
  t.reply({ ...answer, revision: last(t, 'previewHistory').revision });
  assert.match(t.elements.redo.getAttribute('data-tip'), /A school is in the way\./);
  for (let i = 0; i < 2; i++) {
    t.key('Z', { metaKey: true, shiftKey: true });
    const asked = last(t, 'redo');
    assert.ok(asked, 'pressing again asks again');
    t.reply({ ...answer, revision: 0, keyId: asked.id });
    const notice = t.document.querySelector('.history-confirm');
    assert.equal(notice.textContent, 'Cannot redo. A school is in the way.');
    assert.equal(notice.hidden, false);
  }
});
