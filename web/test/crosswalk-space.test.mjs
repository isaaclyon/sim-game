import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { CrosswalkLayer } from '../src/crosswalk-layer.ts';
import { nearCrosswalk, STRIPES } from '../src/crosswalk-space.ts';
import { StripKind } from '../src/protocol-designs.ts';
import { setDesigns } from '../src/road-designs.ts';
import { buildDividers } from '../src/road-dividers.ts';

const site = new Float32Array([60, 0, 0, 4, 1, 0]);
test('one-way reversal moves the only stop bar and the vehicle lamps', () => {
  const scene = new THREE.Group();
  const crossing = new CrosswalkLayer(scene);
  for (const [cls, sign] of [
    [4, 1],
    [5, -1],
  ]) {
    crossing.setRoads(new Float32Array([0, 0, 120, 0, cls]));
    crossing.draw(site);
    const [paint, , lights] = scene.children[0].children;
    const bars = paint.geometry.getAttribute('position');
    const lamps = lights.geometry.getAttribute('position');
    const approaching = [];
    for (let i = 0; i < bars.count; i++)
      if (Math.abs(bars.getX(i)) > 2) approaching.push(-sign * bars.getX(i));
    assert.ok(Math.min(...approaching) > 3 && approaching.length);
    const vehicles = [];
    for (let i = 0; i < lamps.count; i++)
      if (lamps.getY(i) > 3) vehicles.push(-sign * lamps.getX(i));
    assert.ok(Math.min(...vehicles) > 2 && vehicles.length);
  }
  crossing.setRoads(new Float32Array());
  crossing.draw(new Float32Array());
  assert.equal(scene.children.length, 0);
});

test('the stripes cut each kind of divider and keep trees clear across two road samples', () => {
  for (const kind of [StripKind.Trees, StripKind.Median, StripKind.Barrier]) {
    // A lane each way with the divider between them.
    setDesigns({
      layouts: new Uint8Array([0, 0, 3, StripKind.Car, 1, 30, kind, 0, 14, StripKind.Car, 0, 30]),
      names: [''],
      sections: new Int16Array([370, 600, 600, 3, -370, -70, 70]),
    });
    const segments = new Float32Array([0, 0, 60, 0, 16, 60, 0, 120, 2, 16]);
    const positions = buildDividers(segments, site).getAttribute('position');
    assert.ok(positions.count > 0);
    // People walk over the low part of an island.
    for (let i = 0; i < positions.count; i++)
      if (positions.getY(i) > 0.15) assert.ok(Math.abs(positions.getX(i) - 60) > STRIPES / 2);
  }
  assert.ok(nearCrosswalk(site, 61, 0));
  assert.ok(!nearCrosswalk(site, 70, 0));
  setDesigns({ layouts: new Uint8Array(), names: [], sections: new Int16Array() });
});
