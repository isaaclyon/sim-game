import assert from 'node:assert/strict';
import test from 'node:test';
import { Sim } from '../src/pkg/sim_wasm.js';
import { paintCrossings } from '../src/road-crossings.ts';
import { lookOf, setDesigns } from '../src/road-designs.ts';
import { buildRoadGeometry } from '../src/road-geometry.ts';
import { setMouths } from '../src/road-junctions.ts';
import { paintTapers } from '../src/road-tapers.ts';
import { beyond, roadHalfWidth, roadKerb } from '../src/road-widths.ts';

test('the page lays roads out where the sim says, whichever way a design runs', () => {
  assert.deepEqual([roadHalfWidth(0), roadKerb(0)], [4, 6]);
  assert.deepEqual([roadHalfWidth(8), roadKerb(8)], [6, 8]);
  const sim = new Sim(1, 3, 3);
  sim.unlock_all();
  // A bike lane and a lane back, trees, a lane and a bus lane on.
  const strips = [2, 1, 14, 0, 1, 28, 3, 0, 14, 0, 0, 30, 1, 0, 30];
  const cls = sim.save_design('Elm', true, new Uint8Array(strips));
  setDesigns({
    layouts: sim.designs(),
    names: sim.design_names(),
    sections: sim.design_sections(),
  });
  assert.deepEqual([roadHalfWidth(cls), roadKerb(cls)], [5.8, 8]);
  const edges = (c) => lookOf(c).strips.map((s) => s.left.toFixed(1));
  assert.deepEqual(edges(cls), ['5.8', '4.4', '1.6', '0.2', '-2.8']);
  assert.deepEqual(edges(cls + 1), ['5.8', '2.8', '-0.2', '-1.6', '-4.4']);
  assert.deepEqual(
    lookOf(cls + 1).strips.map((s) => s.back),
    [true, true, false, false, false],
  );
});

test('each sidewalk is as wide as its design says, on its own side', () => {
  const sim = new Sim(1, 3, 3);
  sim.unlock_all();
  const strips = [6, 0, 20, 0, 1, 28, 0, 0, 28, 6, 0, 50];
  const cls = sim.save_design('Elm', false, new Uint8Array(strips));
  setDesigns({
    layouts: sim.designs(),
    names: sim.design_names(),
    sections: sim.design_sections(),
  });
  const pavements = (c) => [true, false].map((left) => beyond(c, 2, left).toFixed(1));
  assert.deepEqual(pavements(cls), ['4.8', '7.8']);
  assert.deepEqual(pavements(cls + 1), ['7.8', '4.8']);
  assert.equal(roadKerb(cls), 7.8);
  assert.equal(lookOf(cls).strips.length, 2, 'only lanes lie on the asphalt');
  // The pavement of a road drawn east: sim +y is on its left.
  const z = buildRoadGeometry(new Float32Array([0, 0, 50, 0, cls]), 2).getAttribute('position');
  const across = Array.from({ length: z.count }, (_, i) => z.getZ(i));
  assert.ok(Math.abs(Math.max(...across) - 4.8) < 1e-5);
  assert.ok(Math.abs(Math.min(...across) + 7.8) < 1e-5);
});

test('every arm of a crossing of two avenues has a stop line, however sharp the angle', () => {
  const sim = new Sim(1, 12, 12);
  sim.unlock_all();
  const [main, , n] = Sim.ready_designs();
  const cls = sim.save_design('Avenue', main === 1, Sim.ready_designs().slice(3, 3 + 3 * n));
  setDesigns({
    layouts: sim.designs(),
    names: sim.design_names(),
    sections: sim.design_sections(),
  });
  for (const degrees of [45, 90, 135]) {
    const a = (degrees * Math.PI) / 180;
    const [x, y] = [200 * Math.cos(a), 200 * Math.sin(a)];
    const arms = [
      [200, 0],
      [x, y],
      [-200, 0],
      [-x, -y],
    ];
    const segments = new Float32Array(arms.flatMap((to) => [0, 0, ...to, cls]));
    // As the sim has them: half of each road over the sine of the angle, and the slant.
    const mouth = (13.6 + 13.6 * Math.abs(Math.cos(a))) / Math.sin(a);
    setMouths(segments, new Float32Array(arms.flatMap(() => [mouth, 0])));
    let lines = 0;
    paintCrossings(segments, ([p, , q]) => {
      // Lying across three lanes of 3.2 m but for 0.3 m at both ends, just past the mouth.
      const far = Math.hypot((p[0] + q[0]) / 2, (p[1] + q[1]) / 2);
      if (Math.abs(Math.hypot(p[0] - q[0], p[1] - q[1]) - 9) < 0.1 && far > mouth) lines++;
    });
    assert.equal(lines, 4, `${degrees} degrees`);
  }
});

test('paint of an avenue runs into that of a narrower road', () => {
  const sim = new Sim(1, 12, 12);
  sim.unlock_all();
  const [main, , n] = Sim.ready_designs();
  const cls = sim.save_design('Avenue', main === 1, Sim.ready_designs().slice(3, 3 + 3 * n));
  setDesigns({
    layouts: sim.designs(),
    names: sim.design_names(),
    sections: sim.design_sections(),
  });
  // Drawn towards the joint and away from it.
  for (const road of [
    [0, 0, 200, 0, 1],
    [200, 0, 0, 0, 1],
  ]) {
    const segments = new Float32Array([-200, 0, 0, 0, cls, ...road]);
    const sloping = [];
    paintTapers(segments, ([a, b, c, d]) => {
      const mid = (p, q) => [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2].map((v) => v.toFixed(1));
      sloping.push([...mid(a, c), ...mid(b, d)].join());
    });
    // 4.6 m wider each side, over five metres for each of them.
    const half = Math.abs(lookOf(cls).half - 6) * 5;
    const [edge, end] = [(lookOf(cls).half - 0.2).toFixed(1), half.toFixed(1)];
    const wanted = [
      `0.0,-${edge},${end},-5.8`,
      `0.0,${edge},${end},5.8`,
      `0.0,-1.0,${end},-0.2`,
      `0.0,1.0,${end},0.2`,
    ];
    assert.deepEqual(sloping.toSorted(), wanted.toSorted());
  }
});
