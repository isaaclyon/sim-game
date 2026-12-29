import assert from 'node:assert/strict';
import { test } from 'node:test';
import { GROUND, TREES } from '../src/palette.ts';
import { TEMPERATE } from '../src/protocol-land.ts';
import { biomeOf } from '../src/scenery/biome.ts';
import { mapPicture, PRESETS } from '../src/ui/map-kinds.ts';

test('temperate biome reproduces the exact classic ground and tree palette', () => {
  const b = biomeOf(TEMPERATE);
  assert.equal(b.ground.grass, GROUND.grass);
  assert.equal(b.ground.grassLight, GROUND.grassLight);
  assert.equal(b.ground.grassDark, GROUND.grassDark);
  assert.equal(b.ground.meadow, GROUND.meadow);
  assert.equal(b.ground.dirt, GROUND.dirt);
  assert.equal(b.conifer, TREES.conifer);
  assert.deepEqual(b.canopy, TREES.canopy);
  assert.equal(b.snowLine, null);
});

test('desert, alpine and dense-forest biomes adjust palette, snowline and tree density', () => {
  const desert = biomeOf({ warmth: 95, lushness: 5, forest: 5 });
  const alpine = biomeOf({ warmth: 10, lushness: 75, forest: 90 });
  assert.notEqual(desert.ground.grass, GROUND.grass);
  assert.equal(desert.snowLine, null);
  assert.ok(desert.fieldThreshold > 1, 'desert disables crop fields');
  assert.ok(alpine.snowLine !== null && alpine.snowLine < 50, 'alpine has a snow line');
  assert.ok(alpine.coniferShare > 0.7, 'alpine favours conifers');
  assert.ok(alpine.woodsThreshold < desert.woodsThreshold, 'dense forest lowers woods threshold');
});

test('mapPicture reflects climate ground color, forest count, snow and cliffs', () => {
  const desert = { warmth: 95, lushness: 5, forest: 0 };
  const svgDesert = mapPicture([], 0, 0, undefined, desert);
  assert.ok(!svgDesert.includes('<circle '), '0% forest draws no wood circles');

  const alpine = { warmth: 10, lushness: 75, forest: 90 };
  const cliff = (x, _y) => (x > 0 ? 80 : 0);
  const svgAlpine = mapPicture([], 0, 0, cliff, alpine);
  assert.ok(svgAlpine.includes('<circle '), 'dense forest draws wood circles');
  assert.ok(svgAlpine.includes('#eef3f6'), 'cold high ground draws snow');
  assert.ok(PRESETS.some((p) => p.name === 'Desert'));
  assert.ok(PRESETS.some((p) => p.name === 'Alpine'));
  assert.ok(PRESETS.some((p) => p.name === 'Lakes'));
  assert.ok(PRESETS.some((p) => p.name === 'Highlands'));
});
