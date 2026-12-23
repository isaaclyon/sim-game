// Runs the WASM sim on a fixed-timestep clock, off the main thread.

import { CitySession } from './city-session';
import { CivicSender } from './civic-worker';
import { DesignSender } from './designs-worker';
import { gridPreview, rawDraft, roadPreview, warnings } from './drafts';
import { historyCommand, readHistory } from './history-worker';
import { readBuilding, readCitizen, readLine, readPlant, readStation } from './inspect-worker';
import { LandSender } from './land-worker';
import { OverlaySender } from './overlay-worker';
import init, { type Sim } from './pkg/sim_wasm';
import { buildLine, PowerSender, previewLine } from './power-worker';
import type { FromWorker, RoadClass, ToWorker } from './protocol';
import { readPrices, readStats } from './stats-worker';
import { TownSender } from './town-worker';
import { WaterSender } from './water-worker';

/** If the sim falls this far behind, drop the backlog instead of spiralling. */
const MAX_TICKS_PER_STEP = 20;

let sim: Sim | undefined;
let tickMs = 100;
let speed = 1;
let backlogMs = 0;
let last = performance.now();
let zonesVersion = -1;
let lotsVersion = -1;
let buildingsVersion = -1;
let buildingsSentAt = -Infinity;
let pollutionVersion = -1;
let pollutionSentAt = -Infinity;
/** One inspector subject. Citizens persist even while their travel slot is hidden. */
type Inspected =
  | { selection: number; kind: 'citizen' | 'building' | 'line'; id: number }
  | { selection: number; kind: 'station' | 'plant'; x: number; y: number };
let inspected: Inspected | null = null;
/** Full meshes are expensive; faster simulation must not flood the main thread. */
const BUILDING_SNAPSHOT_INTERVAL_MS = 250;
/** Pollution changes slowly (every 10 sim seconds) and its grid can be large. */
const POLLUTION_SNAPSHOT_INTERVAL_MS = 1000;
/** Screens draw about 60 frames a second; ticks between frames only change the next one. */
const FRAME_INTERVAL_MS = 1000 / 60;
let frameSentAt = -Infinity;
let frameDue = false;
let lastTickMs = 0;
/** Agent buffers the page has returned (`spareAgents`), refilled instead of allocating. */
const spareAgents: ArrayBuffer[] = [];

function post(msg: FromWorker, transfer: Transferable[] = []) {
  self.postMessage(msg, { transfer });
}

function sendZonesIfChanged(s: Sim) {
  const version = s.zones_version();
  if (version === zonesVersion) return;
  zonesVersion = version;
  const cells = s.zone_cells();
  const [x0, y0, cell, cols, rows] = s.zone_layout();
  post({ type: 'zones', cells, layout: [x0, y0, cell, cols, rows] }, [cells.buffer]);
}

function sendLotsIfChanged(s: Sim) {
  const version = s.lots_version();
  if (version === lotsVersion) return;
  lotsVersion = version;
  const rings = s.lot_outlines();
  post({ type: 'lots', rings }, [rings.buffer]);
}

function sendBuildingsIfChanged(s: Sim, force = false) {
  const version = s.buildings_version();
  if (version === buildingsVersion) return;
  const now = performance.now();
  if (!force && now - buildingsSentAt < BUILDING_SNAPSHOT_INTERVAL_MS) return;
  buildingsVersion = version;
  buildingsSentAt = now;
  const data = s.building_snapshot();
  const ids = s.building_ids();
  post({ type: 'buildings', data, ids }, [data.buffer, ids.buffer]);
}

function sendPollutionIfChanged(s: Sim, force = false) {
  const version = s.ground_version();
  if (version === pollutionVersion) return;
  const now = performance.now();
  if (!force && now - pollutionSentAt < POLLUTION_SNAPSHOT_INTERVAL_MS) return;
  pollutionVersion = version;
  pollutionSentAt = now;
  const cells = s.pollution_cells();
  const mood = s.mood_cells();
  const [x0, y0, cell, cols, rows] = s.pollution_layout();
  post({ type: 'pollution', cells, mood, layout: [x0, y0, cell, cols, rows] }, [
    cells.buffer,
    mood.buffer,
  ]);
}

const land = new LandSender(post);
const fire = new CivicSender(post);
const power = new PowerSender(post);
const water = new WaterSender(post);
const overlays = new OverlaySender(post);
const town = new TownSender(post);
const designs = new DesignSender(post);

/** After an edit: zoning can add alleys, and road edits can recut lots (ADR 0016). */
function sendEdits(s: Sim) {
  fire.sendIfChanged(s, true);
  land.sendIfChanged(s);
  sendZonesIfChanged(s);
  sendLotsIfChanged(s);
  sendBuildingsIfChanged(s, true);
  power.sendIfChanged(s, true);
  water.sendIfChanged(s, true);
  sendPollutionIfChanged(s, true);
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
  zonesVersion = lotsVersion = buildingsVersion = pollutionVersion = -1;
  buildingsSentAt = pollutionSentAt = -Infinity;
  land.reset();
  fire.reset();
  power.reset();
  water.reset();
  overlays.reset();
  inspected = null;
  post({ type: 'cityReset', speed, prices: readPrices() });
  town.reset(next);
  designs.reset(next);
  sendEdits(next);
});
let started = false;

/** The agent snapshot in a returned buffer when one is big enough, else in a roomier new one. */
function agentSnapshot(s: Sim): Float32Array {
  const spare = spareAgents.pop();
  let out = spare ? new Float32Array(spare) : new Float32Array();
  let n = s.agent_snapshot_into(out);
  if (n > out.length) {
    out = new Float32Array(Math.ceil(n * 1.25));
    n = s.agent_snapshot_into(out);
  }
  return out.subarray(0, n);
}

function sendFrame(s: Sim, perTick = 0) {
  frameSentAt = performance.now();
  frameDue = false;
  const agents = agentSnapshot(s);
  const signals = s.signal_snapshot();
  const frame = { agents, signals, stats: readStats(s), history: readHistory(s) };
  post({ type: 'frame', ...frame, tickMs: perTick }, [agents.buffer, signals.buffer]);
  sendCitizen(s);
  sendBuilding(s);
  sendStation(s);
  sendPlant(s);
  sendLine(s);
}

/** Details of the selected citizen, sent only while someone is selected. */
function sendCitizen(s: Sim) {
  if (inspected?.kind !== 'citizen') return;
  const citizen = readCitizen(s, inspected.id);
  post({ type: 'citizen', selection: inspected.selection, citizen });
  if (!citizen) inspected = null;
}

function sendLine(s: Sim) {
  if (inspected?.kind !== 'line') return;
  const line = readLine(s, inspected.id);
  post({ type: 'line', selection: inspected.selection, line });
  if (!line) inspected = null;
}

function sendStation(s: Sim) {
  if (inspected?.kind !== 'station') return;
  const station = readStation(s, inspected.x, inspected.y);
  post({ type: 'station', selection: inspected.selection, station });
  if (!station) inspected = null;
}

function sendPlant(s: Sim) {
  if (inspected?.kind !== 'plant') return;
  const plant = readPlant(s, inspected.x, inspected.y);
  post({ type: 'plant', selection: inspected.selection, plant });
  if (!plant) inspected = null;
}

/** One building only, using the same live query contract as citizen inspection. */
function sendBuilding(s: Sim) {
  if (inspected?.kind !== 'building') return;
  const building = readBuilding(s, inspected.id);
  post({ type: 'building', selection: inspected.selection, building });
  if (!building) inspected = null;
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
      sendBuildingsIfChanged(sim);
      power.sendIfChanged(sim);
      water.sendIfChanged(sim);
      sendPollutionIfChanged(sim);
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
      // Two cover the page's previous and current frames; more would only hold memory.
      if (spareAgents.length < 2) spareAgents.push(msg.agents.buffer as ArrayBuffer);
      break;
    case 'newCity':
      await cities.newCity(msg);
      break;
    case 'previewRiver':
      land.preview(msg.seed);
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
        sendBuildingsIfChanged(sim, true);
        power.sendIfChanged(sim, true);
        water.sendIfChanged(sim, true);
        sendPollutionIfChanged(sim, true);
        fire.sendIfChanged(sim, true);
        overlays.send(sim, true);
        town.send(sim, true);
      }
      break;
    case 'renameTown':
      if (cities.ready && sim && town.rename(sim, msg.name)) cities.changed();
      break;
    case 'quoteDesign':
    case 'saveDesign':
    case 'hideDesign':
      if (cities.ready && sim && designs.receive(sim, msg)) cities.changed();
      break;
    case 'spawn':
      if (cities.ready && sim?.spawn_agents(msg.count)) cities.changed();
      break;
    case 'buildRoad': {
      // Capture the sim-guided control before the build changes the network.
      const draft =
        msg.chain && sim && cities.ready ? sim.road_draft(rawDraft(msg), false, msg.class) : null;
      const control: [number, number] | undefined =
        draft?.[0] === 3 ? [draft[8], draft[9]] : undefined;
      const built = sim && cities.ready ? sim.build_draft(rawDraft(msg), msg.class) : null;
      const end: [number, number] | null = built?.length === 2 ? [built[0], built[1]] : null;
      if (end && sim) {
        cities.changed();
        sendEdits(sim);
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
      if (
        cities.ready &&
        sim &&
        (msg.type === 'setRoadClass'
          ? sim.set_road_class(msg.x, msg.y, msg.class)
          : sim.delete_road(msg.x, msg.y))
      ) {
        cities.changed();
        sendEdits(sim);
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
        sendEdits(sim);
      }
      break;
    case 'buildLine':
      if (buildLine(sim, msg, cities.ready, post) && sim) {
        cities.changed();
        sendEdits(sim);
      }
      break;
    case 'undo':
    case 'redo':
    case 'previewHistory':
      if (historyCommand(sim, msg, cities.ready, post) && sim) {
        cities.changed();
        sendEdits(sim);
      }
      break;
    case 'placeStop':
    case 'previewStop':
    case 'placeStation':
    case 'previewStation':
    case 'placeSchool':
    case 'previewSchool':
    case 'setFires':
    case 'setUnits':
      if (fire.command(sim, msg, cities.ready) && sim) {
        cities.changed();
        sendEdits(sim);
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
        sendEdits(sim);
      }
      break;
    case 'fillBlock':
      if (cities.ready && sim?.fill_block(msg.x, msg.y, msg.zone)) {
        cities.changed();
        sendEdits(sim);
      }
      break;
    case 'previewBlock': {
      const outline = sim?.block_preview(msg.x, msg.y) ?? new Float32Array();
      post({ type: 'blockPreview', outline, revision: msg.revision }, [outline.buffer]);
      break;
    }
    case 'previewBulldoze': {
      const segment = sim?.bulldoze_preview(msg.x, msg.y) ?? new Float32Array();
      post({ type: 'bulldozePreview', segment, revision: msg.revision }, [segment.buffer]);
      break;
    }
    case 'previewRoadClass': {
      const segment = sim?.class_preview(msg.x, msg.y, msg.class) ?? new Float32Array();
      const cost = segment.length > 0 ? (sim?.class_cost(msg.x, msg.y, msg.class) ?? null) : null;
      const affordable = cost !== null && !!sim?.can_afford(cost);
      const from = (sim?.class_from(msg.x, msg.y, msg.class) ?? null) as RoadClass | null;
      const { x, y, revision } = msg;
      const news = warnings(
        sim?.class_cut_off(x, y, msg.class),
        sim?.road_clearance([x, y], msg.class),
      );
      post({ type: 'roadClassPreview', segment, from, cost, affordable, revision, ...news }, [
        segment.buffer,
      ]);
      break;
    }
    case 'previewRoad':
    case 'previewGrid': {
      const answer = msg.type === 'previewRoad' ? roadPreview(sim, msg) : gridPreview(sim, msg);
      post(answer.msg, answer.transfer);
      break;
    }
    case 'buildGrid': {
      const cursor = new Float32Array(msg.cursor ?? []);
      const points = rawDraft(msg);
      const success =
        !!sim && cities.ready && sim.build_grid_draft(points, cursor, msg.cell, msg.class);
      if (success && sim) {
        cities.changed();
        sendEdits(sim);
      }
      post({ type: 'buildResult', id: msg.id, success, end: null });
      break;
    }
    case 'inspect': {
      const bus = msg.agent === null ? undefined : sim?.bus_line(msg.agent);
      if (bus !== undefined && sim) {
        inspected = { selection: msg.selection, kind: 'line', id: bus };
        sendLine(sim);
        break;
      }
      const citizen = msg.agent === null ? undefined : sim?.citizen_of_agent(msg.agent);
      if (citizen === undefined) {
        inspected = null;
        if (msg.agent !== null) post({ type: 'citizen', selection: msg.selection, citizen: null });
      } else if (sim) {
        inspected = { selection: msg.selection, kind: 'citizen', id: citizen };
        sendCitizen(sim);
      }
      break;
    }
    case 'inspectCitizen':
      inspected = { selection: msg.selection, kind: 'citizen', id: msg.citizen };
      if (sim) sendCitizen(sim);
      break;
    case 'inspectStop': {
      const line = sim?.line_at(msg.x, msg.y);
      inspected = line === undefined ? null : { selection: msg.selection, kind: 'line', id: line };
      if (sim) sendLine(sim);
      break;
    }
    case 'inspectStation':
      inspected = { selection: msg.selection, kind: 'station', x: msg.x, y: msg.y };
      if (sim) sendStation(sim);
      break;
    case 'inspectPlant':
      inspected = { selection: msg.selection, kind: 'plant', x: msg.x, y: msg.y };
      if (sim) sendPlant(sim);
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
      if (sim) sendBuilding(sim);
      break;
    }
  }
};
