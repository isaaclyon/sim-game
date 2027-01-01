import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { standOnLand } from '../src/building-kit/stand.ts';
import { drape, lift, liftedWith } from '../src/drape.ts';
import { Lighting } from '../src/lighting.ts';
import { ParkLayer } from '../src/park-layer.ts';
import { ParkingOverlay } from '../src/parking-overlay.ts';
import { liftAt, meetLand, setRelief, summit, wildLift } from '../src/relief.ts';
import { biomeOf } from '../src/scenery/biome.ts';
import { groundMaterial, groundPlane } from '../src/scenery/terrain.ts';
import { SchoolLayer } from '../src/school-layer.ts';
import { subdivide } from '../src/subdivide.ts';

/** A map 320 m square in cells of 16 m that climbs 1 m in 10 to the east, with a river at x = 0. */
const N = 21;
function slope() {
  const cm = new Int16Array(N * N);
  for (let k = 0; k < cm.length; k++) cm[k] = k % N === 0 ? -400 : (k % N) * 160;
  setRelief(cm, [100, -50, 420, 270]);
}
const flat = () => setRelief(new Int16Array(), []);
const near = (a, b, by = 0.05) => assert.ok(Math.abs(a - b) < by, `${a} is not ${b}`);

test('the page finds the height of the land between its grid points and past its edge', () => {
  slope();
  near(summit(), 32);
  near(liftAt(100, 0), 0);
  near(liftAt(260, 0), 16);
  near(liftAt(268, 13), 16.8);
  near(liftAt(420 + 5000, 0), 0);
  flat();
  assert.equal(liftAt(260, 0), 0);
});

test('the ground makes room for a road in a dip that its triangle bridges', () => {
  slope();
  const [x, y, even] = groundPlane([200, 0], [240, 0], [200, 40]);
  near(x, 0.1);
  near(y, 0);
  const cm = new Int16Array(N * N);
  for (let k = 0; k < cm.length; k++) cm[k] = Math.abs((k % N) - 10) * 160;
  setRelief(cm, [100, -50, 420, 270]);
  // The dip's bottom is at x = 260, two metres below the triangle's edge.
  const [across, , dip] = groundPlane([240, 0], [280, 0], [260, 40]);
  near(across, 0);
  near(dip - even, 2);
  flat();
});

test('a ray meets the side of the hill, not the plain under it', () => {
  slope();
  const down = new THREE.Ray(new THREE.Vector3(260, 200, 0), new THREE.Vector3(0, -1, 0));
  near(meetLand(down).y, 16);
  const across = new THREE.Ray(new THREE.Vector3(120, 20, 0), new THREE.Vector3(1, 0, 0));
  near(meetLand(across).x, 300, 0.2);
  assert.equal(
    meetLand(new THREE.Ray(new THREE.Vector3(260, 60, 0), new THREE.Vector3(0, 1, 0))),
    null,
  );
  flat();
  assert.equal(meetLand(down).y, 0);
});

test('long triangles are cut up without holes or changed colours', () => {
  const g = new THREE.BufferGeometry();
  g.setAttribute(
    'position',
    new THREE.Float32BufferAttribute([0, 0, 0, 300, 0, 0, 300, 0, 10, 0, 0, 10, 0, 1, 0], 3),
  );
  g.setAttribute(
    'color',
    new THREE.Float32BufferAttribute([0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0], 3),
  );
  g.setIndex([0, 1, 2, 0, 2, 3]);
  subdivide(g);
  const [p, c, index] = [g.getAttribute('position'), g.getAttribute('color'), g.index.array];
  let area = 0;
  for (let i = 0; i < index.length; i += 3) {
    const [a, b, d] = [0, 1, 2].map((k) =>
      new THREE.Vector3().fromBufferAttribute(p, index[i + k]),
    );
    area += b.clone().sub(a).cross(d.clone().sub(a)).length() / 2;
    for (const [u, v] of [
      [a, b],
      [b, d],
      [d, a],
    ])
      assert.ok(u.distanceTo(v) <= 40);
  }
  near(area, 3000);
  for (let i = 0; i < p.count; i++) near(c.getX(i), p.getX(i) / 300, 1e-4);
});

test('a building stands level on the high side of its lot and reaches down to the low side', () => {
  slope();
  const g = new THREE.BoxGeometry(10, 8, 10).translate(265, 4, 5);
  g.clearGroups();
  g.addGroup(0, g.index.count, 0);
  standOnLand(g, new Float32Array([1, 8, 0, 0, 0, 4, 260, 0, 270, 0, 270, 10, 260, 10]));
  g.computeBoundingBox();
  near(g.boundingBox.max.y, 17 + 8);
  near(g.boundingBox.min.y, 16 - 0.4);
  flat();
});

test('a model with a place of its own moves up once, on a base; a flat map moves nothing', () => {
  const scene = new THREE.Scene();
  const plant = new THREE.Group().add(
    new THREE.Mesh(new THREE.BoxGeometry(20, 6, 20).translate(0, 3, 0)),
  );
  plant.position.set(260, 0, 0);
  scene.add(plant);
  drape(scene);
  assert.equal(plant.position.y, 0);
  slope();
  drape(scene);
  drape(scene);
  near(plant.position.y, 17);
  assert.equal(plant.children.length, 2);
  assert.ok(new THREE.Box3().setFromObject(plant).min.y < 15);
  flat();
});

test('a diagonal school keeps its foundation inside its site on a slope', () => {
  slope();
  const schools = new SchoolLayer();
  schools.set(new Float32Array([0, 260, 0, 14, Math.SQRT1_2, Math.SQRT1_2]));
  drape(schools.group);
  const school = schools.group.children[0];
  const base = school.children[1].geometry.parameters;
  near(base.width, 28);
  near(base.depth, 28);
  near(school.position.y, 16 + 1.4 * Math.SQRT2);
  flat();
});

test('parks are clicked where they are drawn, up the hill', () => {
  const parks = new ParkLayer(new THREE.MeshLambertMaterial());
  parks.set(new Float32Array([1, 400, 0, 20, 0, 1]), new Uint32Array([7]));
  const along = (y) => {
    const ray = new THREE.Raycaster(
      new THREE.Vector3(200, y, 0),
      new THREE.Vector3(1, -0.004, 0).normalize(),
    );
    return parks.hit(ray)?.id;
  };
  flat();
  assert.equal(along(1), 7);
  slope();
  assert.equal(along(1), undefined);
  assert.equal(along(31), 7);
  flat();
});

test('a copy of a lifted material is lifted once', () => {
  const original = new THREE.MeshLambertMaterial();
  lift(original);
  const copy = original.clone();
  copy.customProgramCacheKey = original.customProgramCacheKey;
  copy.onBeforeCompile = (shader, renderer) => original.onBeforeCompile(shader, renderer);
  liftedWith(copy, original);
  lift(copy);
  const shader = { uniforms: {}, vertexShader: THREE.ShaderLib.lambert.vertexShader };
  copy.onBeforeCompile(shader);
  assert.equal(shader.vertexShader.split('float landLift(').length, 2);
  assert.equal(copy.customProgramCacheKey(), original.customProgramCacheKey());
});

test('a long kerb that fills up changes colour all along', () => {
  slope();
  const overlay = new ParkingOverlay();
  const scene = new THREE.Scene().add(overlay.mesh);
  overlay.update(new Float32Array([120, 0, 320, 0, 0, 10]), []);
  drape(scene);
  overlay.recolor({ garageUse: [], lotUse: [], curbUse: [10], pressure: [0] });
  const c = overlay.mesh.geometry.getAttribute('color');
  assert.ok(c.count > 4);
  for (let i = 0; i < c.count; i++) near(c.getX(i), c.getX(0), 1e-5);
  assert.ok(c.getX(0) > c.getY(0), 'red');
  flat();
});

test('a long draft line bends with the land and keeps its dashes', () => {
  slope();
  const points = [new THREE.Vector3(120, 0.1, 0), new THREE.Vector3(320, 0.1, 0)];
  const line = new THREE.LineSegments(
    new THREE.BufferGeometry().setFromPoints(points),
    new THREE.LineDashedMaterial(),
  );
  line.computeLineDistances();
  drape(new THREE.Scene().add(line));
  const p = line.geometry.getAttribute('position');
  assert.equal(p.count, 10);
  assert.equal(line.geometry.getAttribute('lineDistance').count, 10);
  near(p.getX(9), 320);
  flat();
});

test('the sun shines at the ground it is aimed at, not above it', () => {
  slope();
  const scene = new THREE.Scene();
  const { sun } = new Lighting(scene);
  sun.target.position.set(300, 20, 0);
  drape(scene);
  assert.equal(sun.target.position.y, 20);
  flat();
});

test('lifted materials with shaders of their own never share a compiled one', () => {
  const [plain, ground, hilly] = [
    new THREE.MeshLambertMaterial(),
    groundMaterial(),
    groundMaterial(biomeOf()),
  ];
  for (const m of [plain, ground, hilly]) lift(m);
  assert.equal(new Set([plain, ground, hilly].map((m) => m.customProgramCacheKey())).size, 3);
});

test('the land runs on past the map without a step, on the finest grid that holds a point', () => {
  const cm = new Int16Array(N * N).fill(5000);
  // A coarse grid all round, 80 m high, and a finer one inside it that starts as high as the map.
  const grid = (x0, cell, n) => [x0, x0, cell, n, n];
  const beyond = {
    frames: new Float32Array([...grid(-8000, 1000, 17), ...grid(-320, 40, 25)]),
    heights: new Int16Array(17 * 17 + 25 * 25).fill(800, 0, 17 * 17).fill(500, 17 * 17),
    water: new Float32Array(),
  };
  setRelief(cm, [0, 0, 320, 320], beyond, 1000);
  near(liftAt(160, 160), 50);
  near(liftAt(322, 160), 50);
  near(liftAt(600, 160), 50);
  near(liftAt(1200, 160), 80);
  near(wildLift(-30000, -4000), 80);
  setRelief(cm, [0, 0, 320, 320]);
  near(wildLift(-5000, 160), 0);
  flat();
});
