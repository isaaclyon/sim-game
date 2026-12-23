import assert from 'node:assert/strict';
import test from 'node:test';
import { STOP_LINE } from '../src/road-crossings.ts';
import { buildRoadMarkings } from '../src/road-markings.ts';

const STREET = 0;
const MAIN = 1;
const ALLEY = 2;

/** Paint quads as `{ x0, x1, z0, z1 }` bounds, for roads along +x. */
function quads(roads) {
  const mesh = buildRoadMarkings(new Float32Array(roads.flat()));
  // The arrows of one-way streets come last, as plain triangles.
  const count = (mesh.index.count - mesh.getAttribute('position').count) / 2;
  const p = mesh.toNonIndexed().getAttribute('position');
  const out = [];
  for (let i = 0; i < count * 6; i += 6) {
    const xs = [];
    const zs = [];
    for (let j = 0; j < 6; j++) {
      assert.equal(p.getY(i + j), 0);
      xs.push(p.getX(i + j));
      zs.push(p.getZ(i + j));
    }
    out.push({
      x0: Math.min(...xs),
      x1: Math.max(...xs),
      z0: Math.min(...zs),
      z1: Math.max(...zs),
    });
  }
  return out;
}
const lanesAt = (q) =>
  [...new Set(q.map((m) => Math.round(((m.z0 + m.z1) / 2) * 10) / 10))].sort((a, b) => a - b);

test('main roads get a solid double centre line, edge lines and dashed lane lines', () => {
  const q = quads([[0, 0, 100, 0, MAIN]]);
  assert.deepEqual(lanesAt(q), [-5.8, -3, -0.2, 0.2, 3, 5.8]);
  const dashed = q.filter((m) => m.x1 - m.x0 < 4);
  assert.deepEqual(lanesAt(dashed), [-3, 3]);
  for (const m of q)
    assert.ok(dashed.includes(m) || (m.x0 === 0 && m.x1 === 100), 'solid the whole way');
});

test('streets get one dashed centre line and alleys get no paint', () => {
  const q = quads([[0, 0, 100, 0, STREET]]);
  assert.deepEqual(lanesAt(q), [0]);
  assert.ok(q.length > 8 && q.length < 14, `${q.length} dashes`);
  const painted = q.reduce((s, m) => s + m.x1 - m.x0, 0);
  assert.ok(painted > 25 && painted < 45, 'about a third is paint');
  assert.equal(quads([[0, 0, 100, 0, ALLEY]]).length, 0);
});

test('bike lanes run unbroken along both sides, inside the kerb', () => {
  const q = quads([[0, 0, 100, 0, 7]]);
  assert.deepEqual(lanesAt(q), [-3.4, -2.7, 0, 2.8, 3.4]);
});

test('bus lanes run unbroken beside the kerbs, behind solid lines', () => {
  const q = quads([[0, 0, 100, 0, 8]]);
  assert.deepEqual(lanesAt(q), lanesAt(quads([[0, 0, 100, 0, MAIN]])).flatMap((o) =>
    Math.abs(o) > 5 ? [o] : []).concat([-4.3, -3, -0.2, 0.2, 3, 4.4]).sort((a, b) => a - b));
});

test('dashes keep their rhythm across the samples of one curve', () => {
  const whole = quads([[0, 0, 100, 0, STREET]]);
  const split = quads([
    [0, 0, 40, 0, STREET],
    [40, 0, 100, 0, STREET],
  ]);
  const painted = (q) => q.reduce((s, m) => s + m.x1 - m.x0, 0);
  assert.ok(Math.abs(painted(whole) - painted(split)) < 1e-4);
});

/** Roads of `[angle in degrees, class]` leaving the origin, 100 m each. */
const star = (...arms) =>
  arms.map(([deg, cls]) => {
    const a = (deg * Math.PI) / 180;
    return [0, 0, Math.round(Math.cos(a) * 100), Math.round(Math.sin(a) * 100), cls];
  });

test('at a T lines stop beside the opening and run on along the far kerb', () => {
  const roads = star([0, MAIN], [180, MAIN], [90, STREET]);
  const q = quads(roads);
  for (const m of q.filter((m) => m.z0 > -1 && m.z1 < 6))
    assert.ok(m.x1 < -6 || m.x0 > 6, `paint across the opening: ${JSON.stringify(m)}`);
  const far = q.filter((m) => m.z1 < -5.5);
  assert.ok(far.some((m) => m.x0 === 0) && far.some((m) => m.x1 === 0), 'far edge line whole');
  const side = q.filter((m) => m.z0 > 6 && m.x1 - m.x0 < 1 && m.x0 > -1 && m.x1 < 1);
  assert.ok(side.length && side.every((m) => m.z0 > 6.5), 'the side street stops at the kerb');
});

test('an alley leaves the middle of the street it joins alone', () => {
  const lane = (roads) => quads(roads).filter((m) => m.z0 > -1 && m.z1 < 1).length;
  const plain = star([0, STREET], [180, STREET]);
  assert.equal(lane(star([0, STREET], [180, STREET], [90, ALLEY])), lane(plain));
  assert.ok(lane(star([0, STREET], [180, STREET], [90, STREET])) < lane(plain));
});

test('two roads meeting end to end carry their paint on', () => {
  const q = quads(star([180, MAIN], [0, MAIN]));
  assert.ok(q.some((m) => m.x1 === 0) && q.some((m) => m.x0 === 0));
});

test('lit crossings get crosswalks where people cross and a stop line where cars wait', () => {
  const q = quads(star([0, MAIN], [180, MAIN], [90, STREET], [270, STREET]));
  const bar = (m) => Math.max(m.x1 - m.x0, m.z1 - m.z0);
  const bars = q.filter((m) => Math.abs(bar(m) - 2.4) < 0.01);
  // The sim's walkers go 5 m from a street's centreline and 7 m from a main road's.
  const over = (m) => (m.x0 < 5 && m.x1 > 5) || (m.x0 < -5 && m.x1 > -5);
  const along = (m) => (m.z0 < 7 && m.z1 > 7) || (m.z0 < -7 && m.z1 > -7);
  assert.equal(bars.filter(over).length, 20, 'two across the main road');
  assert.equal(bars.filter((m) => along(m) && !over(m)).length, 14, 'two across the street');
  assert.equal(bars.length, 34);
  const stops = q.filter((m) => m.x1 - m.x0 < 0.41 && m.z1 - m.z0 > 4);
  // Cars keep right, so eastbound ones (from -x) wait below the centreline.
  assert.deepEqual(
    stops.map((m) => [Math.round((m.x0 + m.x1) * 5) / 10, Math.sign(m.z0 + m.z1)]).sort(),
    [
      [-STOP_LINE, -1],
      [STOP_LINE, 1],
    ].sort(),
  );
  // Without a main road there are no lights, and no crosswalks.
  const quiet = quads(star([0, 0], [180, 0], [90, 0], [270, 0]));
  assert.ok(quiet.every((m) => m.x1 - m.x0 < 0.2 || m.z1 - m.z0 < 0.2));
});

test('nobody stops where a one-way street only leaves', () => {
  const stops = (cls) =>
    quads(star([0, MAIN], [180, MAIN], [90, cls], [270, STREET])).filter(
      (m) => m.z0 > 8.9 && m.z1 < 9.5 && m.x1 - m.x0 > 3,
    ).length;
  assert.deepEqual([stops(4), stops(5)], [0, 1]);
});

test('paint follows a junction on a curve, whatever pieces it arrives in', () => {
  // The first piece is shorter than the junction, so the next must be cut as well.
  const roads = star([180, MAIN], [90, STREET], [270, STREET]);
  roads.push([0, 0, 4, 0, MAIN], [4, 0, 8, 0, MAIN], [8, 0, 100, 0, MAIN]);
  const lines = quads(roads).filter((m) => m.x0 > 0 && m.z1 - m.z0 < 0.21 && m.x1 - m.x0 > 2.5);
  assert.ok(lines.length > 5 && lines.every((m) => m.x0 > STOP_LINE - 0.01));
});

test('bike lanes are carried over a junction they run straight through', () => {
  const green = (roads) =>
    quads(roads).filter((m) => Math.abs(m.z1 - m.z0 - 1.2) < 0.01 && Math.abs(m.x0) < 4).length;
  assert.ok(green(star([0, 7], [180, 7], [90, STREET], [270, STREET])) >= 6);
  assert.equal(green(star([0, 7], [180, STREET], [90, STREET], [270, STREET])), 0);
});

test('people on a pedestrian street get a crossing as wide as it over the road', () => {
  const q = quads(star([0, STREET], [180, STREET], [90, 6], [270, 6]));
  const bars = q.filter((m) => m.x0 < -3 && m.x1 > 3 && Math.abs(m.z0) < 4);
  assert.equal(bars.length, 7);
});

test('main road lines join inside a bend and run round the outside, on the asphalt', () => {
  for (const degrees of [15, -40, 65, 90, -90, 120]) {
    const a = (degrees * Math.PI) / 180;
    const [vx, vz] = [Math.cos(a), Math.sin(a)];
    const road = [
      [-100, 0, 0, 0, MAIN],
      [0, 0, vx * 100, vz * 100, MAIN],
    ];
    // The same bend however its two roads were drawn.
    const flip = ([ax, az, bx, bz, c]) => [bx, bz, ax, az, c];
    for (const roads of [road, [flip(road[0]), road[1]], [road[0], flip(road[1])]]) {
      const p = buildRoadMarkings(new Float32Array(roads.flat())).getAttribute('position');
      // Distance to each road's centre line, as a ray from the bend.
      const off = (x, z, ux, uz) =>
        x * ux + z * uz > 0 ? Math.abs(x * uz - z * ux) : Math.hypot(x, z);
      const edge = new Set();
      for (let i = 0; i < p.count; i++) {
        const [x, z] = [p.getX(i), p.getZ(i)];
        const near = Math.min(off(x, z, -1, 0), off(x, z, vx, vz));
        assert.ok(near < 6, `${degrees}°: paint ${near} m out is off the asphalt`);
        if (near > 5.65) edge.add(`${x.toFixed(3)},${z.toFixed(3)}`);
        else assert.ok(near < 3.2, `${degrees}°: an edge line ${near} m out crosses the lanes`);
      }
      assert.ok(edge.size >= 8, 'both edge lines are there');
    }
  }
});

test('one-way streets get a white line between their lanes and an arrow on each, the way cars go', () => {
  const noses = (cls) => {
    const p = buildRoadMarkings(new Float32Array([0, 0, 90, 0, cls]))
      .toNonIndexed()
      .getAttribute('position');
    // Arrow heads are the triangles whose last corner is the nose, on neither lane's edge.
    const heads = [];
    for (let i = 0; i < p.count; i += 3) {
      const [x, z] = [p.getX(i + 2), p.getZ(i + 2)];
      if (Math.abs(Math.abs(z) - 2) < 1e-4 && p.getX(i) === p.getX(i + 1))
        heads.push([Math.round(z), Math.sign(x - p.getX(i))]);
    }
    return heads.sort((a, b) => a[0] - b[0]);
  };
  const [OUT, BACK] = [4, 5];
  const both = (way) => [-2, -2, 2, 2].map((lane) => [lane, way]);
  assert.deepEqual(noses(OUT), both(1));
  assert.deepEqual(noses(BACK), both(-1));
});

test('a pedestrian street has pale bands across it and no lane paint', () => {
  const bands = quads([[0, 0, 60, 0, 6]]);
  const across = bands.filter((q) => q.z1 - q.z0 > 7);
  assert.equal(across.length, 10, 'one every 6 m');
  assert.equal(bands.length, 12, 'and one along each side');
});

test('the bands of a pedestrian street stay whole across the samples of a curve', () => {
  // Samples of 5.9 m cut most bands in two.
  const roads = [];
  for (let i = 0; i < 20; i++) roads.push([i * 5.9, 0, (i + 1) * 5.9, 0, 6]);
  const across = quads(roads).filter((q) => q.z1 - q.z0 > 7);
  const painted = across.reduce((sum, q) => sum + q.x1 - q.x0, 0);
  assert.ok(Math.abs(painted - 20 * 0.35) < 0.01, `${painted} m of bands`);
});
