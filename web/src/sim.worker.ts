// Runs the WASM sim on a fixed-timestep clock, off the main thread.

import { BuildingSender } from './buildings-worker';
import { CitySession } from './city-session';
import { CivicSender } from './civic-worker';
import { DesignSender } from './designs-worker';
import { decide, previewDistrict } from './district-worker';
import { buildOrganic, draftPreview, pointPreview, rawDraft, retryRoad } from './drafts';
import { growthCommand } from './growth-worker';
import { historyCommand, readHistory } from './history-worker';
import type { Inspected } from './inspect-worker';
import { readInspected } from './inspect-worker';
import { LandSender } from './land-worker';
import { OverlaySender } from './overlay-worker';
import init, { type Sim } from './pkg/sim_wasm';
import { buildLine, PowerSender, previewLine } from './power-worker';
import type { FromWorker, ToWorker } from './protocol';
import { quarterCommand } from './quarter-worker';
import { requestCommand } from './requests-worker';
import { readPrices, readStats } from './stats-worker';
import { TownSender } from './town-worker';
import { WaterSender } from './water-worker';
import { previewZones, sweepZones, ZoneSender } from './zoning-worker';

/** If the sim falls this far behind, drop the backlog instead of spiralling. */
const MAX_TICKS_PER_STEP = 20;

let sim: Sim | undefined;
let tickMs = 100;
let speed = 1;
let backlogMs = 0;
let last = performance.now();
let inspected: Inspected | null = null;
const FRAME_INTERVAL_MS = 1000 / 60;
let frameSentAt = -Infinity;
let frameDue = false;
let lastTickMs = 0;
const spareAgents: ArrayBuffer[] = [];
let agentBufferBytes = 0;

function post(msg: FromWorker, transfer: Transferable[] = []) {
  self.postMessage(msg, { transfer });
}

const buildings = new BuildingSender(post);
const land = new LandSender(post);
const fire = new CivicSender(post);
const power = new PowerSender(post);
const water = new WaterSender(post);
const zoning = new ZoneSender(post);
const overlays = new OverlaySender(post);
const town = new TownSender(post);
const designs = new DesignSender(post);

/** After an edit: zoning can add alleys, and road edits can recut lots (ADR 0016). */
function sendEdits(s: Sim, cue?: Extract<FromWorker, { type: 'editSound' }>['cue']) {
  if (cue) post({ type: 'editSound', cue });
  designs.sendIfChanged(s); // Undo can put one back on the road board.
  fire.sendIfChanged(s, true);
  land.sendIfChanged(s);
  zoning.sendIfChanged(s, true);
  buildings.send(s, true);
  power.sendIfChanged(s, true);
  water.sendIfChanged(s, true);
  overlays.send(s, true);
  town.send(s, true);
  sendFrame(s); // Cars and signals also change while paused.
}

const cities = new CitySession(post, (next, initialSpeed) => {
  sim = next;
  tickMs = next.dt() * 1000;
  speed = initialSpeed;
  backlogMs = 0;
  last = performance.now();
  spareAgents.length = agentBufferBytes = 0;
  buildings.reset();
  zoning.reset();
  land.reset();
  fire.reset();
  power.reset();
  water.reset();
  overlays.reset();
  inspected = null;
  post({ type: 'cityReset', speed, prices: readPrices(next) });
  town.reset(next);
  designs.reset(next);
  sendEdits(next);
});
let started = false;

/** The agent snapshot in a returned buffer when one is big enough, else in a roomier new one. */
function agentSnapshot(s: Sim): Float32Array {
  const spare = spareAgents.pop();
  let out = spare ? new Float32Array(spare) : new Float32Array();
  const n = s.agent_snapshot_into(out);
  if (n > out.length) {
    out = new Float32Array(Math.ceil(n * 1.25));
    s.agent_snapshot_into(out);
  }
  agentBufferBytes = out.byteLength;
  return out.subarray(0, n);
}

function sendFrame(s: Sim, perTick = 0) {
  frameSentAt = performance.now();
  frameDue = false;
  const agents = agentSnapshot(s);
  const signals = s.signal_snapshot();
  const crosswalks = s.crosswalk_snapshot();
  const rail = { trains: s.trains(), barriers: s.level_crossings() };
  const frame = { agents, signals, crosswalks, rail, stats: readStats(s), history: readHistory(s) };
  post({ type: 'frame', ...frame, tickMs: perTick }, [
    agents.buffer,
    signals.buffer,
    crosswalks.buffer,
  ]);
  sendInspected(s);
}

/** Details of whatever is selected, sent only while something is. */
function sendInspected(s: Sim) {
  if (!inspected) return;
  const { message, gone } = readInspected(s, inspected);
  post(message);
  if (gone) inspected = null;
}

function step() {
  const now = performance.now();
  backlogMs += (now - last) * speed;
  last = now;

  if (sim && cities.ready) {
    let n = Math.floor(backlogMs / tickMs);
    if (n > MAX_TICKS_PER_STEP) {
      n = MAX_TICKS_PER_STEP;
      backlogMs = 0;
    } else {
      backlogMs -= n * tickMs;
    }
    if (n > 0) {
      const t0 = performance.now();
      sim.tick(n);
      cities.changed();
      lastTickMs = (performance.now() - t0) / n;
      frameDue = true;
      land.sendIfChanged(sim);
      zoning.sendIfChanged(sim);
      buildings.send(sim);
      power.sendIfChanged(sim);
      water.sendIfChanged(sim);
      fire.sendIfChanged(sim);
      overlays.send(sim);
      town.send(sim);
    }
    if (frameDue && now - frameSentAt >= FRAME_INTERVAL_MS) sendFrame(sim, lastTickMs);
  }
  setTimeout(step, 4);
}

self.onmessage = async (e: MessageEvent<ToWorker>) => {
  const msg = e.data;
  switch (msg.type) {
    case 'init':
      if (started) return;
      started = true;
      await init();
      await cities.start(msg);
      last = performance.now();
      step();
      break;
    case 'saveCity':
      await cities.save();
      break;
    case 'spareAgents':
      // Keep at most two. A large city's last buffers can arrive after a reset.
      if (spareAgents.length < 2 && msg.agents.buffer.byteLength <= agentBufferBytes)
        spareAgents.push(msg.agents.buffer as ArrayBuffer);
      break;
    case 'newCity':
      await cities.newCity(msg);
      break;
    case 'openCity':
      await cities.open(msg.bytes);
      break;
    case 'exportCity': {
      let bytes: Uint8Array | null = null;
      let error: string | null = null;
      try {
        bytes = cities.bytes();
      } catch (e) {
        error = `Could not export the city: ${e instanceof Error ? e.message : String(e)}`;
      }
      post({ type: 'cityFile', bytes, error }, bytes ? [bytes.buffer] : []);
      break;
    }
    case 'commandLog':
      post({ type: 'commandLog', text: cities.commandLog() });
      break;
    case 'setSpeed':
      if (!cities.ready) break;
      speed = msg.speed;
      if (speed === 0 && sim) {
        zoning.sendIfChanged(sim, true);
        buildings.send(sim, true);
        power.sendIfChanged(sim, true);
        water.sendIfChanged(sim, true);
        fire.sendIfChanged(sim, true);
        overlays.send(sim, true);
        town.send(sim, true);
      }
      break;
    case 'placeGarage':
    case 'previewGarage':
      if (cities.ready && sim) {
        const s = sim;
        overlays.handleParking(s, msg, () => {
          cities.changed();
          sendEdits(s, 'build');
        });
      }
      break;
    case 'previewQuarter':
    case 'growArea':
    case 'layOut':
      if (quarterCommand(cities.ready ? sim : undefined, msg, post) && sim) {
        cities.changed();
        sendEdits(sim, msg.type === 'growArea' ? 'tap' : 'asphalt');
      }
      break;
    case 'answerArea':
    case 'letGrow':
    case 'keepReserve':
      if (!cities.ready || !sim) break;
      if (growthCommand(sim, msg)) {
        cities.changed();
        sendEdits(sim, msg.type === 'answerArea' && msg.answer === 0 ? 'asphalt' : 'tap');
      } else town.send(sim, true);
      break;
    case 'previewRequest':
    case 'previewRequestPeople':
    case 'notNow':
      if (requestCommand(cities.ready ? sim : undefined, msg, post) && sim) {
        cities.changed();
        sendEdits(sim, 'tap');
      }
      break;
    case 'previewDistrict':
      previewDistrict(cities.ready ? sim : undefined, msg, post);
      break;
    case 'enact':
    case 'enactIn':
    case 'drawDistrict':
      if (!cities.ready || !sim) break;
      if (decide(sim, msg)) {
        cities.changed();
        sendEdits(sim, msg.type === 'drawDistrict' ? 'brush' : 'tap');
      } else town.send(sim, true);
      break;
    case 'renameTown':
      if (cities.ready && sim && town.rename(sim, msg.name)) cities.changed();
      break;
    case 'quoteDesign':
    case 'saveDesign':
    case 'hideDesign':
    case 'previewRefit':
    case 'refitRoads':
      if (cities.ready && sim && designs.receive(sim, msg)) {
        cities.changed();
        if (msg.type === 'refitRoads') sendEdits(sim, 'build');
      }
      break;
    case 'spawn':
      if (cities.ready && sim?.spawn_agents(msg.count)) cities.changed();
      break;
    case 'buildRoad': {
      if (sim && cities.ready && retryRoad(sim, msg, post)) break;
      // Capture the sim-guided control before the build changes the network.
      const draft =
        msg.chain && sim && cities.ready ? sim.road_draft(rawDraft(msg), false, msg.class) : null;
      const control: [number, number] | undefined =
        draft?.[0] === 3 ? [draft[8], draft[9]] : undefined;
      const built = sim && cities.ready ? sim.build_draft(rawDraft(msg), msg.class) : null;
      const end: [number, number] | null = built?.length === 2 ? [built[0], built[1]] : null;
      if (end && sim) {
        cities.changed();
        sendEdits(sim, 'asphalt');
      }
      post({
        type: 'buildResult',
        id: msg.id,
        success: end !== null,
        end,
        ...(end && control ? { control } : {}),
      });
      break;
    }
    case 'setRoadClass':
    case 'deleteRoad':
      if (sim && cities.ready && retryRoad(sim, msg, post)) break;
      if (
        cities.ready &&
        sim &&
        (msg.type === 'setRoadClass'
          ? sim.set_road_class(msg.x, msg.y, msg.class)
          : sim.delete_road(msg.x, msg.y))
      ) {
        cities.changed();
        sendEdits(sim, msg.type === 'deleteRoad' ? 'remove' : 'build');
      }
      break;
    case 'placePlant':
    case 'placeWater':
      if (
        cities.ready &&
        sim &&
        (msg.type === 'placePlant'
          ? sim.place_plant(msg.kind, msg.x, msg.y)
          : sim.place_water(msg.kind, msg.x, msg.y))
      ) {
        cities.changed();
        sendEdits(sim, msg.type === 'placePlant' ? 'power' : 'build');
      }
      break;
    case 'buildLine':
      if (buildLine(sim, msg, cities.ready, post) && sim) {
        cities.changed();
        sendEdits(sim, 'power');
      }
      break;
    case 'undo':
    case 'redo':
    case 'previewHistory':
      if (historyCommand(sim, msg, cities.ready, post) && sim) {
        cities.changed();
        sendEdits(sim, 'tap');
      }
      break;
    case 'placeStop':
    case 'previewStop':
    case 'placeStation':
    case 'previewStation':
    case 'placeRailStation':
    case 'previewRailStation':
    case 'placeCrosswalk':
    case 'previewCrosswalk':
    case 'placePark':
    case 'previewPark':
    case 'placeSchool':
    case 'previewSchool':
    case 'setFires':
    case 'setUnits':
      if (fire.command(sim, msg, cities.ready) && sim) {
        cities.changed();
        sendEdits(sim, msg.type.startsWith('place') ? 'build' : 'tap');
      }
      break;
    case 'previewPlant':
    case 'previewWater': {
      const plant = msg.type === 'previewPlant';
      const data =
        (plant
          ? sim?.plant_preview(msg.kind, msg.x, msg.y)
          : sim?.water_preview(msg.kind, msg.x, msg.y)) ?? new Float32Array();
      const outline = data.slice(2);
      const [ok, affordable] = [data[0] === 1, data[1] === 1];
      const answer = { outline, ok, affordable, revision: msg.revision };
      const output = plant ? 0 : (sim?.water_output(msg.kind, msg.x, msg.y) ?? 0);
      post(
        plant ? { type: 'plantPreview', ...answer } : { type: 'waterPreview', output, ...answer },
        [outline.buffer],
      );
      break;
    }
    case 'previewLine':
      previewLine(sim, msg, post);
      break;
    case 'paintZone':
      if (cities.ready && sim?.paint_zone(msg.ax, msg.ay, msg.bx, msg.by, msg.zone)) {
        cities.changed();
        sendEdits(sim, 'brush');
      }
      break;
    case 'fillBlock':
      if (cities.ready && sim?.fill_block(msg.x, msg.y, msg.zone)) {
        cities.changed();
        sendEdits(sim, 'brush');
      }
      break;
    case 'sweepZone':
      if (cities.ready && sim && sweepZones(sim, msg, post)) {
        cities.changed();
        sendEdits(sim, 'brush');
      }
      break;
    case 'previewZones':
      previewZones(sim, msg, post);
      break;
    case 'previewBulldoze':
    case 'previewRoadClass': {
      const answer = pointPreview(sim, msg);
      post(answer.msg, answer.transfer);
      break;
    }
    case 'previewRoad':
    case 'previewGrid':
    case 'previewParallel':
    case 'previewPreset': {
      const a = draftPreview(sim, msg);
      post(a.msg, a.transfer);
      break;
    }
    case 'buildParallel':
    case 'buildPreset': {
      const res = buildOrganic(sim, cities.ready, msg, post);
      if (res === 'retry') break;
      if (res && sim) {
        cities.changed();
        sendEdits(sim, 'build');
      }
      post({ type: 'buildResult', id: msg.id, success: res, end: null });
      break;
    }
    case 'buildGrid': {
      if (sim && cities.ready && retryRoad(sim, msg, post)) break;
      const cursor = new Float32Array(msg.cursor ?? []);
      const points = rawDraft(msg);
      const success =
        !!sim && cities.ready && sim.build_grid_draft(points, cursor, msg.cell, msg.class);
      if (success && sim) {
        cities.changed();
        sendEdits(sim, 'asphalt');
      }
      post({ type: 'buildResult', id: msg.id, success, end: null });
      break;
    }
    case 'inspect': {
      const bus = msg.agent === null ? undefined : sim?.bus_line(msg.agent);
      if (bus !== undefined && sim) {
        inspected = { selection: msg.selection, kind: 'line', id: bus };
        sendInspected(sim);
        break;
      }
      if (msg.agent !== null && sim?.outsider_info(msg.agent)) {
        inspected = { selection: msg.selection, kind: 'outsider', id: msg.agent };
        sendInspected(sim);
        break;
      }
      const citizen = msg.agent === null ? undefined : sim?.citizen_of_agent(msg.agent);
      if (citizen === undefined) {
        inspected = null;
        if (msg.agent !== null) post({ type: 'citizen', selection: msg.selection, citizen: null });
      } else if (sim) {
        inspected = { selection: msg.selection, kind: 'citizen', id: citizen };
        sendInspected(sim);
      }
      break;
    }
    case 'inspectCitizen':
      inspected = { selection: msg.selection, kind: 'citizen', id: msg.citizen };
      if (sim) sendInspected(sim);
      break;
    case 'inspectStop': {
      const line = sim?.line_at(msg.x, msg.y);
      inspected = line === undefined ? null : { selection: msg.selection, kind: 'line', id: line };
      if (sim) sendInspected(sim);
      break;
    }
    case 'inspectStation':
      inspected = { selection: msg.selection, kind: 'station', x: msg.x, y: msg.y };
      if (sim) sendInspected(sim);
      break;
    case 'inspectRailway':
      inspected = { selection: msg.selection, kind: 'railway', x: msg.x, y: msg.y };
      if (sim) sendInspected(sim);
      break;
    case 'inspectPlant':
      inspected = { selection: msg.selection, kind: 'plant', x: msg.x, y: msg.y };
      if (sim) sendInspected(sim);
      break;
    case 'inspectBuilding': {
      inspected =
        msg.building === null
          ? null
          : {
              selection: msg.selection,
              kind: 'building',
              id: msg.building,
            };
      if (sim) sendInspected(sim);
      break;
    }
  }
};
