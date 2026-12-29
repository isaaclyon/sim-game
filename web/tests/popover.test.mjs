import assert from 'node:assert/strict';
import test from 'node:test';
import { fakeDocument } from './fake-dom.mjs';

test('a panel that grows while open keeps its margin to the window edge', async () => {
  const resized = [];
  Object.assign(globalThis, {
    document: fakeDocument(new URL('../index.html', import.meta.url)),
    innerWidth: 1280,
    innerHeight: 800,
    ResizeObserver: class {
      constructor(run) {
        this.run = run;
      }
      observe() {
        resized.push(this.run);
      }
      disconnect() {
        resized.length = 0;
      }
    },
  });
  const { Popovers } = await import('../src/ui/popover.ts');
  const [button, panel] = ['power', 'power-panel'].map((id) => document.getElementById(id));
  const at = { left: 1100, width: 60, top: 700, bottom: 730 };
  button.closest = () => null;
  button.getBoundingClientRect = () => at;
  // As a browser does, squeeze the panel between its left edge and the window's right one.
  let natural = 290;
  Object.defineProperty(panel, 'offsetWidth', {
    get: () => Math.min(natural, innerWidth - Number.parseFloat(panel.style.left || '0')),
  });
  const popovers = new Popovers();
  popovers.bind(button, panel, true);
  popovers.show(button, panel, true);
  assert.equal(panel.style.left, '970px');
  natural = 390;
  for (const run of resized) run();
  assert.equal(panel.style.left, '870px', '20 px from the edge');
  assert.equal(panel.style.maxHeight, '672px', 'no taller than the room over its button');
  popovers.close();
  assert.equal(resized.length, 0);
});
