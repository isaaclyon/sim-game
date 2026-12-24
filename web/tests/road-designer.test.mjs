import assert from 'node:assert/strict';
import test from 'node:test';

import { StripKind } from '../src/protocol-designs.ts';
import {
  barer,
  flip,
  freeName,
  insert,
  makeRoom,
  move,
  plainName,
  sameLayout,
  withoutWalks,
  withWalks,
} from '../src/ui/design-edits.ts';
import { tools } from './main-harness.mjs';

const { Car, Bus, Bike, Trees, Barrier, Sidewalk, Platform } = StripKind;
const strip = (kind, back = false, width = 30) => ({ kind, back, width });
const street = [strip(Car, true, 40), strip(Car, false, 40)];
/** Kinds left to right, `<` for lanes that run back. */
const said = (strips) => strips.map((s) => `${s.back ? '<' : ''}${s.kind}`).join(' ');

test('a new lane goes on the side of its direction, buses outside cars and bikes outside both', () => {
  const [bus, at] = insert(street, strip(Bus), null);
  assert.equal(said(bus), '<0 0 1');
  assert.equal(at, 2);
  const bikes = insert(bus, strip(Bike), null)[0];
  assert.equal(said(bikes), '<0 0 1 2');
  assert.equal(said(insert(bikes, strip(Car), null)[0]), '<0 0 0 1 2');
  assert.equal(said(insert(bikes, strip(Bike, true), null)[0]), '<2 <0 0 1 2');
  assert.equal(said(insert([strip(Car)], strip(Car, true), null)[0]), '<0 0');
});

test('what divides lanes stands between the directions, or right of the strip picked', () => {
  assert.equal(said(insert(street, strip(Trees), null)[0]), '<0 3 0');
  assert.equal(said(insert(street, strip(Barrier), 1)[0]), '<0 0 5');
  assert.equal(said(insert([strip(Car)], strip(Trees), null)[0]), '3 0');
});

test('a platform goes to the right of the inner bus lane, one for each way', () => {
  const buses = [strip(Car, true), strip(Bus, true), strip(Bus), strip(Car)];
  const one = insert(buses, strip(Platform), null)[0];
  assert.equal(said(one), '<0 <1 1 7 0');
  assert.equal(said(insert(one, strip(Platform), 0)[0]), '<0 7 <1 1 7 0');
});

test('a flipped lane crosses to the other side, and moving stops at the pavement', () => {
  const [flipped, at] = flip([...street, strip(Bus)], 2);
  assert.equal(said(flipped), '<1 <0 0');
  assert.equal(at, 0);
  assert.equal(said(move(street, 0, -1)[0]), '<0 0');
  assert.equal(said(move([...street, strip(Bike)], 2, 0)[0]), '2 <0 0');
  assert.equal(barer(flipped, Bus), false, 'the next bus lane goes where there is none');
  assert.equal(barer([strip(Car)], Car), true);
});

test('lanes wider than usual give way to a new strip, and none is squeezed below that', () => {
  const usual = (kind) => (kind === Trees ? 14 : 30);
  const wide = makeRoom([...street, strip(Car), strip(Trees, false, 14)], usual, 2);
  assert.equal(
    wide.reduce((sum, s) => sum + s.width, 0),
    120,
  );
  const full = [...Array(4)].map(() => strip(Car));
  assert.deepEqual(makeRoom([...full, strip(Trees, false, 14)], usual, 2).slice(0, 4), full);
  // A road that needs more ground than a main road may have as much as the widest.
  const roomy = [...Array(4)].map(() => strip(Car, false, 40));
  assert.deepEqual(makeRoom([...roomy, strip(Car)], usual, 2).slice(0, 4), roomy);
});

test('lanes stay between the sidewalks, which give way when the road fills up', () => {
  const walked = withWalks(street, 40);
  assert.equal(said(walked), '6 <0 0 6');
  assert.equal(withWalks(walked, 20), walked, 'they keep their widths');
  assert.deepEqual(withoutWalks(walked), street);
  assert.equal(said(insert(walked, strip(Trees), 3)[0]), '6 <0 0 3 6');
  assert.equal(said(insert(walked, strip(Bike, true), null)[0]), '6 <2 <0 0 6');
  assert.equal(said(move(walked, 1, 0)[0]), said(walked));
  assert.equal(said(move(walked, 2, 9)[0]), said(walked));
  assert.equal(move(walked, 0, 2)[0], walked, 'a sidewalk stays where it is');
  const usual = (kind) => (kind === Sidewalk ? 20 : 30);
  const fuller = makeRoom([...walked.slice(0, 3), strip(Car), walked[3]], usual, 2);
  // 11 m of lanes leave 2.5 m on either side.
  assert.deepEqual(
    fuller.map((s) => s.width),
    [24, 40, 40, 30, 24],
  );
});

test('names say what a road has and never repeat', () => {
  assert.equal(plainName({ main: true, strips: [...street, strip(Bus)] }), 'Main 2+1, bus');
  assert.equal(plainName({ main: false, strips: [strip(Car)] }), 'Street one-way 1');
  assert.equal(plainName({ main: false, strips: [] }), 'New street');
  assert.equal(plainName({ main: true, strips: [strip(Trees)] }), 'New main road');
  assert.equal(freeName('Elm', ['Elm', 'Elm 2']), 'Elm 3');
  assert.ok(!sameLayout({ main: true, strips: street }, { main: false, strips: street }));
});

const quote = (fault, more = {}) => ({
  ...{
    fault,
    strip: null,
    width: 8,
    room: 12,
    price: 18,
    upkeep: 0.18,
    notes: 0,
    pavement: 2,
    reach: 8,
    beyond: 0,
    turns: [],
  },
  ...more,
});
const pack = (main, hidden, strips) =>
  new Uint8Array([
    main,
    hidden,
    strips.length,
    ...strips.flatMap((s) => [s.kind, +s.back, s.width]),
  ]);

/** The street and its bus lane as the sim lays them out, centimetres. */
const sections = new Int16Array([550, 800, 800, 3, -550, -150, 250]);
const presetSections = new Int16Array([400, 600, 600, 0]);

// The ready-made roads are the sim's (`Sim.ready_designs`); one stands for them here.
const ready = {
  layouts: new Uint8Array([1, 0, 2, 0, 1, 32, 0, 0, 32]),
  names: ['Test avenue'],
};

test('a design is composed, refused, saved and drawn, and stands on the road board', async () => {
  const t = await tools();
  const layouts = [pack(0, 0, street), ...Array(8).fill(new Uint8Array())];
  const widths = new Uint8Array([
    28, 30, 50, 28, 30, 40, 10, 14, 24, 10, 14, 40, 6, 10, 40, 4, 4, 10, 20, 20, 60,
  ]);
  t.reply({ type: 'presetDesigns', layouts, widths, sections: presetSections, ready });
  t.pressId('category-roads');
  t.pressId('design-road');
  const screen = t.elements['road-designer'];
  assert.ok(!screen.hidden);
  const asked = () => t.messages.findLast((m) => m.type === 'quoteDesign');
  const answer = (q) => t.reply({ type: 'designQuote', quote: q, revision: asked().revision });
  t.pressId('add-bus');
  assert.equal(said(asked().layout.strips), '<0 0 1');
  answer(quote(2, { width: 12.4 }));
  const save = t.elements['design-save'];
  assert.ok(save.disabled);
  assert.match(screen.textContent, /Too wide: 12\.4 of 12 m/);
  answer(quote(13, { strip: 0, beyond: 2 }));
  assert.match(screen.textContent, /left sidewalk ends 2 m too far out: a road reaches 8 m/);
  answer(quote(0));
  assert.ok(!save.disabled);
  assert.match(screen.textContent, /\$18\.00 a metre/);

  t.pressId('design-save');
  const saved = t.messages.at(-1);
  assert.equal(saved.type, 'saveDesign');
  assert.equal(saved.name, 'Street 2+1, bus');
  t.reply({
    type: 'designs',
    layouts: pack(0, 0, saved.layout.strips),
    names: [saved.name],
    sections,
  });
  t.reply({ type: 'designSaved', class: 16 });
  assert.ok(screen.hidden);
  assert.equal(t.elements['own-road-16'].attributes['aria-pressed'], 'true');
  t.click(0, 0);
  t.click(100, 0);
  assert.equal(t.messages.findLast((m) => m.type === 'buildRoad').class, 16);

  t.reply({
    type: 'designs',
    layouts: pack(0, 1, saved.layout.strips),
    names: [saved.name],
    sections,
  });
  assert.ok(!t.elements['build-menu'].querySelector('#own-road-16'), 'off the board once hidden');
});

test('starting again keeps a typed name, one step takes it back, and Enter in the name saves', async () => {
  const t = await tools();
  const main = [strip(Car, true), strip(Car, true), strip(Car), strip(Car)];
  const layouts = [pack(0, 0, street), pack(1, 0, main), ...Array(7).fill(new Uint8Array())];
  t.reply({
    type: 'presetDesigns',
    layouts,
    widths: new Uint8Array(21).fill(30),
    sections: presetSections,
    ready,
  });
  t.pressId('category-roads');
  t.pressId('design-road');
  const { 'design-name': name, 'design-back': back } = t.elements;
  const asked = () => t.messages.findLast((m) => m.type === 'quoteDesign');
  const tiles = () => t.elements['road-designer'].querySelectorAll('.tile');
  assert.ok(back.hidden, 'nothing to put back yet');
  t.pressId('add-car');
  name.value = 'Elm';
  tiles()[1].onclick();
  assert.equal(said(asked().layout.strips), '<0 <0 0 0');
  assert.equal(name.value, 'Elm');
  assert.ok(!back.hidden);
  t.key('z', { ctrlKey: true });
  assert.equal(said(asked().layout.strips), '<0 0 0');
  assert.equal(name.value, 'Elm');
  assert.ok(back.hidden);
  assert.ok(!t.messages.some((m) => m.type === 'undo'), 'the town is left alone');

  const enter = () => name.onkeydown({ key: 'Enter' });
  t.reply({ type: 'designQuote', quote: quote(2), revision: asked().revision });
  enter();
  assert.ok(!t.messages.some((m) => m.type === 'saveDesign'), 'not while it is no road');
  t.reply({ type: 'designQuote', quote: quote(0), revision: asked().revision });
  enter();
  assert.equal(t.messages.at(-1).name, 'Elm');
});
