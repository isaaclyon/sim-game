import assert from 'node:assert/strict';
import test from 'node:test';
import { worker } from './worker-harness.mjs';

const last = (w, type) => w.messages.findLast((m) => m.type === type);

test('undo and redo take a road back and build it again, with its money (ADR 0051)', async () => {
  const w = await worker(0);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  const start = last(w, 'frame').stats.balance;
  assert.deepEqual(
    { ...last(w, 'frame').history },
    {
      undo: null,
      redo: null,
      undoRefund: null,
      redoCost: null,
      redoAffordable: false,
    },
  );
  await w.send({ type: 'buildRoad', id: 1, points: [-1000, -1000, 0, -800, -1000, 0], class: 0 });
  const built = last(w, 'roads').segments.length;
  const cost = start - last(w, 'frame').stats.balance;
  assert.ok(cost > 0);
  assert.deepEqual(
    { ...last(w, 'frame').history },
    {
      undo: 'road',
      redo: null,
      undoRefund: cost,
      redoCost: null,
      redoAffordable: false,
    },
  );

  await w.send({ type: 'previewHistory', redo: false, revision: 4 });
  const preview = last(w, 'historyPreview');
  assert.equal(preview.ok, true);
  assert.equal(preview.revision, 4);
  assert.deepEqual([...preview.remove], [2, -1000, -1000, -800, -1000]);
  assert.equal(preview.restore.length, 0);

  await w.send({ type: 'undo', id: 7 });
  assert.deepEqual({ ...last(w, 'historyResult') }, { type: 'historyResult', id: 7, ok: true });
  assert.ok(last(w, 'roads').segments.length < built, 'the road is gone at once, paused');
  const frame = last(w, 'frame');
  assert.equal(frame.stats.balance, start);
  assert.equal(frame.history.redo, 'road');
  assert.equal(frame.history.redoAffordable, true);

  await w.send({ type: 'undo', id: 8 });
  assert.equal(last(w, 'historyResult').ok, false, 'nothing left to undo');
  await w.send({ type: 'redo', id: 9 });
  assert.equal(last(w, 'historyResult').ok, true);
  assert.equal(last(w, 'roads').segments.length, built);
  assert.equal(last(w, 'frame').stats.balance, start - cost);
});

test('the worker demolishes only what has been shown', async () => {
  const { historyCommand } = await import('../src/history-worker.ts');
  let count = 1;
  let edits = 0;
  const list = (n, from = 0) =>
    new Float32Array([
      n,
      ...Array.from({ length: n }, (_, i) => [3, from + i, 1, 3, 1, 3, 3]).flat(),
    ]);
  const sim = {
    history_preview: () =>
      new Float32Array([
        1,
        0,
        0,
        5,
        8,
        ...[0, 0, 8, 8, 1],
        ...[6, 3, 0, 0, 4, 0, 4, 4],
        count,
        ...list(Math.max(count, 0)).subarray(1),
      ]),
    redo: () => {
      edits++;
      return true;
    },
  };
  const replies = [];
  const press = (id, shown) =>
    historyCommand(sim, { type: 'redo', id, shown }, true, (m) => replies.push(m));
  assert.equal(press(1, undefined), false);
  assert.equal(replies.at(-1).keyId, 1);
  assert.deepEqual([...replies.at(-1).zones], [0, 0, 8, 8, 1]);
  assert.deepEqual([...replies.at(-1).closing], [6, 3, 0, 0, 4, 0, 4, 4]);
  count = 2;
  assert.equal(press(2, list(1)), false);
  assert.equal(replies.at(-1).clearance[0], 2);
  count = -4;
  assert.equal(press(4, list(9)), false, 'a piece in the way: the answer names it');
  assert.equal(replies.at(-1).clearance[0], -4);
  count = 2;
  assert.equal(press(5, list(2, 7)), false, 'as many, but others');
  assert.equal(edits, 0);
  assert.equal(press(3, list(3)), true);
  assert.equal(edits, 1);
});
