import assert from 'node:assert/strict';
import test from 'node:test';

import { PRICES, tools } from './main-harness.mjs';

const last = (t, type) => t.messages.findLast((m) => m.type === type);
const tag = (button) => button.children.find((c) => c.attributes.class === 'price');

test('items that place things show their price on the card and in the tooltip', async () => {
  const t = await tools();
  const coal = t.elements['plant-coal'];
  assert.equal(tag(coal).textContent, '', 'no price before the sim sends one');
  t.reply({ type: 'cityReset', speed: 0, prices: PRICES });
  assert.equal(tag(coal).textContent, '$20,00036,000 power', 'and what it gives');
  assert.match(
    coal.getAttribute('data-tip'),
    /Costs \$20,000 to build and \$120 an hour to keep\./,
  );
  assert.equal(tag(t.elements['water-tower']).textContent, '$4,000');
  assert.equal(tag(t.elements['fire-station']).textContent, '$6,000');
  assert.equal(tag(t.elements['power-line']).textContent, '$4 a metre');
  assert.match(
    t.elements['power-line'].getAttribute('data-tip'),
    /Costs \$4 a metre to build and \$0\.04 a metre an hour to keep\./,
  );
  assert.equal(tag(t.elements.street).textContent, '', 'roads are quoted while drawn');
});

test('the strip names the price, and the hint says so when the city cannot pay', async () => {
  const t = await tools();
  t.reply({ type: 'cityReset', speed: 0, prices: PRICES });
  const hint = () => t.elements['build-hint'].textContent;
  const facts = () => t.elements['strip-current'].textContent;
  t.key('g');
  assert.match(hint(), /^Click to place\./);
  assert.match(facts(), /^Coal plant36,000 power\. \$20,000, then \$120 an hour/);
  t.move(10, 20);
  const ask = last(t, 'previewPlant');
  const outline = new Float32Array([0, 0, 1, 0]);
  const answer = { type: 'plantPreview', outline, revision: ask.revision };
  t.reply({ ...answer, ok: false, affordable: false });
  assert.match(hint(), /^Not enough money: a coal plant costs \$20,000\. Click to place\./);
  t.move(12, 20);
  t.reply({ ...answer, revision: last(t, 'previewPlant').revision, ok: true, affordable: true });
  assert.match(hint(), /^Click to place\./);

  t.pressId('category-services');
  t.build('fire-station');
  assert.match(facts(), /^Fire station\$6,000, then \$360 an hour/);
  t.move(30, 40);
  const station = last(t, 'previewStation');
  t.reply({
    ...answer,
    type: 'stationPreview',
    revision: station.revision,
    ok: false,
    affordable: false,
  });
  assert.match(hint(), /^Not enough money: a fire station costs \$6,000\./);
});
