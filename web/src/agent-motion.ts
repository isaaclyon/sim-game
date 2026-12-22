// Where every agent is at the moment being drawn, between two snapshots: interpolated, turning
// at a believable rate, growing in when a trip starts and rolling out when it ends. Display only.

import { AGENT_STRIDE, AgentKind } from './protocol.ts';

/** Seconds to grow in, and to roll to a stop and shrink away. */
const GROW_S = 0.35;
const LEAVE_S = 0.5;
/** Metres a second at a speed ratio of 1, roughly, for rolling out. */
const PACE: Record<number, number> = {
  [AgentKind.Walker]: 1.4,
  [AgentKind.Child]: 1.2,
  [AgentKind.Cyclist]: 4.6,
};
const DRIVING_PACE = 13;
/** Farther than this between two snapshots, squared, is another trip and not motion. */
const HOP_SQ = 2500;
/** Losing this much of the speed limit between snapshots is braking. */
const BRAKING = 0.012;
/** Brake lights stay on this long, so they do not flicker in slow traffic. */
const BRAKE_S = 0.4;
/** Metres in which someone turns most of the way to a new heading: on foot, and on a bike. */
const TURN_M = 0.4;
const BIKE_TURN_M = 1.3;
/** Standing still they come round at this rate, per second. */
const TURN_RATE = 5;

/** Whether an agent of `kind` is a figure, on foot or on a bike. */
export function onFoot(kind: number): boolean {
  return kind === AgentKind.Walker || kind === AgentKind.Child || kind === AgentKind.Cyclist;
}

interface Leaver {
  agent: number;
  kind: number;
  x: number;
  y: number;
  heading: number;
  /** Metres it still rolls, and how much of its time is left, 1 to 0. */
  roll: number;
  left: number;
}

export class AgentMotion {
  /** `[x, y]` per agent id, NaN when hidden; reused for picking and follow. */
  drawn = new Float32Array();
  /** What to draw: the first `count` entries of each. An agent may be in twice, once leaving. */
  count = 0;
  agent = new Uint32Array();
  x = new Float32Array();
  y = new Float32Array();
  heading = new Float32Array();
  ratio = new Float32Array();
  kind = new Uint8Array();
  size = new Float32Array();
  brakes = new Uint8Array();
  /** Per agent id: how it faced when last drawn, how far grown, and seconds of brake light. */
  private facing = new Float32Array();
  private grown = new Float32Array();
  private braked = new Float32Array();
  private leavers: Leaver[] = [];
  private seen?: Float32Array;

  /** Works out the moment `t` of the way from `prev` to `curr`, `seconds` of game time after the
   * last. A first snapshot, without a `prev`, shows everyone at once. */
  update(prev: Float32Array | undefined, curr: Float32Array, t: number, seconds: number) {
    const agents = curr.length / AGENT_STRIDE;
    if (!prev) this.leavers = [];
    this.fit(agents);
    if (curr !== this.seen && prev) this.see(prev, curr);
    this.seen = curr;
    this.count = 0;
    for (let i = 0; i < agents; i++) this.move(i, prev, curr, t, seconds);
    this.drawn.fill(Number.NaN, agents * 2);
    this.leave(seconds);
  }

  private fit(agents: number) {
    const capacity = this.facing.length;
    if (agents <= capacity && capacity <= Math.max(256, agents * 4)) return;
    const size = agents <= capacity ? agents : Math.max(agents, Math.ceil(capacity * 1.5));
    const grown = (old: Float32Array) => {
      const next = new Float32Array(size);
      next.set(old.subarray(0, size));
      return next;
    };
    this.facing = grown(this.facing);
    this.grown = grown(this.grown);
    this.braked = grown(this.braked);
    const drawn = new Float32Array(size * 2).fill(Number.NaN);
    drawn.set(this.drawn.subarray(0, size * 2));
    this.drawn = drawn;
  }

  /** Makes room for `size` entries to draw, keeping those there. */
  private reserve(size: number) {
    if (this.agent.length >= size) return;
    const next = Math.ceil(size * 1.5);
    const grow = <T extends { set(from: ArrayLike<number>): void }>(
      to: T,
      from: ArrayLike<number>,
    ) => {
      to.set(from);
      return to;
    };
    this.agent = grow(new Uint32Array(next), this.agent);
    this.x = grow(new Float32Array(next), this.x);
    this.y = grow(new Float32Array(next), this.y);
    this.heading = grow(new Float32Array(next), this.heading);
    this.ratio = grow(new Float32Array(next), this.ratio);
    this.size = grow(new Float32Array(next), this.size);
    this.kind = grow(new Uint8Array(next), this.kind);
    this.brakes = grow(new Uint8Array(next), this.brakes);
  }

  /** Looks at a new snapshot once: who has gone, and who brakes. */
  private see(prev: Float32Array, curr: Float32Array) {
    const both = Math.min(prev.length, curr.length);
    for (let o = 0; o < both; o += AGENT_STRIDE) {
      const was = prev[o + 3];
      if (was < 0) continue;
      const i = o / AGENT_STRIDE;
      if (this.grown[i] === 0) continue; // Never drawn, or gone already.
      const now = curr[o + 3];
      if (now === 0 || (now >= 0 && now < was - BRAKING)) this.braked[i] = BRAKE_S;
      if (now >= 0 && !hopped(prev, curr, o)) continue;
      const kind = prev[o + 4];
      this.leavers.push({
        agent: i,
        kind,
        x: prev[o],
        y: prev[o + 1],
        heading: prev[o + 2],
        roll: (Math.min(was, 1) * (PACE[kind] ?? DRIVING_PACE) * LEAVE_S) / 2,
        left: 1,
      });
      this.grown[i] = 0;
    }
  }

  private move(
    i: number,
    prev: Float32Array | undefined,
    curr: Float32Array,
    t: number,
    seconds: number,
  ) {
    const o = i * AGENT_STRIDE;
    const ratio = curr[o + 3];
    if (ratio < 0) {
      this.drawn[i * 2] = this.drawn[i * 2 + 1] = Number.NaN;
      this.grown[i] = 0;
      return;
    }
    let x = curr[o];
    let y = curr[o + 1];
    let h = curr[o + 2];
    const kind = curr[o + 4];
    if (prev && o < prev.length && prev[o + 3] >= 0 && !hopped(prev, curr, o)) {
      x = prev[o] + (x - prev[o]) * t;
      y = prev[o + 1] + (y - prev[o + 1]) * t;
      h = prev[o + 2] + wrapped(h - prev[o + 2]) * t;
    }
    const known = this.grown[i] > 0;
    if (known && onFoot(kind)) {
      // The sim turns people on the spot at a corner.
      const moved = Math.hypot(x - this.drawn[i * 2], y - this.drawn[i * 2 + 1]);
      const turns = moved / (kind === AgentKind.Cyclist ? BIKE_TURN_M : TURN_M);
      const from = this.facing[i];
      h = from + wrapped(h - from) * (1 - Math.exp(-turns - seconds * TURN_RATE));
    }
    this.facing[i] = h;
    this.grown[i] = prev ? Math.min(1, Math.max(this.grown[i], 1e-3) + seconds / GROW_S) : 1;
    this.braked[i] -= seconds;
    this.drawn[i * 2] = x;
    this.drawn[i * 2 + 1] = y;
    const e = this.add(i, kind, x, y, h);
    this.ratio[e] = ratio;
    this.size[e] = eased(this.grown[i]);
    this.brakes[e] = !onFoot(kind) && (ratio === 0 || this.braked[i] > 0) ? 1 : 0;
  }

  /** Rolls out everyone whose trip has just ended. */
  private leave(seconds: number) {
    this.leavers = this.leavers.filter((l) => l.left > 0);
    for (const l of this.leavers) {
      // Slows evenly to a stand, so the way still to go falls with the square of the time.
      const on = l.roll * (1 - l.left * l.left);
      const x = l.x + Math.cos(l.heading) * on;
      const y = l.y + Math.sin(l.heading) * on;
      const e = this.add(l.agent, l.kind, x, y, l.heading);
      this.ratio[e] = 0;
      this.size[e] = eased(Math.min(1, l.left * 1.4));
      this.brakes[e] = onFoot(l.kind) ? 0 : 1;
      l.left -= seconds / LEAVE_S;
    }
  }

  private add(agent: number, kind: number, x: number, y: number, heading: number): number {
    const e = this.count++;
    this.reserve(this.count);
    this.agent[e] = agent;
    this.kind[e] = kind;
    this.x[e] = x;
    this.y[e] = y;
    this.heading[e] = heading;
    return e;
  }
}

/** Whether the agent at `o`, in both snapshots, is on another trip or in another vehicle. */
function hopped(prev: Float32Array, curr: Float32Array, o: number): boolean {
  if (prev[o + 4] !== curr[o + 4]) return true;
  return (curr[o] - prev[o]) ** 2 + (curr[o + 1] - prev[o + 1]) ** 2 >= HOP_SQ;
}

const wrapped = (angle: number) => Math.atan2(Math.sin(angle), Math.cos(angle));
const eased = (share: number) => share * share * (3 - 2 * share);
