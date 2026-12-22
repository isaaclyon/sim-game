import assert from 'node:assert/strict';
import test from 'node:test';
import { tools } from './main-harness.mjs';

async function tipped() {
  const t = await tools();
  const { document } = t;
  const tip = document.getElementById('tip');
  const over = (el) => document.events.pointerover({ target: el, pointerType: 'mouse' });
  const wait = () => {
    for (const fn of t.page.timers.splice(0)) fn?.();
  };
  return { t, tip, over, wait };
}

test('the game shows its own tips, and leaves none to the browser', async () => {
  const { t, tip, over, wait } = await tipped();
  assert.deepEqual(
    [...t.document.body.descendants()].filter((el) => el.getAttribute('title')),
    [],
    'a title would bring the browser’s grey tooltip back',
  );
  over(t.elements['grid-road']);
  assert.equal(tip.hidden, true, 'the pointer has to rest first');
  wait();
  assert.equal(tip.hidden, false);
  assert.equal(tip.querySelector('b').textContent, 'Grid');
  assert.match(tip.textContent, /fill whole blocks/);
  assert.match(t.elements['grid-road'].getAttribute('aria-description'), /fill whole blocks/);

  over(t.elements.curve);
  assert.equal(tip.hidden, true);
  wait();
  assert.equal(tip.querySelector('kbd').textContent, 'V', 'its key is drawn as a key');

  t.document.events.pointerdown({ target: t.elements.curve });
  assert.equal(tip.hidden, true, 'using it puts the tip away');
  over(t.elements.curve);
  wait();
  assert.equal(tip.hidden, true, 'until the pointer comes back');
});

test('a figure shares the tip of its name, and an open board needs none', async () => {
  const { t, tip, over, wait } = await tipped();
  over(t.elements['money-grant']);
  wait();
  assert.match(tip.textContent, /^Grant/);
  over(null);
  over(t.elements['category-roads']);
  wait();
  assert.match(tip.textContent, /^Roads/);
  over(null);
  t.pressId('category-roads');
  over(t.elements['category-roads']);
  wait();
  assert.equal(tip.hidden, true);
});

test('every button that is only a picture has a tip', async () => {
  const { t } = await tipped();
  for (const b of t.document.querySelectorAll('button[aria-label]'))
    if (!b.textContent.trim()) assert.ok(b.getAttribute('data-tip'), `${b.id} explains itself`);
});

test('a drag across the bar brings up no tip; one redrawn under the pointer keeps it', async () => {
  const { t, tip, over, wait } = await tipped();
  const bar = t.elements['category-roads'];
  t.document.events.pointerover({ target: bar, pointerType: 'mouse', buttons: 1 });
  wait();
  assert.equal(tip.hidden, true);
  over(bar);
  wait();
  assert.equal(tip.hidden, false);
  bar.remove();
  over(t.elements['category-power']);
  assert.equal(tip.hidden, false, 'without a wait');
  assert.match(tip.textContent, /^Power/);
});
