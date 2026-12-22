import assert from 'node:assert/strict';
import test from 'node:test';
import { AgentMotion } from '../src/agent-motion.ts';
import { Playback } from '../src/agent-playback.ts';
import { AgentKind } from '../src/protocol.ts';

/** How unevenly time is drawn at 60 screen frames a second, as a share of the mean, for frames
 * of the sim arriving at `[ms, tick]`. */
function unevenness(arrivals, speed) {
  const playback = new Playback();
  playback.setSpeed(speed, 0);
  let [prev, curr] = [0, 0];
  const shown = [];
  let next = 0;
  for (let now = 0; now < arrivals.at(-1)[0]; now += 1000 / 60) {
    for (; next < arrivals.length && arrivals[next][0] <= now; next++) {
      const [at, tick] = arrivals[next];
      if (playback.push(tick, at)) [prev, curr] = [curr, tick];
    }
    shown.push(prev + (curr - prev) * playback.between(now, false));
  }
  const steps = shown.slice(120).map((s, i, all) => (i ? s - all[i - 1] : null));
  const used = steps.slice(1);
  const mean = used.reduce((s, x) => s + x, 0) / used.length;
  assert.ok(
    used.every((s) => s >= 0),
    'time never runs backwards',
  );
  return Math.sqrt(used.reduce((s, x) => s + (x - mean) ** 2, 0) / used.length) / mean;
}

test('game time is drawn evenly however unevenly its frames arrive', () => {
  // At 1x a tick every 100 ms, give or take the worker's timer.
  const slow = Array.from({ length: 100 }, (_, k) => [100 * (k + 1) + ((k * 7) % 6), k + 1]);
  assert.ok(unevenness(slow, 1) < 0.05, `1x ${unevenness(slow, 1)}`);
  // At 10x a frame every 16 to 20 ms, holding whichever ticks were due.
  const fast = Array.from({ length: 500 }, (_, k) => {
    const at = 18 * (k + 1) + ((k * 5) % 4);
    return [at, Math.floor(at / 10)];
  });
  assert.ok(unevenness(fast, 10) < 0.12, `10x ${unevenness(fast, 10)}`);
});

test('pausing holds the picture still, and going on starts from there', () => {
  const playback = new Playback();
  playback.setSpeed(1, 0);
  for (let k = 1; k <= 20; k++) playback.push(k, k * 100);
  const at = playback.between(2050, false);
  assert.ok(at > 0.3 && at < 0.7, `${at}`);
  playback.setSpeed(0, 2050);
  assert.equal(playback.between(9000, true), at);
  assert.equal(playback.push(20, 9000), false, 'an edit resends the same tick');
  assert.equal(playback.between(9000, true), at);
  playback.setSpeed(1, 9000);
  assert.ok(Math.abs(playback.between(9001, false) - at) < 0.05);
});

const agents = (...list) => new Float32Array(list.flat());
const HIDDEN = [0, 0, 0, -1, 0];

test('a trip that starts grows in, and one that ends rolls to a stop and shrinks away', () => {
  const m = new AgentMotion();
  const gone = agents(HIDDEN, HIDDEN);
  const here = agents([10, 0, 0, 1, AgentKind.Car], HIDDEN);
  m.update(gone, here, 1, 0.02);
  assert.ok(m.count === 1 && m.size[0] < 0.1, 'starts small');
  for (let k = 0; k < 30; k++) m.update(here, here, 1, 0.02);
  assert.equal(m.size[0], 1);
  m.update(here, gone, 0, 0.02);
  assert.ok(Number.isNaN(m.drawn[0]), 'nobody can pick it any more');
  const seen = [];
  while (m.count > 0 && seen.length < 100) {
    seen.push([m.x[0], m.size[0]]);
    m.update(here, gone, 1, 0.02);
  }
  assert.ok(seen.length > 15 && seen.length < 40, `${seen.length} frames`);
  assert.ok(seen[0][0] >= 10 && seen.at(-1)[0] > 12, 'rolls on');
  seen.slice(1).forEach(([x, size], k) => {
    assert.ok(x >= seen[k][0] && size <= seen[k][1]);
  });
  assert.ok(seen.at(-1)[1] < 0.1);
});

test('a city just opened shows everyone at once', () => {
  const m = new AgentMotion();
  m.update(undefined, agents([10, 0, 0, 1, AgentKind.Car]), 1, 0.02);
  assert.equal(m.size[0], 1);
});

test('cars show brake lights when they slow or stand, not when they drive on', () => {
  const m = new AgentMotion();
  const at = (x, ratio) => agents([x, 0, 0, ratio, AgentKind.Car]);
  m.update(undefined, at(0, 1), 1, 0.1);
  const lit = [
    [1, 1],
    [2, 0.9],
    [2.5, 0],
    [2.5, 0],
    [3, 0.1],
  ].map(([x, ratio], k, all) => {
    m.update(at(...(all[k - 1] ?? [0, 1])), at(x, ratio), 1, 0.1);
    return m.brakes[0];
  });
  assert.deepEqual(lit.slice(0, 4), [0, 1, 1, 1]);
  for (let k = 0; k < 5; k++) m.update(at(3 + k, 0.1 + k / 10), at(4 + k, 0.2 + k / 10), 1, 0.1);
  assert.equal(m.brakes[0], 0);
});

test('someone on foot comes round a corner instead of flicking to a new heading', () => {
  const m = new AgentMotion();
  const at = (x, y, h) => agents([x, y, h, 1, AgentKind.Cyclist]);
  m.update(undefined, at(0, 0, 0), 1, 0.016);
  m.update(at(0, 0, 0), at(0, 0.1, Math.PI / 2), 1, 0.016);
  assert.ok(m.heading[0] > 0 && m.heading[0] < 0.5, `${m.heading[0]}`);
  for (let k = 0; k < 50; k++) m.update(at(0, k / 10, 1.57), at(0, (k + 1) / 10, 1.57), 1, 0.016);
  assert.ok(Math.abs(m.heading[0] - 1.57) < 0.05);
});

test('a frame that lands just after a pause does not move the picture', () => {
  const playback = new Playback();
  for (let k = 0; k <= 10; k++) playback.push(k, k * 100);
  playback.between(1050, false);
  playback.setSpeed(0, 1050);
  const held = 9 + playback.between(1050, true);
  playback.push(11, 1060);
  assert.ok(Math.abs(10 + playback.between(1070, true) - held) < 1e-6);
});
