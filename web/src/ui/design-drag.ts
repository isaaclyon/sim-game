// Dragging a strip along the road in the design screen (ADR 0084).

/** A press that moves this far drags the strip, pixels. */
const DRAG_PX = 6;

/** Moves strip `from` along with the pointer, between `lo` and `hi`: `trade` swaps it with a
 * neighbour as it passes one, and `strips` stays the live list of them. */
export function dragStrip(
  down: PointerEvent,
  from: number,
  [lo, hi]: [number, number],
  strips: HTMLCollectionOf<Element>,
  trade: (from: number, to: number) => void,
) {
  const drawn = () => [...strips].map((b) => b.getBoundingClientRect());
  let at = from;
  let dragging = false;
  const moved = (e: PointerEvent) => {
    if (!dragging && Math.abs(e.clientX - down.clientX) < DRAG_PX) return;
    dragging = true;
    let boxes = drawn();
    const own = boxes[at].width;
    const step = (to: number) => {
      trade(at, to);
      at = to;
      boxes = drawn();
    };
    // Past the middle of where a neighbour would stand after the trade, so it never flickers.
    while (at > lo && e.clientX < boxes[at - 1].left + own) step(at - 1);
    while (at < hi && e.clientX > boxes[at + 1].right - own) step(at + 1);
  };
  const up = () => {
    removeEventListener('pointermove', moved);
    removeEventListener('pointerup', up);
    removeEventListener('pointercancel', up);
  };
  addEventListener('pointermove', moved);
  addEventListener('pointerup', up);
  addEventListener('pointercancel', up);
}
