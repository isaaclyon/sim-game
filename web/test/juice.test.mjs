import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { PREVIEW_REFUSED_COLOR, ToolPreview } from '../src/tool-preview.ts';
import { FLASH_SECONDS, ZoneOverlay } from '../src/zone-overlay.ts';

test('painted cells flash a lighter shade, then fade to the plain tint', () => {
  const overlay = new ZoneOverlay();
  const layout = [0, 0, 8, 3, 1];
  overlay.setZones(new Uint8Array([1, 0, 0]), layout, 0);
  assert.equal(overlay.group.children.length, 1, "a city's first zones do not flash");
  overlay.setZones(new Uint8Array([1, 0, 0]), layout, 1);
  assert.equal(overlay.group.children.length, 1, 'an unchanged grid does not flash');

  overlay.setZones(new Uint8Array([1, 3, 0]), layout, 2);
  const flash = overlay.group.children[1];
  assert.equal(flash.visible, true);
  const texels = flash.material.map.image.data;
  assert.deepEqual([...texels], [0, 4, 0], 'unchanged cells stay plain; the new zone flashes');
  const shader = { uniforms: {}, fragmentShader: '#include <map_fragment>' };
  flash.material.onBeforeCompile(shader);
  const tints = shader.uniforms.zoneTints.value;
  assert.equal(tints[0].w, 0);
  assert.equal(tints[texels[1]].w, 1);
  assert.ok(tints[texels[1]].x > 0.5, 'lighter than the commercial tint');
  overlay.setZones(new Uint8Array([0, 3, 0]), layout, 2);
  assert.deepEqual([...flash.material.map.image.data], [1, 0, 0]);
  assert.deepEqual(tints[1].toArray(), [1, 1, 1, 1], 'unzoned cells flash white');

  assert.equal(overlay.animate(2 + FLASH_SECONDS / 2), true);
  assert.ok(flash.material.opacity > 0 && flash.material.opacity < 0.75);
  assert.equal(overlay.animate(2 + FLASH_SECONDS), false);
  assert.equal(flash.visible, false);
});

const stops = (...xyj) => new Float32Array(xyj);

test('a road preview is a road-wide ribbon; a curve control guide is only a line', () => {
  const preview = new ToolPreview();
  preview.setRoad(stops(0, 0, 0, 40, 0, 1), null, null, 0);
  assert.equal(preview.ribbon.visible, true);
  preview.ribbon.geometry.computeBoundingBox();
  assert.equal(preview.ribbon.geometry.boundingBox.max.z, 4, 'street half-width');
  preview.setRoad(stops(0, 0, 0, 40, 0, 1), null, null, 1);
  preview.ribbon.geometry.computeBoundingBox();
  assert.equal(preview.ribbon.geometry.boundingBox.max.z, 6, 'main road half-width');

  preview.setRoad(stops(0, 0, 0, 40, 0, -1), null, null, 0);
  assert.equal(preview.ribbon.visible, false);
  assert.equal(preview.line.visible, true);

  const a = new THREE.Vector3(0, 0, 0);
  const b = new THREE.Vector3(10, 0, 0);
  preview.setRoad(stops(), a, b, 0);
  assert.equal(preview.ribbon.visible, true, 'refused roads show where they would go');
  assert.ok(preview.ribbon.material.color.equals(PREVIEW_REFUSED_COLOR));

  preview.setBulldoze(new Float32Array([0, 0, 30, 0]));
  assert.ok(preview.ribbon.visible && preview.ribbon.material.color.equals(PREVIEW_REFUSED_COLOR));
  preview.setRoad(null, null, null);
  assert.equal(preview.ribbon.visible || preview.line.visible, false);
});

test('the hover marker glides toward the latest answer, or jumps under reduced motion', () => {
  const preview = new ToolPreview();
  const x = () => preview.markers.geometry.getAttribute('position').getX(0);
  preview.setRoad(stops(0, 0, 0), null, null);
  assert.equal(x(), 0);
  preview.setRoad(stops(10, 0, 0), null, null);
  assert.equal(x(), 0, 'stays put until the frame');
  preview.update(1 / 60, true);
  assert.ok(x() > 0 && x() < 10, `part of the way: ${x()}`);
  for (let i = 0; i < 30; i++) preview.update(1 / 60, true);
  assert.equal(x(), 10, 'arrives');
  preview.setRoad(stops(20, 0, 0), null, null);
  preview.update(1 / 60, false);
  assert.equal(x(), 20);
  preview.setRoad(stops(0, 0, 1, 30, 0, 1), null, null);
  assert.equal(x(), 0, 'a new set of markers appears in place');
});
