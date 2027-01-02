import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { balesGeometry, stageOf } from '../src/scenery/crops.ts';
import { dress, dressAll } from '../src/seasons/dress.ts';
import { mistAt } from '../src/seasons/mist-map.ts';
import { conditions } from '../src/seasons/weather.ts';

const TEMPERATE = { warmth: 50, lushness: 60 };
/** The sim's calendar at clock hour `h` from the start of day 1. */
const at = (h, warm = false) => ({
  day: Math.floor(h / 24) + 1,
  secondOfDay: (h % 24) * 3600,
  year: (h / 48) % 4,
  warm,
});
const year = (from, to, climate = TEMPERATE, mode = 'auto') =>
  Array.from({ length: (to - from) * 4 }, (_, i) => conditions(at(from + i / 4), climate, mode));
const most = (list, key) => Math.max(...list.map((c) => c[key]));

test('each season looks like itself', () => {
  const noon = (season) => conditions(at(12), TEMPERATE, 'clear', season);
  const [spring, summer, autumn, winter] = ['spring', 'summer', 'autumn', 'winter'].map(noon);
  assert.ok(spring.blossom > 0.9 && spring.snow === 0);
  assert.ok(summer.blossom === 0 && summer.turn === 0 && summer.bare === 0);
  assert.ok(autumn.turn > 0.9 && autumn.bare < 0.2);
  assert.ok(winter.bare > 0.9 && winter.snow > 0.8);
});

test('snow falls and lies in winter only, and has gone by summer', () => {
  for (const start of [0, 192, 384, 576]) {
    const green = year(start + 48, start + 130);
    assert.equal(most(green, 'snowfall'), 0);
    assert.equal(most(green, 'snow'), 0);
    assert.ok(most(year(start + 144, start + 192), 'snow') > 0.5, `no white winter from ${start}`);
  }
  const hot = year(0, 384, { warmth: 90, lushness: 60 });
  assert.equal(most(hot, 'snow'), 0);
  assert.equal(most(hot, 'turn'), 0);
});

test('weather and snow never jump', () => {
  const list = year(0, 400);
  for (let i = 1; i < list.length; i++)
    for (const key of ['snow', 'wet', 'mist', 'overcast', 'bare', 'turn', 'blossom'])
      assert.ok(Math.abs(list[i][key] - list[i - 1][key]) <= 0.51, `${key} at hour ${i / 4}`);
});

test('no fog comes up in a desert unless the player holds it', () => {
  const desert = { warmth: 80, lushness: 10, forest: 30 };
  assert.ok(most(year(0, 192), 'mist') > 0.5);
  assert.equal(most(year(0, 768, desert), 'mist'), 0);
  assert.equal(conditions(at(12), desert, 'fog').mist, 1);
});

test('it stays dry by day when the sim fills the beaches', () => {
  for (let day = 0; day < 40; day++)
    for (let h = 8; h < 20; h++) assert.equal(conditions(at(day * 24 + h, true)).rain, 0);
  assert.ok(most(year(0, 192), 'rain') > 0.3);
});

test('a held kind of weather shows what it says', () => {
  const held = (mode, season = 'summer') => conditions(at(12), TEMPERATE, mode, season);
  assert.ok(held('rain').rain > 0.5 && held('rain').wet > 0.5);
  assert.ok(held('rain', 'winter').snowfall > 0.5 && held('rain', 'winter').rain === 0);
  assert.equal(held('fog').mist, 1);
  assert.ok(held('storm').storm && !held('clear').storm);
});

test('fields are harvested in autumn and lie ploughed after it', () => {
  const corners = [
    [0, 0],
    [120, 0],
    [120, 90],
    [0, 90],
  ];
  const field = (crop) => ({ crop, corners, core: corners, hedge: [] });
  assert.equal(stageOf(field('fieldWheat'), 2.6), 'baled');
  assert.equal(stageOf(field('fieldCrop'), 2.55), 'cut');
  for (const crop of ['fieldWheat', 'fieldCrop', 'fieldPlough'])
    assert.ok(['ploughed', 'sown'].includes(stageOf(field(crop), 3.6)), crop);
  // Winter's furrows are still there on the first day of spring.
  assert.equal(stageOf(field('fieldCrop'), 0), 'ploughed');
  const bales = (when) => balesGeometry([field('fieldWheat')], when).getAttribute('position').count;
  assert.ok(bales(2.6) > 0);
  assert.equal(bales(0.8), 0);
});

test('fog lies over rivers and valley floors, not over hills or the open sea', () => {
  const land = (water, sea, valley) => ({
    waterDistance: () => water,
    valley: () => valley,
    river: { seaAt: () => sea },
  });
  assert.equal(mistAt(land(0, 0, 0), 0, 0), 1);
  assert.ok(mistAt(land(900, 0, 1), 0, 0) > 0.5);
  assert.equal(mistAt(land(900, 0, 0), 0, 0), 0);
  assert.ok(mistAt(land(0, 1, 0), 0, 0) < 0.3);
});

test('materials learn the year once and keep what they did before', () => {
  const shader = () => ({
    uniforms: {},
    vertexShader: THREE.ShaderLib.lambert.vertexShader,
    fragmentShader: THREE.ShaderLib.lambert.fragmentShader,
  });
  const material = new THREE.MeshLambertMaterial();
  let own = 0;
  material.onBeforeCompile = () => own++;
  dress(material);
  const taught = material.onBeforeCompile;
  dress(material);
  assert.equal(material.onBeforeCompile, taught);
  const s = shader();
  material.onBeforeCompile(s);
  assert.equal(own, 1);
  assert.ok(s.uniforms.seasonSky && s.fragmentShader.includes('yearUp'));

  const group = new THREE.Group();
  group.userData.season = 'bare';
  const bare = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshLambertMaterial());
  const sign = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshBasicMaterial());
  const plain = sign.material.onBeforeCompile;
  group.add(bare, sign);
  const scene = new THREE.Group();
  scene.add(group);
  dressAll(scene);
  const t = shader();
  bare.material.onBeforeCompile(t);
  assert.ok(!t.fragmentShader.includes('yearNoise(yearAt.xz * 0.06)'), 'no snow on it');
  assert.ok(t.fragmentShader.includes('mistAt'));
  assert.equal(sign.material.onBeforeCompile, plain);
});
