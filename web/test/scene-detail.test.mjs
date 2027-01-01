import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { BuildingLayer } from '../src/building-kit/layer.ts';
import { LotLayer } from '../src/lot-scenery/layer.ts';
import { createSimScene } from '../src/scene.ts';
import { PointTiles, SceneDetail } from '../src/scene-detail.ts';
import { Clearance } from '../src/scenery/clearance.ts';
import { TreeLayer } from '../src/scenery/trees.ts';
import { StreetlightLayer } from '../src/streetlights.ts';

function setup() {
  const scene = createSimScene();
  const camera = new THREE.PerspectiveCamera(90, 1, 1, 20000);
  const sun = new THREE.DirectionalLight();
  scene.add(sun, sun.target);
  const detail = new SceneDetail();
  function look(d, h = 1000) {
    camera.position.set(0, 0, d);
    detail.update(scene, camera, sun, h);
  }
  return { detail, look, sun };
}

test('detail follows projected size in the reflected scene, with a stable transition band', () => {
  const { detail, look } = setup();
  const box = new THREE.Box3(new THREE.Vector3(-1, 0, 200), new THREE.Vector3(1, 10, 205));
  look(200);
  assert.equal(detail.level(box), 'near');
  look(550);
  assert.equal(detail.level(box, 'near'), 'near');
  assert.equal(detail.level(box, 'far'), 'far');
  look(850);
  assert.equal(detail.level(box, 'near'), 'far');
  look(850, 2000);
  assert.equal(detail.level(box, 'far'), 'near');
  look(-500);
  assert.equal(detail.level(box, 'near'), 'out');
});

test('a caster outside the eye remains resident only while the sun needs it', () => {
  const { detail, look, sun } = setup();
  const box = new THREE.Box3(new THREE.Vector3(995, 0, -3), new THREE.Vector3(1005, 5, 3));
  sun.position.set(1000, 100, 1);
  sun.target.position.set(1000, 0, 0);
  sun.castShadow = true;
  look(100);
  assert.equal(detail.level(box), 'far');
  assert.equal(detail.level(box, undefined, false), 'out');
  sun.castShadow = false;
  look(100);
  assert.equal(detail.level(box, 'far'), 'out');
});

test('point batches only repack changed levels and release an old batch on an empty edit', () => {
  const tiles = new PointTiles();
  tiles.add(17, 50, 0);
  tiles.add(22, 1100, 20);
  let first = 'near';
  const view = { level: (b) => (b.min.x < 100 ? first : 'far'), canRefine: () => true };
  const changes = [];
  const update = () => tiles.update(view, (ids, far) => changes.push([ids, far]));
  update();
  update();
  assert.deepEqual(changes.splice(0), [
    [[17], false],
    [[22], true],
  ]);
  first = 'out';
  update();
  assert.deepEqual(changes.splice(0), [[[], false]]);
  tiles.clear();
  update();
  assert.deepEqual(changes, [
    [[], false],
    [[], true],
  ]);
});

test('repacking a point cell after an edit preserves its level within the transition band', () => {
  const tiles = new PointTiles();
  const draws = [];
  const draw = (indices, far) => {
    if (indices.length) draws.push({ indices, far });
  };
  const view = { level: (_box, previous) => previous ?? 'far', canRefine: () => true };
  tiles.add(1, 10, 10);
  tiles.update(undefined, draw);
  tiles.clear();
  tiles.add(2, 10, 10);
  tiles.add(3, 1500, 10);
  tiles.update(view, draw);
  assert.deepEqual(draws, [
    { indices: [1], far: false },
    { indices: [2], far: false },
    { indices: [3], far: true },
  ]);
});

const house = new Float32Array([1, 8, 0, 0, 1, 4, 5, 5, 17, 5, 17, 15, 5, 15]);
const lot = new Float32Array([4, 0, 0, 28, 0, 28, 40, 0, 40]);

test('trim can wait for a frame; picking, eviction and returning with new IDs cannot', () => {
  let level = 'far',
    ready = false;
  const view = { level: () => level, canRefine: () => ready };
  const layer = new BuildingLayer(new THREE.MeshBasicMaterial(), undefined, view);
  const ray = new THREE.Raycaster(new THREE.Vector3(10, 100, 10), new THREE.Vector3(0, -1, 0));
  const mesh = () => layer.group.children[0];
  layer.update(house, new Uint32Array([73]));
  const far = mesh().geometry;
  const reduced = far.index.count;
  assert.equal(layer.pick(ray), 73);
  level = 'near';
  layer.select();
  assert.equal(mesh().geometry, far);
  ready = true;
  layer.select();
  const full = mesh().geometry;
  assert.ok(full.index.count > reduced);
  let disposed = 0;
  full.addEventListener('dispose', () => disposed++);
  ready = false;
  level = 'out';
  layer.select();
  assert.equal(disposed, 1);
  assert.equal(mesh().visible, false);
  assert.equal(layer.pick(ray), null);
  layer.update(house, new Uint32Array([6]));
  level = 'far';
  layer.select();
  assert.equal(layer.pick(ray), 6);
  layer.restore();
  assert.equal(mesh().geometry.index.count, reduced);
  assert.equal(layer.pick(ray), 6);
});

test('lots keep their ground at distance and restore their props when revisited', () => {
  const clearance = new Clearance();
  clearance.setLots(lot);
  const layer = new LotLayer(clearance);
  layer.setBuildings(house);
  const draw = (level) => layer.update({ level: () => level, canRefine: () => true });
  const meshes = () => layer.group.children[0].children;
  draw('near');
  const counts = meshes().map((m) => m.geometry.attributes.position.count);
  assert.ok(counts.length > 1);
  draw('far');
  const props = counts[1];
  const lacksProps = () =>
    meshes().every((m) => m.geometry.attributes.position.count < props) && meshes().length <= 2;
  assert.ok(lacksProps(), 'only the ground and simpler trees');
  assert.ok(meshes()[0].geometry.attributes.position.count >= 4);
  layer.restore();
  assert.ok(lacksProps());
  draw('out');
  assert.equal(layer.group.children.length, 0);
  layer.update({ level: () => 'near', canRefine: () => false });
  assert.ok(lacksProps(), 'ground appears even when the prop budget is exhausted');
  draw('near');
  assert.deepEqual(
    meshes().map((m) => m.geometry.attributes.position.count),
    counts,
  );
});

test('distant trees drop trunks and a conifer tier, but keep both kinds of crown', () => {
  const trees = [
    { x: 10, y: 20, scale: 1, kind: 'round' },
    { x: 30, y: 40, scale: 1, kind: 'conifer' },
  ];
  const draw = (far) => {
    const layer = new TreeLayer(far);
    layer.set(trees);
    return layer.group.children;
  };
  const [trunk, conifer, crown] = draw(false);
  const [base, tip, distant] = draw(true);
  assert.ok(trunk.visible && !base.visible);
  assert.equal(conifer.geometry.instanceCount, 2);
  assert.equal(tip.geometry.instanceCount, 1);
  assert.equal(distant.count, 1);
  assert.ok(distant.geometry.attributes.position.count < crown.geometry.attributes.position.count);
});

test('distant streetlights retain a lens and a smaller night pool at every placement', () => {
  const layer = new StreetlightLayer(new THREE.MeshLambertMaterial());
  const view = { level: () => 'far', canRefine: () => true };
  layer.set(new Float32Array([0, 0, 300, 0, 0]));
  const [posts, pools, , markers, glow] = layer.group.children;
  const count = posts.count;
  assert.ok(count > 0);
  layer.update(1, view);
  assert.equal(posts.count, 0);
  assert.equal(markers.count, count);
  assert.equal(glow.count, count);
  assert.ok(glow.visible);
  assert.equal(glow.instanceMatrix, markers.instanceMatrix);
  assert.ok(glow.geometry.attributes.position.count < pools.geometry.attributes.position.count);
  assert.ok(markers.geometry.index.count < posts.geometry.index.count);
  assert.ok(markers.geometry.attributes.nightEmission.array.some(Boolean));
  layer.update(0, view);
  assert.equal(glow.visible, false);
});
