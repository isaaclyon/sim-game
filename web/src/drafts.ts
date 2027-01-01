// Turns the sim's packed road and grid drafts into preview messages (ADR 0038, 0049). Worker
// side: only unpacks the WASM answers; the sim guides, plans and prices.
import { unseen } from './history-worker';
import { bridgeDraft } from './land-worker';
import type { Sim } from './pkg/sim_wasm';
import type { FromWorker, RoadClass, ToWorker } from './protocol';

type Answer = { msg: FromWorker; transfer: Transferable[] };

/** A draft request's points for the sim: `[x, y, snap]` records, then the snap reach in metres
 * as one trailing float when the request has one (ADR 0038). */
export function rawDraft(msg: { points: number[]; reach?: number }) {
  return new Float32Array(msg.reach === undefined ? msg.points : [...msg.points, msg.reach]);
}

/** Leave empty warnings out of preview replies (ADRs 0066, 0079). */
export const warnings = (cutOff?: Float32Array, clearance?: Float32Array) => ({
  ...(cutOff?.length ? { cutOff } : {}),
  ...(clearance?.length ? { clearance } : {}),
});

/** Answers `previewRoad`: `[n, m, length, angle, k, r]`, guided points, guide lines, angle
 * marks, `r` floats of roads the draft would change to its class, then stops. */
export function roadPreview(
  sim: Sim | undefined,
  msg: Extract<ToWorker, { type: 'previewRoad' }>,
): Answer {
  const raw = rawDraft(msg);
  const d = sim?.road_draft(raw, msg.plan, msg.class) ?? new Float32Array(6);
  const [n, m, length, angle, k, r] = d;
  const at = 6 + 2 * n;
  const points = d.slice(6, at);
  const guides = d.slice(at, at + 4 * m);
  const angles = d.slice(at + 4 * m, at + 4 * m + 6 * k);
  const reclass = d.slice(at + 4 * m + 6 * k, at + 4 * m + 6 * k + r);
  const stops = d.slice(at + 4 * m + 6 * k + r);
  // What the guided road would charge (ADR 0036); nothing when no road is planned.
  const cost = msg.plan && stops.length > 0 ? (sim?.draft_cost(raw, msg.class) ?? null) : null;
  const affordable = cost !== null && !!sim?.can_afford(cost);
  const saved = cost === null ? 0 : (sim?.draft_saving(raw, msg.class) ?? 0);
  const cutOff = cost === null ? undefined : sim?.draft_cut_off(raw, msg.class);
  const clearance = cost === null ? undefined : sim?.road_clearance(raw, msg.class);
  const land = bridgeDraft(msg.plan ? sim : undefined, raw, msg.class);
  return {
    msg: {
      type: 'roadPreview',
      ...{ revision: msg.revision, stops, points, guides, angles, length, angle },
      ...{ cost, affordable, reclass, land, saved, ...warnings(cutOff, clearance) },
    },
    transfer: [
      stops.buffer,
      points.buffer,
      guides.buffer,
      angles.buffer,
      reclass.buffer,
      land.bridges.buffer,
    ],
  };
}

/** Answers `previewGrid`: `[n, m, length, angle, k, cols, rows, cost, r, l, g, saved]`, guided points,
 * guide lines, angle marks, new legs, left-out edges, `g` floats of buildings
 * lost, then what stands in their way (`World::write_grid_draft`). */
export function gridPreview(
  sim: Sim | undefined,
  msg: Extract<ToWorker, { type: 'previewGrid' }>,
): Answer {
  const cursor = new Float32Array(msg.cursor ?? []);
  const d =
    sim?.grid_draft(rawDraft(msg), cursor, msg.cell, msg.class) ??
    new Float32Array([0, 0, 0, Number.NaN, 0, 0, 0, Number.NaN, 0, 0, 0, 0]);
  const [n, m, length, angle, k, cols, rows, price, r, l, g, saved] = d;
  let at = 12;
  const take = (count: number) => {
    at += count;
    return d.slice(at - count, at);
  };
  const points = take(2 * n);
  const guides = take(4 * m);
  const angles = take(6 * k);
  const roads = take(6 * r);
  const dropped = take(4 * l);
  const lost = take(g);
  const clearance = d.slice(at);
  const cost = Number.isNaN(price) ? null : price;
  const affordable = cost !== null && !!sim?.can_afford(cost);
  return {
    msg: {
      type: 'gridPreview',
      ...{ revision: msg.revision, points, guides, angles, length, angle },
      ...{ cols, rows, roads, dropped, cost, affordable, saved, ...warnings(undefined, clearance) },
      ...(g > 0 ? { lost } : {}),
    },
    transfer: [points.buffer, guides.buffer, angles.buffer, roads.buffer, dropped.buffer],
  };
}

export function pointPreview(
  sim: Sim | undefined,
  msg: Extract<ToWorker, { type: 'previewBulldoze' | 'previewRoadClass' }>,
): Answer {
  const { x, y, revision } = msg;
  if (msg.type === 'previewBulldoze') {
    const segment = sim?.bulldoze_preview(x, y) ?? new Float32Array();
    const clearance = sim?.bulldoze_losses(x, y);
    return {
      msg: { type: 'bulldozePreview', segment, revision, ...warnings(undefined, clearance) },
      transfer: [segment.buffer],
    };
  }
  const segment = sim?.class_preview(x, y, msg.class) ?? new Float32Array();
  const cost = segment.length > 0 ? (sim?.class_cost(x, y, msg.class) ?? null) : null;
  const affordable = cost !== null && !!sim?.can_afford(cost);
  const from = (sim?.class_from(x, y, msg.class) ?? null) as RoadClass | null;
  const news = warnings(
    sim?.class_cut_off(x, y, msg.class),
    sim?.road_clearance([x, y], msg.class),
  );
  return {
    msg: { type: 'roadClassPreview', segment, from, cost, affordable, revision, ...news },
    transfer: [segment.buffer],
  };
}

/** Check in the same worker turn as the build. A stale warning keeps the draft in hand. */
export function retryRoad(
  sim: Sim,
  msg: Extract<ToWorker, { type: 'buildRoad' | 'buildGrid' | 'deleteRoad' | 'setRoadClass' }>,
  post: (m: FromWorker, transfer?: Transferable[]) => void,
) {
  const revision = msg.id;
  const missing = (list?: Float32Array) => list && list[0] > 0 && unseen(list, msg.shown);
  let answer: Answer;
  switch (msg.type) {
    case 'buildGrid':
      answer = gridPreview(sim, { ...msg, type: 'previewGrid', revision });
      if (answer.msg.type !== 'gridPreview' || !missing(answer.msg.lost)) return false;
      break;
    case 'buildRoad':
      if (!missing(sim.road_clearance(rawDraft(msg), msg.class))) return false;
      answer = roadPreview(sim, { ...msg, type: 'previewRoad', plan: true, revision });
      break;
    case 'deleteRoad':
      if (!missing(sim.bulldoze_losses(msg.x, msg.y))) return false;
      answer = pointPreview(sim, { ...msg, type: 'previewBulldoze', revision });
      break;
    case 'setRoadClass':
      if (!missing(sim.road_clearance([msg.x, msg.y], msg.class))) return false;
      answer = pointPreview(sim, { ...msg, type: 'previewRoadClass', revision });
      break;
  }
  post({ type: 'buildResult', id: revision, success: false, end: null, retry: true });
  post(answer.msg, answer.transfer);
  return true;
}

/** Answers `previewParallel`: offsets the nearest road in the sim, then previews it as a road. */
export function parallelPreview(
  sim: Sim | undefined,
  msg: Extract<ToWorker, { type: 'previewParallel' }>,
): Answer {
  const pts = sim?.parallel_points(msg.x, msg.y, msg.offset);
  if (!pts?.length) {
    const empty = () => new Float32Array();
    const stops = empty();
    const points = empty();
    const guides = empty();
    const angles = empty();
    const reclass = empty();
    const bridges = empty();
    return {
      msg: {
        type: 'roadPreview',
        revision: msg.revision,
        stops,
        points,
        guides,
        angles,
        length: 0,
        angle: Number.NaN,
        cost: null,
        affordable: false,
        reclass,
        land: { refusal: 0, cost: 0, bridges },
      },
      transfer: [
        stops.buffer,
        points.buffer,
        guides.buffer,
        angles.buffer,
        reclass.buffer,
        bridges.buffer,
      ],
    };
  }
  return roadPreview(sim, {
    type: 'previewRoad',
    revision: msg.revision,
    class: msg.class,
    points: [...pts],
    plan: true,
  });
}

/** Answers `previewPreset`: `[cost, length, n, ...segments]` for cul-de-sacs and crescents. */
export function presetPreview(
  sim: Sim | undefined,
  msg: Extract<ToWorker, { type: 'previewPreset' }>,
): Answer {
  const raw = rawDraft(msg);
  const d = sim?.preset_draft(msg.kind, raw, msg.class) ?? new Float32Array([Number.NaN, 0, 0]);
  const [price, length, count] = d;
  const roads = d.slice(3, 3 + 6 * count);
  const edge = new Float32Array(
    msg.points.length >= 6 ? [msg.points[0], msg.points[1], msg.points[3], msg.points[4]] : [],
  );
  const cost = Number.isNaN(price) ? null : price;
  const affordable = cost !== null && !!sim?.can_afford(cost);
  return {
    msg: { type: 'presetPreview', revision: msg.revision, roads, edge, length, cost, affordable },
    transfer: [roads.buffer, edge.buffer],
  };
}

/** Answers any road, grid, parallel or organic preset preview request. */
export function draftPreview(
  sim: Sim | undefined,
  msg: Extract<
    ToWorker,
    { type: 'previewRoad' | 'previewGrid' | 'previewParallel' | 'previewPreset' }
  >,
): Answer {
  if (msg.type === 'previewRoad') return roadPreview(sim, msg);
  if (msg.type === 'previewGrid') return gridPreview(sim, msg);
  if (msg.type === 'previewParallel') return parallelPreview(sim, msg);
  return presetPreview(sim, msg);
}

/** Builds a parallel offset road or organic preset, returning whether the world changed. */
export function buildOrganic(
  sim: Sim | undefined,
  ready: boolean,
  msg: Extract<ToWorker, { type: 'buildParallel' | 'buildPreset' }>,
  post: (m: FromWorker, transfer?: Transferable[]) => void,
): boolean | 'retry' {
  if (msg.type === 'buildParallel') {
    const pts = sim && ready ? sim.parallel_points(msg.x, msg.y, msg.offset) : null;
    if (sim && pts?.length) {
      const roadMsg = {
        type: 'buildRoad' as const,
        id: msg.id,
        shown: msg.shown,
        points: [...pts],
        class: msg.class,
      };
      if (retryRoad(sim, roadMsg, post)) return 'retry';
      return !!sim.build_draft(pts, msg.class)?.length;
    }
    return false;
  }
  return !!sim && ready && sim.build_preset_draft(msg.kind, rawDraft(msg), msg.class);
}
