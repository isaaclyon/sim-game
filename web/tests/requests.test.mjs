import assert from 'node:assert/strict';
import test from 'node:test';
import {
  helpText,
  newsText,
  newsTitle,
  requestText,
  requestTitle,
} from '../src/ui/request-words.ts';
import { tools } from './main-harness.mjs';
import { worker } from './worker-harness.mjs';

test('a request says who goes without, and what a spot would do for them', () => {
  assert.equal(requestTitle({ ask: 0, park: 3 }), 'A playground, please');
  assert.equal(requestTitle({ ask: 2, park: 0 }), 'A high school, please');
  assert.equal(requestText({ ask: 0, count: 1092 }), '1,092 people have no park in walking reach');
  assert.equal(requestText({ ask: 1, count: 1 }), '1 child has no seat in a primary school');
  assert.equal(helpText(1, 290, 340), 'Seats 290 of the 340 children');
  assert.equal(helpText(1, 40, 40), 'Seats all 40 children');
});

test('the news counts those who asked and came', () => {
  assert.equal(newsTitle(0), 'They got their park');
  assert.equal(
    newsText({ ask: 0, asked: 530, been: 121 }),
    '121 of the 530 who asked have been there',
  );
  assert.equal(newsTitle(1), 'They got their primary school');
});

const wish = { id: 4, ask: 0, park: 3, count: 90, helped: 90, at: [300, 400], full: null };
const short = { id: 2, ask: 1, park: 0, count: 60, helped: 50, at: [500, 400], full: null };

test('wishes and shortages both get a sign, shortages first, and a click opens the card', async () => {
  const t = await tools();
  const el = t.elements;
  t.reply({ type: 'requests', open: [wish, short], news: [] });
  el['guide-skip'].onclick?.();
  t.frame();
  const signs = el.notices.children;
  assert.match(signs[0].textContent, /A primary school, please/);
  assert.match(signs[1].textContent, /A playground, please/);
  t.press(signs[1]);
  assert.equal(el['request-card'].hidden, false);
  const asked = t.messages.findLast((m) => m.type === 'previewRequest');
  assert.deepEqual([asked.park, asked.x, asked.y], [3, 300, 400]);
  el['request-later'].onclick();
  assert.equal(t.messages.at(-1).type, 'notNow');
  assert.equal(t.messages.at(-1).id, 4);
  assert.equal(el['request-card'].hidden, true);
});

test('the worker answers with the closed square a school or a park would stand on', async () => {
  const w = await worker(0, 5);
  w.ready();
  await w.init;
  for (const ask of [0, 1, 2]) {
    await w.send({ type: 'previewRequest', ask, park: 0, x: 150, y: 95, revision: ask });
    const { outline } = w.messages.findLast((m) => m.type === 'requestHelp');
    assert.equal(outline.length, 10, `five points for request ${ask}`);
    assert.deepEqual([...outline.slice(0, 2)], [...outline.slice(8)], 'it ends where it began');
  }
});
