// When to draw between which snapshots. Frames arrive in uneven steps: the worker's timer is a
// few milliseconds off, and at 10x a frame holds one tick or two. Easing each frame over the
// usual gap between them makes cars surge and hesitate, so this follows the sim's own ticks
// instead, a smooth clock a frame behind the newest one.

/** Real milliseconds per tick at normal speed: the sim's `dt`. */
const TICK_MS = 100;
/** How far one frame corrects the clock and its rate. */
const PULL = 0.15;
const RATE_PULL = 0.02;
/** A clock this many frames wrong is set right at once: a stall, or a tab left in the background. */
const LOST = 4;
/** How far past either snapshot, in gaps between the two, motion is carried on. */
const BEFORE = 1;
const PAST = 0.25;

export class Playback {
  /** Ticks per millisecond, and the newest tick as a smooth clock would read it at `at`. */
  private rate = 1 / TICK_MS;
  /** The rate the sim aims for. */
  private speed = 1 / TICK_MS;
  private tick = 0;
  private at = 0;
  private prev = -1;
  private curr = -1;
  /** The usual ticks between frames, how far behind the newest the drawing runs. */
  private gap = 1;
  private frames = 0;
  /** Where the last draw was between the snapshots. */
  private t = 1;

  /** Forgets the city: another one follows. */
  reset() {
    this.prev = this.curr = -1;
    this.frames = 0;
    this.t = 1;
  }

  /** The sim now runs at `speed` times real time, 0 when paused. The picture goes on from where
   * it is. */
  setSpeed(speed: number, now: number) {
    this.rate = this.speed = speed / TICK_MS;
    this.tick = this.prev + (this.curr - this.prev) * this.t + this.gap;
    this.at = now;
  }

  /** A frame of the sim at `tick` arrived at `now`, milliseconds. False if it shows the tick the
   * newest one did, after an edit, and takes its place. */
  push(tick: number, now: number): boolean {
    const step = tick - this.curr;
    if (step === 0) return false;
    const shown = this.prev + (this.curr - this.prev) * this.t;
    this.prev = this.curr;
    this.curr = tick;
    // A frame sent just before a pause can arrive after it: the picture stays where it is.
    if (this.speed === 0) this.t = Math.max((shown - this.prev) / step, -BEFORE);
    this.frames++;
    const passed = now - this.at;
    const read = this.tick + this.rate * passed;
    const off = tick - read;
    this.at = now;
    if (this.frames < 3 || Math.abs(off) > LOST * Math.max(this.gap, 1)) {
      if (this.frames < 3) this.gap = step;
      this.tick = tick;
      return true;
    }
    this.gap += (step - this.gap) * PULL;
    this.tick = read + off * PULL;
    // Frames can arrive in a bunch, so this counts the time one usually takes, not `passed`. The
    // sim can fall behind its speed but never runs ahead of it.
    const rate = this.rate + (off * RATE_PULL * this.speed) / this.gap;
    this.rate = Math.min(Math.max(rate, 0), this.speed * 1.1);
    return true;
  }

  /** How far from the last snapshot but one to the last to draw at `now`: 0 to 1, or a little
   * outside when a frame came early or late. */
  between(now: number, paused: boolean): number {
    const span = this.curr - this.prev;
    if (!(span > 0) || this.frames < 2) return 1;
    // Pausing holds the picture where it is, short of the newest snapshot.
    if (paused) return this.t;
    const clock = this.tick + this.rate * (now - this.at) - this.gap;
    this.t = Math.min(Math.max((clock - this.prev) / span, -BEFORE), 1 + PAST);
    return this.t;
  }
}
