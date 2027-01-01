import assert from 'node:assert/strict';
import test from 'node:test';
import { DataOverlays, easeJams, gapColor, jamColor, taxColor } from '../src/data-overlays.ts';
import { SERVICES, TAXES } from '../src/palette.ts';
import { Gap, SchoolArea, TRAFFIC_STRIDE } from '../src/protocol.ts';
import { areaColor, schoolAt, seatColor } from '../src/school-view.ts';
import { worker } from './worker-harness.mjs';

test('roads read green when flowing, yellow when slow and red when jammed', () => {
  const [free, slow, stuck] = [jamColor(0), jamColor(0.25), jamColor(1)];
  assert.ok(free.g > free.r, 'green');
  assert.ok(slow.r > 0.5 && slow.g > 0.3, 'yellow');
  assert.ok(stuck.r > stuck.g * 2, 'red');
  assert.deepEqual(jamColor(2), stuck, 'beyond full stays red');
});

test('jams ease toward each new reading, and roads without cars drop out', () => {
  const first = easeJams(new Map(), new Float32Array([0, 0, 1, 0, 0, 7, 1, 1, 0, 2, 0, 0, 7, 1]));
  assert.deepEqual([...first], [[7, 1]], 'a road shows its first reading at once');
  const second = easeJams(first, new Float32Array([0, 0, 1, 0, 0, 7, 0, 0, 0, 1, 0, 0, 9, 0.4]));
  assert.ok(Math.abs(second.get(7) - 0.5) < 1e-6, 'half way toward the light turning green');
  assert.equal(second.get(9), Math.fround(0.4));
  assert.equal(easeJams(second, new Float32Array()).size, 0);
});

test('lots read green with every service, amber missing one and red missing more', () => {
  assert.equal(gapColor(0), SERVICES.served);
  assert.equal(gapColor(Gap.Power), SERVICES.short);
  assert.equal(gapColor(Gap.Fire), SERVICES.short);
  assert.equal(gapColor(Gap.Water | Gap.Fire), SERVICES.without);
});

test('each data view shows only its own layer, over the plain haze', () => {
  const o = new DataOverlays();
  const [pollution, traffic, sidewalks, services] = o.group.children;
  o.setTraffic(new Float32Array([0, 0, 100, 0, 1, 3, 0.2]));
  o.setServices(new Float32Array([0, 4, 0, 0, 10, 0, 10, 10, 0, 10]));
  assert.equal(traffic.geometry.getAttribute('position'), undefined);
  assert.equal(services.geometry.getAttribute('position'), undefined);
  o.setView('traffic');
  assert.ok(traffic.visible && !services.visible);
  assert.equal(traffic.geometry.getAttribute('position').count, 6, 'one quad');
  const xs = Array.from({ length: 6 }, (_, i) => traffic.geometry.getAttribute('position').getX(i));
  assert.equal(Math.min(...xs), -6.5, 'reaches past the end, a main road wide');
  assert.equal(pollution.children[0], undefined, 'no pollution grid yet');
  o.setView('services');
  assert.ok(services.visible && !traffic.visible);
  assert.equal(traffic.geometry.getAttribute('position'), undefined, 'released the traffic mesh');
  assert.equal(
    services.geometry.getAttribute('position').count,
    6,
    'a square lot is two triangles',
  );
  o.receive({ type: 'sidewalks', segments: new Float32Array([0, 0, 100, 0, 0, 3, -1, 0.5]) });
  o.setView('sidewalks');
  assert.ok(sidewalks.visible && !services.visible);
  const at = sidewalks.geometry.getAttribute('position');
  assert.equal(at.count, 6, 'only the side with people on it');
  const across = Array.from({ length: 6 }, (_, i) => at.getZ(i));
  assert.ok(
    across.every((y) => y < -3.5 && y > -6.5),
    'on the right of the road',
  );
  o.setView('land');
  assert.ok(!services.visible && !traffic.visible && !sidewalks.visible);
});

test('the schools view tints homes by school areas, schools by seats, and finds a school', () => {
  assert.equal(areaColor(SchoolArea.Primary | SchoolArea.High), SERVICES.served);
  assert.equal(areaColor(SchoolArea.High), SERVICES.short);
  assert.equal(areaColor(0), SERVICES.without);
  assert.equal(seatColor(60, 10), SERVICES.served);
  assert.equal(seatColor(60, 54), SERVICES.short, 'nearly full');
  assert.equal(seatColor(60, 60), SERVICES.without, 'full');
  // One school at (100, 50), 14 m half size, facing +x, standing as building 31.
  const schools = new Float32Array([100, 50, 14, 1, 0, 0, 60, 12, 31]);
  assert.equal(schoolAt(schools, 110, 60), 31);
  assert.equal(schoolAt(schools, 115, 50), null, 'past the site');
  const o = new DataOverlays();
  const [lots, roads] = o.schools.group.children;
  o.schools.set({
    schools,
    roads: new Float32Array([0, 0, 100, 0, 1]),
    homes: new Float32Array([1, 4, 0, 0, 10, 0, 10, 10, 0, 10]),
  });
  assert.equal(o.schools.at(100, 50), 31, 'clickable whether or not the view shows');
  assert.equal(lots.geometry.getAttribute('position'), undefined, 'nothing built yet');
  o.setView('schools');
  assert.equal(lots.geometry.getAttribute('position').count, 12, 'a home lot and the school site');
  assert.equal(roads.geometry.getAttribute('position').count, 6, 'one road quad');
  assert.ok(lots.visible && roads.visible);
  o.setView('traffic');
  assert.ok(!lots.visible && !roads.visible);
  assert.equal(roads.geometry.getAttribute('position'), undefined);
  assert.equal(o.schools.at(100, 50), 31);
});

test('the tax map runs red to green, is grey where nobody pays, and builds only while shown', () => {
  assert.equal(taxColor(0).getHex(), TAXES.low);
  assert.equal(taxColor(1).getHex(), TAXES.high);
  assert.equal(taxColor(-1).getHex(), TAXES.none);
  const o = new DataOverlays();
  const taxes = o.group.children.at(-3);
  o.setTaxes(new Float32Array([0.5, 4, 0, 0, 10, 0, 10, 10, 0, 10]));
  assert.equal(taxes.geometry.getAttribute('position'), undefined, 'hidden: nothing built');
  o.setView('taxes');
  assert.ok(taxes.visible);
  assert.equal(taxes.geometry.getAttribute('position').count, 6);
});

test('the busy places are darker, only while shown', () => {
  const o = new DataOverlays();
  const bustle = o.group.children.at(-1);
  const square = [4, 0, 0, 10, 0, 10, 10, 0, 10];
  o.receive({ type: 'bustle', lots: new Float32Array([0, ...square, 0.8, ...square]) });
  assert.equal(bustle.geometry.getAttribute('position'), undefined, 'hidden: nothing built');
  o.setView('bustle');
  assert.equal(bustle.geometry.getAttribute('position').count, 12);
  const color = bustle.geometry.getAttribute('color');
  assert.ok(color.getX(0) > color.getX(6));
});

test('the density map shows what each place carries, only while shown', () => {
  const o = new DataOverlays();
  const density = o.group.children.at(-2);
  o.receive({ type: 'density', lots: new Float32Array([3, 4, 0, 0, 10, 0, 10, 10, 0, 10]) });
  assert.equal(density.geometry.getAttribute('position'), undefined, 'hidden: nothing built');
  o.setView('density');
  assert.equal(density.geometry.getAttribute('position').count, 6);
});

test('the worker sends traffic once a real second and service gaps as the city changes', async () => {
  const w = await worker(300);
  w.ready();
  await w.init;
  const of = (type) => w.messages.filter((m) => m.type === type);
  assert.equal(of('traffic').length, 1, 'sent at start');
  assert.equal(of('services').length, 1);
  for (let i = 0; i < 50; i++) w.advance(101);
  const sent = of('traffic');
  assert.ok(sent.length >= 5 && sent.length <= 6, `about once a second: ${sent.length}`);
  const { segments } = sent.at(-1);
  assert.ok(segments.length > 0 && segments.length % TRAFFIC_STRIDE === 0, 'cars are driving');
  for (let i = 6; i < segments.length; i += TRAFFIC_STRIDE)
    assert.ok(segments[i] >= 0 && segments[i] <= 1);

  await w.send({ type: 'fillBlock', x: 50, y: 50, zone: 1 });
  for (let i = 0; i < 600; i++) w.advance(101);
  const { lots } = of('services').at(-1);
  let buildings = 0;
  for (let i = 0; i < lots.length; i += 2 + 2 * lots[i + 1]) {
    assert.ok(lots[i + 1] >= 3, 'a lot outline');
    buildings++;
  }
  assert.ok(buildings > 0, 'homes grew and report their services');
  const taxed = of('taxes').at(-1).lots;
  let paying = 0;
  for (let i = 0; i < taxed.length; i += 2 + 2 * taxed[i + 1]) {
    assert.ok(taxed[i] === -1 || (taxed[i] >= 0 && taxed[i] <= 1));
    paying += taxed[i] >= 0 ? 1 : 0;
  }
  assert.ok(paying > 0, 'residents pay');
});
