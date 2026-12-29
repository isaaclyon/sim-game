// Covers the page while the town opens, or it would show an empty sky and made-up figures until the
// worker answers and the land is drawn.
import type { FromWorker } from '../protocol';

/** Longer than the fade in opening.css. */
const FADED_MS = 600;

export class Opening {
  constructor(cover: HTMLElement, worker: Worker) {
    const watch = ({ data }: MessageEvent<FromWorker>) => {
      // A town that cannot be opened sends no frame; the reason is in the signs underneath.
      const failed = data.type === 'cityStatus' && !data.busy && !data.ready;
      if (data.type !== 'frame' && !failed) return;
      worker.removeEventListener('message', watch);
      // Once the town has been drawn.
      requestAnimationFrame(() =>
        requestAnimationFrame(() => {
          cover.classList.add('done');
          setTimeout(() => cover.remove(), FADED_MS);
        }),
      );
    };
    worker.addEventListener('message', watch);
  }
}
