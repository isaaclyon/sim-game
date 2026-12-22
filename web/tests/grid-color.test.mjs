import assert from 'node:assert/strict';
import test from 'node:test';
import { gridColor } from '../src/network-tint.ts';

test('no grid is coloured red, which marks buildings without power', () => {
  const hues = Array.from({ length: 200 }, (_, grid) => gridColor(grid).getHSL({}).h);
  for (const [grid, h] of hues.entries()) assert.ok(h > 0.12 && h < 0.88, `grid ${grid}: ${h}`);
  assert.ok(Math.abs(hues[0] - hues[1]) > 0.2, 'neighbouring grids stay apart');
});
