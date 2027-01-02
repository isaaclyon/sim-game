// The council (ADR 0098): the worker against the real sim, then the board.
import assert from 'node:assert/strict';
import test from 'node:test';
import { Policy } from '../src/protocol.ts';
import { PRICES, tools } from './main-harness.mjs';
import { worker } from './worker-harness.mjs';

const last = (t, type) => t.messages.findLast((m) => m.type === type);

const open = { heldUntil: null, unlocked: true };
const council = {
  left: 2,
  decisions: 2,
  nextDay: 5,
  termDay: 7,
  riders: 3012,
  busCost: 540,
  fares: 1004,
  parked: 200,
  paying: 80,
  workStalls: 900,
  drivers: 700,
  taxes: [4200, 900, 600],
  policies: [
    { level: 1, ...open },
    { level: 0, ...open },
    { level: null, ...open },
    { level: 1, ...open },
    { level: 1, ...open },
    { level: 1, ...open },
  ],
  districts: [],
};

test('decisions go through the worker until the session has none left', async () => {
  const w = await worker(0, 6);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  const before = last(w, 'council').council;
  assert.equal(before.left, before.decisions);
  assert.deepEqual([before.nextDay, before.termDay], [3, 5]);
  assert.deepEqual(
    { ...before.policies[Policy.BusFares] },
    { level: 0, heldUntil: null, unlocked: true },
  );
  await w.send({ type: 'enact', policy: Policy.BusFares, level: 1, until: 3 });
  assert.equal(last(w, 'council').council.left, before.left, 'not the term on show');
  await w.send({ type: 'enact', policy: Policy.BusFares, level: 1, until: 5 });
  const after = last(w, 'council').council;
  assert.equal(after.left, before.left - 1);
  assert.deepEqual(
    { ...after.policies[Policy.BusFares] },
    { level: 1, heldUntil: 5, unlocked: true },
  );
  await w.send({ type: 'enact', policy: Policy.BusFares, level: 2, until: 5 });
  assert.equal(last(w, 'council').council.policies[Policy.BusFares].level, 1, 'it stands');
  await w.send({ type: 'enact', policy: Policy.ParkingFees, level: 1, until: 5 });
  assert.equal(last(w, 'parking').policy.curbFee, 4);
});

/** The board, with what a card says and a way to press its buttons. */
async function board() {
  const t = await tools();
  const el = t.document.getElementById('council-panel');
  const card = (i) => el.querySelectorAll('article')[i];
  const seen = (root) =>
    root.querySelectorAll('button, p, .policy-status').filter((e) => !e.hidden);
  return {
    t,
    show: (over = {}) => t.reply({ type: 'council', council: { ...council, ...over } }),
    session: () => el.querySelector('.council-left').textContent,
    says: (i) => seen(card(i)).map((e) => e.textContent),
    press: (i, name) =>
      seen(card(i))
        .find((b) => b.textContent.startsWith(name))
        .onclick(),
  };
}

test('a card says how it stands, and offers a decision only when one can be made', async () => {
  const b = await board();
  b.show();
  assert.match(b.session(), /^2 decisions left$/);
  assert.ok(b.says(0).some((s) => /^3,012 rides yesterday\. Buses cost \$540 an hour/.test(s)));
  assert.ok(!b.says(0).some((s) => s.startsWith('Decide on')), 'nothing to decide as it stands');
  assert.ok(b.says(2).includes('A mix from before the council.'));
  b.press(2, 'None');
  assert.ok(b.says(2).includes('Decide on no required parking until day 7'));
  b.press(2, 'None');
  assert.ok(b.says(2).includes('A mix from before the council.'), 'a second click lets go');
  b.press(0, 'Free');
  assert.ok(b.says(0).includes('Decide on free buses until day 7'));
  b.show({ left: 0 });
  assert.ok(!b.says(0).some((s) => s.startsWith('Decide on')));
  assert.ok(b.says(0).some((s) => /^No decisions left\. .* day 5\.$/.test(s)));
  b.show({ policies: council.policies.map((p) => ({ ...p, heldUntil: 7 })) });
  assert.ok(b.says(0).includes('Decided until day 7'));
  assert.ok(b.says(0).includes('This stands until day 7.'));
});

test('a policy whose era has not come is marked, and the rest are not', async () => {
  const b = await board();
  const locked = { ...council.policies[0], unlocked: false };
  b.show({ left: 1, policies: [locked, ...council.policies.slice(1)] });
  assert.equal(b.session(), '1 decision left');
  assert.ok(b.says(0).includes('Once you are a town'));
  const cards = b.t.document.getElementById('council-panel').querySelectorAll('article');
  assert.deepEqual(
    [...cards].map((c) => c.classList.contains('locked')),
    [true, false, false, false, false, false],
  );
});

test('the board sends a decision and counts what is left', async () => {
  const b = await board();
  b.show();
  assert.equal(b.t.elements['council-count'].textContent, '2');
  b.press(0, 'Free');
  b.t.reply({ type: 'cityReset', speed: 0, prices: PRICES });
  b.show();
  assert.ok(!b.says(0).some((s) => s.startsWith('Decide on')), 'not carried into another city');
  b.press(0, 'Free');
  b.press(0, 'Decide on free buses');
  assert.deepEqual({ ...last(b.t, 'enact') }, { type: 'enact', policy: 0, level: 0, until: 7 });
  b.show({ left: 0 });
  assert.equal(b.t.elements['council-count'].hidden, true);
});

test('tax cards say what comes in now, and a decision reaches the money', async () => {
  const b = await board();
  b.show();
  assert.ok(b.says(Policy.HomeTaxes).includes('Homes pay $4,200 an hour.'));
  b.press(Policy.IndustryTaxes, 'High');
  assert.ok(b.says(Policy.IndustryTaxes).includes('Decide on high taxes on industry until day 7'));

  const w = await worker(0, 6);
  w.ready();
  await w.init;
  await w.send({ type: 'setSpeed', speed: 0 });
  const { council: before } = last(w, 'council');
  assert.equal(before.taxes.length, 3);
  assert.equal(before.policies.length, 6);
  await w.send({ type: 'enact', policy: Policy.HomeTaxes, level: 2, until: before.termDay });
  assert.equal(last(w, 'council').council.policies[Policy.HomeTaxes].level, 2);
});
