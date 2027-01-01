// Renders road, grid, preset, upgrade and bulldoze previews and updates the cursor readout.
import { type FromWorker, LandRefusal, type RoadClass } from './protocol';
import type { Drawing, Ground } from './road-drawing';
import { gradeText, presetGradeText } from './road-grade';
import { aroundText, LAND_REFUSALS, losses, type Quote, quoteText, roadCount } from './ui/hints';
import type { Readout, Screen } from './ui/readout';

export interface PreviewOut {
  refused: boolean;
  land: LandRefusal;
  quote: Quote;
}

export function showBulldoze(
  draw: Drawing,
  readout: Readout,
  screen: Screen | null,
  msg: Extract<FromWorker, { type: 'bulldozePreview' }>,
) {
  const { clearance, crosswalksLost } = losses(msg.clearance);
  draw.setBulldozePreview(msg.segment);
  draw.setCutOff(undefined, msg.clearance);
  if (!msg.clearance?.length || !screen) return readout.hide();
  const direct =
    crosswalksLost &&
    msg.segment.length === 10 &&
    msg.segment[0] === msg.segment[8] &&
    msg.segment[1] === msg.segment[9];
  if (direct) return readout.hide();
  readout.show(screen, 'Remove this road', '', {
    cost: null,
    affordable: true,
    clearance,
    crosswalksLost,
  });
}

export function showUpgrade(
  draw: Drawing,
  readout: Readout,
  screen: Screen | null,
  roadClass: RoadClass,
  msg: Extract<FromWorker, { type: 'roadClassPreview' }>,
): Quote {
  const barred = (msg.clearance?.[0] ?? 0) < 0;
  draw.setUpgradePreview(msg.segment, msg.affordable && !barred, roadClass);
  draw.setCutOff(msg.cutOff, msg.clearance, barred);
  const quote: Quote =
    msg.segment.length > 0
      ? {
          cost: msg.cost,
          affordable: msg.affordable,
          ...losses(msg.clearance),
          cutOff: msg.cutOff?.[0],
        }
      : null;
  if (msg.from === null || !screen) readout.hide();
  else readout.upgrade(screen, msg.from, roadClass, quote);
  return quote;
}

export function showRoad(
  draw: Drawing,
  readout: Readout,
  screen: Screen | null,
  roadClass: RoadClass,
  planAsked: boolean,
  msg: Extract<FromWorker, { type: 'roadPreview' }>,
): PreviewOut {
  const pts = msg.points;
  const at = (i: number): Ground => ({ x: pts[2 * i], z: pts[2 * i + 1] });
  const n = pts.length / 2;
  if (n === 0) {
    draw.setPreview(null, null, null);
    draw.setGuides(null);
    draw.setAngles(null);
    readout.hide();
    return { refused: true, land: LandRefusal.None, quote: null };
  }
  if (!planAsked && n === 2) {
    draw.setPreview(new Float32Array([pts[0], pts[1], 0, pts[2], pts[3], -1]), at(0), at(1));
  } else {
    draw.setPreview(
      msg.stops,
      n > 1 ? at(0) : null,
      at(n - 1),
      roadClass,
      msg.reclass,
      msg.land.bridges,
    );
  }
  draw.setCutOff(msg.cutOff, msg.clearance, (msg.clearance?.[0] ?? 0) < 0);
  draw.setGuides(msg.guides);
  draw.setAngles(msg.angles);
  const land = msg.land.refusal;
  const refused = planAsked && msg.stops.length === 0 && (n > 1 || land > 0);
  const quote: Quote =
    planAsked && n > 1 && !refused
      ? {
          cost: msg.cost,
          affordable: msg.affordable,
          changes: roadCount(msg.reclass),
          ...losses(msg.clearance),
          cutOff: msg.cutOff?.[0],
          bridge: msg.land.cost,
          saved: msg.saved,
        }
      : null;
  showReadout(
    readout,
    screen,
    refused,
    land,
    quote,
    planAsked && (n > 1 || land) ? '' : null,
    msg.length,
    msg.angle,
    planAsked && !refused ? gradeText(msg.stops, draw.liftAt) : '',
  );
  return { refused, land, quote };
}

export function showGrid(
  draw: Drawing,
  readout: Readout,
  screen: Screen | null,
  roadClass: RoadClass,
  msg: Extract<FromWorker, { type: 'gridPreview' }>,
): PreviewOut {
  const edge = msg.points;
  const planned = msg.roads.length > 0;
  draw.setGridPreview(msg.roads, msg.dropped, edge, msg.affordable, roadClass);
  draw.setCutOff(undefined, joined(msg.lost, msg.clearance));
  draw.setGuides(msg.guides);
  draw.setAngles(msg.angles);
  const refused = !planned;
  const land = LandRefusal.None;
  const { clearance } = msg;
  const quote: Quote = planned
    ? {
        cost: msg.cost,
        affordable: msg.affordable,
        ...losses(msg.lost),
        saved: msg.saved,
        ...(clearance ? { around: aroundText(clearance) } : {}),
      }
    : clearance
      ? { cost: null, affordable: true, clearance: clearance[0] }
      : null;
  const blocks = `${Math.abs(msg.cols)} × ${Math.abs(msg.rows)} blocks`;
  showReadout(
    readout,
    screen,
    refused,
    land,
    quote,
    edge.length === 4 ? (msg.cols ? blocks : '') : null,
    msg.length,
    msg.angle,
  );
  return { refused, land, quote };
}

export function showPreset(
  draw: Drawing,
  readout: Readout,
  screen: Screen | null,
  roadClass: RoadClass,
  title: string,
  msg: Extract<FromWorker, { type: 'presetPreview' }>,
): PreviewOut {
  const planned = msg.roads.length > 0;
  draw.setGridPreview(msg.roads, new Float32Array(), msg.edge, msg.affordable, roadClass);
  draw.setCutOff(undefined, undefined);
  draw.setGuides(null);
  draw.setAngles(null);
  const refused = !planned;
  const land = LandRefusal.None;
  const quote: Quote = planned ? { cost: msg.cost, affordable: msg.affordable } : null;
  showReadout(
    readout,
    screen,
    refused,
    land,
    quote,
    planned ? title : null,
    msg.length,
    Number.NaN,
    planned ? presetGradeText(msg.roads, draw.liftAt) : '',
  );
  return { refused, land, quote };
}

function showReadout(
  readout: Readout,
  screen: Screen | null,
  refused: boolean,
  land: LandRefusal,
  quote: Quote,
  title: string | null,
  length: number,
  angle: number,
  grade = '',
) {
  if (title === null || !screen) return readout.hide();
  if (refused && land) return readout.refuse(screen, LAND_REFUSALS[land]);
  const metres = `${Math.round(length)} m`;
  const degrees = Number.isNaN(angle) ? '' : `${Math.round(angle)}°`;
  const about = [quoteText(quote), title ? metres : '', grade, degrees].filter(Boolean).join(', ');
  readout.show(screen, title || metres, about, quote);
}

function joined(a?: Float32Array, b?: Float32Array) {
  return a && b ? new Float32Array([...a, ...b.subarray(1)]) : (a ?? b);
}
