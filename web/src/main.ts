import { Playback } from './agent-playback';
import { AmbientSound } from './ambient-sound';
import { CityControls } from './city-controls';
import { Inspector } from './inspector';
import { Era, type FromWorker, MapKind, type Stats, type ToWorker } from './protocol';
import { Renderer } from './renderer';
import { setMouths } from './road-junctions';
import { Toolbox } from './toolbox';
import { BuildMenu } from './ui/build-menu';
import { BULLDOZE, CATEGORIES } from './ui/catalog';
import { DebugPanel } from './ui/debug-panel';
import { Guide } from './ui/guide';
import { HistoryButtons } from './ui/history-buttons';
import { NewTown, randomSeed } from './ui/new-town';
import { Notices } from './ui/notices';
import { Popovers } from './ui/popover';
import { RoadDesigner } from './ui/road-designer';
import { Tips } from './ui/tips';
import { TopBar } from './ui/top-bar';
import { renameable } from './ui/town-name';
import { ViewKeyPanel } from './ui/view-key';
import { Views } from './ui/views';

const byId = (id: string): HTMLElement => {
  const el = document.getElementById(id);
  if (!el) throw new Error(`missing #${id} in index.html`);
  return el;
};

const renderer = new Renderer(document.body);
const sound = new AmbientSound(byId('sound') as HTMLButtonElement);
const worker = new Worker(new URL('./sim.worker.ts', import.meta.url), { type: 'module' });
const send = (msg: ToWorker) => worker.postMessage(msg);
const cityControls = new CityControls(send, byId, import.meta.env.DEV);
const popovers = new Popovers();
const newTown = new NewTown(byId, send, () => popovers.close());
new Tips();
const debug = new DebugPanel(byId('debug'));
// The build menu starts tools through the toolbox, which tells the menu what is in use.
const menu = new BuildMenu(
  byId('build-menu'),
  CATEGORIES,
  BULLDOZE,
  {
    pick: (item) => {
      if (item?.tool.kind === 'design' && !tools.locked(item.tool)) designer.open();
      else tools.use(item?.tool ?? null);
    },
    option: (option) => tools.option(option.action),
  },
  popovers,
);
const views = new Views(byId('views'), renderer, popovers);
const tools = new Toolbox(
  send,
  renderer,
  { hint: menu.hint, readout: byId('road-readout') },
  views,
  () => {
    if (tools.active) designer.close();
    menu.show(tools.selection);
  },
);
const designer = new RoadDesigner(send, {
  draw: (roadClass) => tools.use({ kind: 'road', roadClass }),
  listed: () => menu.setOwnRoads(),
  opened() {
    tools.use(null);
    menu.closeCategory();
    popovers.close();
  },
});
const { roads, zoning, power, fire, schools, stops } = tools;
const undoRedo = new HistoryButtons(menu.bar, send, renderer, () => tools.dropDrafts());
const topBar = new TopBar(byId, popovers, {
  setSpeed,
  openCategory: (id, focus) => menu.openCategory(id, focus),
  setFires: (on) => send({ type: 'setFires', on }),
  showPoint: visit,
});
/** Moves the camera to a place, letting go of anyone it follows. */
function visit(x: number, y: number) {
  inspector.setFollow(false);
  renderer.showPoint(x, y);
}
const places = {
  bearing: (x: number, y: number) => renderer.bearing(x, y),
  showPoint: visit,
  openCategory: (id: string, focus: boolean) => menu.openCategory(id, focus),
};
const notices = new Notices(byId('notices'), byId('signs-setting'), {
  ...places,
  mark: (items) => menu.setNeeds(items),
});
const guide = new Guide(byId, { ...places, sample: (on) => renderer.setSample(on) });
const viewKey = new ViewKeyPanel(byId, {
  ...places,
  close: () => views.pick(null),
  find: (...needs) => notices.find(...needs),
  go: (need, focus) => notices.go(need, focus),
});
views.onChange = (view) => viewKey.show(view);
for (const [heading, button] of [
  ['guide-name', 'guide-rename'],
  ['town-name', 'town-rename'],
])
  renameable(byId(heading), byId(button), (name) => send({ type: 'renameTown', name }));
// Pan keys held when follow starts are ignored until released, so they cannot fight it.
const ignoredCameraKeys = new Set<string>();
const inspector = new Inspector(
  send,
  {
    follow: (agent, seconds) => renderer.follow(agent, seconds),
    setFollowing(on) {
      renderer.setFollowing(on);
      if (!on) return;
      renderer.keyCamera.stopPan();
      for (const key of 'wasd') if (heldCameraKeys.delete(key)) ignoredCameraKeys.add(key);
    },
    highlight: (ground) => renderer.setHighlight(ground),
    showPoint: (x, y) => renderer.showPoint(x, y),
    showLine: (line) => renderer.transit.setPicked(line),
  },
  byId,
);
renderer.onUserPan = () => inspector.setFollow(false);

let prev: Float32Array | undefined;
let curr: Float32Array | undefined;
const playback = new Playback();
let stats: Stats | undefined;
let tickMs = 0;
let roadsSeen = false;
// A city's first zones and buildings appear at once; later changes flash and rise.
let zonesSeen = false;
let buildingsSeen = false;

// Each item's picture is drawn once from the game's own models (M4.6), as soon as the sim has
// said how wide roads are; the debug panel shows how long that took.
let menuDrawn = false;
function drawMenu() {
  const start = performance.now();
  menu.setPictures(renderer.drawPictures(menu.pictures));
  debug.picturesMs = performance.now() - start;
  menuDrawn = true;
}

worker.onmessage = (e: MessageEvent<FromWorker>) => {
  const msg = e.data;
  if (msg.type === 'fire') {
    topBar.setFires(msg.fires);
    notices.setFires(msg.fires);
  } else if (msg.type === 'power') guide.setPlants(msg.plants);
  if (designer.receive(msg)) {
    if (msg.type !== 'presetDesigns') return;
    if (!menuDrawn) drawMenu();
    notices.setNews(
      msg.dividersNew
        ? ['Barriers now work', 'Cars keep to their side of one. Click to close']
        : null,
    );
    return;
  }
  if (power.receive(msg) || fire.receive(msg) || schools.receive(msg) || stops.receive(msg)) return;
  if (msg.type === 'cityStatus') {
    cityControls.receive(msg);
    topBar.setCity(msg);
  } else if (msg.type === 'cityFile' || msg.type === 'commandLog') {
    void cityControls.receiveFile(msg);
  } else if (msg.type === 'townName') {
    topBar.setName(msg.name);
    byId('guide-name').textContent = byId('town-name').textContent = msg.name;
  } else if (msg.type === 'advice') {
    notices.set(msg.signs);
  } else if (msg.type === 'cityReset') {
    guide.reset();
    menu.setPrices(msg.prices);
    tools.setPrices(msg.prices);
    inspector.prices = msg.prices;
    tools.use(null);
    menu.closeCategory();
    inspector.select(null);
    stopKeyCamera();
    pointer = null;
    zoning.reset();
    roads.reset();
    prev = curr = undefined;
    stats = undefined;
    undoRedo.set(null);
    roadsSeen = zonesSeen = buildingsSeen = false;
    playback.reset();
    setSpeed(msg.speed);
  } else if (msg.type === 'land') {
    renderer.setLand(msg.river, msg.edges);
  } else if (msg.type === 'mapPreview') {
    newTown.receive(msg);
  } else if (msg.type === 'roads') {
    guide.setRoads(msg.segments);
    setMouths(msg.segments, msg.mouths, msg.bays);
    renderer.setRoads(msg.segments, msg.bounds, !roadsSeen);
    renderer.setBridges(msg.bridges);
    roadsSeen = true;
    zoning.cityChanged();
    // Retry a hover sent before WASM was ready, or after the topology changed.
    roads.roadsChanged();
  } else if (
    msg.type === 'roadPreview' ||
    msg.type === 'gridPreview' ||
    msg.type === 'bulldozePreview' ||
    msg.type === 'roadClassPreview' ||
    msg.type === 'buildResult'
  ) {
    roads.receive(msg);
  } else if (msg.type === 'zones') {
    guide.setZones(msg.cells);
    renderer.setZones(msg.cells, msg.layout, zonesSeen);
    zonesSeen = true;
  } else if (msg.type === 'pollution') {
    viewKey.setCells(msg.cells, msg.layout, msg.mood);
    renderer.ground.setPollution(msg.cells, msg.layout, msg.mood);
  } else if (msg.type === 'traffic') {
    renderer.ground.setTraffic(msg.segments);
  } else if (msg.type === 'services') {
    renderer.ground.setServices(msg.lots);
  } else if (msg.type === 'taxes') {
    renderer.ground.setTaxes(msg.lots);
  } else if (msg.type === 'parks') {
    renderer.setParks(msg.parks, msg.ids);
  } else if (msg.type === 'schoolView') {
    renderer.ground.schools.set(msg);
  } else if (msg.type === 'lots') {
    renderer.setLots(msg.rings);
  } else if (msg.type === 'zoneColors') {
    renderer.setZoneColors(msg.loose, msg.lots);
    zoning.cityChanged();
  } else if (msg.type === 'zoneRefused') {
    zoning.refuse(msg.demolished);
  } else if (msg.type === 'buildings') {
    renderer.setBuildings(msg, buildingsSeen);
    if (msg.paintOnly) return;
    buildingsSeen = true;
    sound.setBuildings(msg.data);
    zoning.cityChanged();
    roads.buildingsChanged();
    undoRedo.buildingsChanged();
  } else if (msg.type === 'citizen') {
    inspector.receive(msg.selection, msg.citizen);
  } else if (msg.type === 'building') {
    inspector.receiveBuilding(msg.selection, msg.building);
  } else if (msg.type === 'station') {
    inspector.receiveStation(msg.selection, msg.station);
  } else if (msg.type === 'plant') {
    inspector.receivePlant(msg.selection, msg.plant);
  } else if (msg.type === 'line') {
    inspector.receiveLine(msg.selection, msg.line);
  } else if (msg.type === 'zonePreview') {
    zoning.receive(msg);
  } else if (msg.type === 'historyResult' || msg.type === 'historyPreview') {
    undoRedo.receive(msg);
  } else {
    let spare = curr;
    if (playback.push(msg.stats.tick, performance.now())) [spare, prev] = [prev, curr];
    // Hand the frame no longer drawn back for refilling, so frames allocate nothing.
    if (spare)
      worker.postMessage({ type: 'spareAgents', agents: spare } satisfies ToWorker, [spare.buffer]);
    curr = msg.agents;
    stats = msg.stats;
    tickMs = msg.tickMs;
    renderer.setTime(stats.secondOfDay);
    power.setBalance(stats.balance);
    renderer.setEra(stats.era);
    // Nothing is locked in a town, so its menu needs no update as people come and go.
    const village = stats.era === Era.Village;
    const needed = village ? Math.max(0, stats.townPopulation - stats.population) : 0;
    tools.setEra(stats.era, needed);
    menu.setEra(stats.era, needed);
    renderer.drawSignals(msg.signals, msg.crosswalks);
    undoRedo.set(msg.history);
  }
};

// `?test` on the dev server: everything unlocked, in a city saved apart from the player's own.
const test = import.meta.env.DEV && new URLSearchParams(location.search).has('test');
// A first visit starts by a river of its own (ADR 0074).
const seed = test ? 1 : randomSeed();
send({ type: 'init', seed, cols: 60, rows: 60, agents: 0, grid: false, map: MapKind.River, test });

let speed = 1;
function setSpeed(s: number) {
  speed = s;
  playback.setSpeed(s, performance.now());
  send({ type: 'setSpeed', speed: s });
  topBar.showSpeed(s);
}

const canvas = renderer.renderer.domElement;
let downX = 0;
let downY = 0;
/** The hand has moved more than a click's worth since the press, wherever it is now. */
let moved = false;
canvas.addEventListener('pointerdown', (e) => {
  downX = e.clientX;
  downY = e.clientY;
  moved = false;
  if (stops.active) stops.press(e.button, renderer.pick(e.clientX, e.clientY));
  if (zoning.zone === null || e.button !== 0) return;
  zoning.press(renderer.pick(e.clientX, e.clientY));
  // Keep getting moves and the release even if the drag leaves the canvas.
  canvas.setPointerCapture(e.pointerId);
});
canvas.addEventListener('pointerup', (e) => {
  // Treat it as a click only if the pointer barely moved, so panning still works.
  const still = Math.hypot(e.clientX - downX, e.clientY - downY) <= 4;
  moved ||= !still;
  if (zoning.zone !== null) {
    if (!zoning.release(renderer.pick(e.clientX, e.clientY), moved) && e.button === 2)
      tools.use(null);
    return;
  }
  if (power.active) return power.release(e.button, still, renderer.pick(e.clientX, e.clientY));
  if (fire.active) return fire.release(e.button, still, renderer.pick(e.clientX, e.clientY));
  if (schools.active) return schools.release(e.button, still, renderer.pick(e.clientX, e.clientY));
  if (stops.active) return stops.release(e.button, !moved, renderer.pick(e.clientX, e.clientY));
  if (!roads.mode) {
    if (e.button === 0 && still) {
      const agent = renderer.carAt(e.clientX, e.clientY);
      const thing = agent === null ? renderer.thingAt(e.clientX, e.clientY) : null;
      const at = { x: e.clientX, y: e.clientY };
      if (thing?.kind === 'station') inspector.selectStation(thing.x, thing.y, at);
      else if (thing?.kind === 'plant') inspector.selectPlant(thing.x, thing.y, at);
      else if (thing?.kind === 'stop') inspector.selectStop(thing.x, thing.y, at);
      else if (thing) inspector.selectBuilding(thing.id, at);
      else inspector.select(agent, at);
    }
    return;
  }
  if (e.button === 2) return tools.use(null);
  if (e.button !== 0 || !still) return;
  const p = renderer.pick(e.clientX, e.clientY);
  if (p) roads.click(p, e.shiftKey, e);
});
// The last cursor position over the canvas, so previews can follow a moving camera.
let pointer: { clientX: number; clientY: number } | null = null;
function hover(e: { clientX: number; clientY: number }) {
  pointer = e;
  moved ||= Math.hypot(e.clientX - downX, e.clientY - downY) > 4;
  if (zoning.zone !== null) return zoning.hover(renderer.pick(e.clientX, e.clientY), moved);
  if (power.active) return power.hover(renderer.pick(e.clientX, e.clientY), e);
  if (fire.active) return fire.hover(renderer.pick(e.clientX, e.clientY));
  if (schools.active) return schools.hover(renderer.pick(e.clientX, e.clientY));
  if (stops.active) return stops.hover(renderer.pick(e.clientX, e.clientY));
  if (roads.mode) return roads.hover(renderer.pick(e.clientX, e.clientY), e);
  if (views.shown) viewKey.hover(renderer.pick(e.clientX, e.clientY), e);
}
canvas.addEventListener('pointermove', (e) => {
  // A right press while the left button zones arrives as a move; it drops the drag.
  if (e.button !== 2 || !zoning.cancelDrag()) hover(e);
});
canvas.addEventListener('pointercancel', () => zoning.cancelDrag());
canvas.addEventListener('pointerleave', (e) => {
  pointer = null;
  viewKey.hover(null, e);
  power.hover(null);
  fire.hover(null);
  schools.hover(null);
  stops.hover(null);
  zoning.leave();
  roads.leave();
});
canvas.addEventListener('contextmenu', (e) => e.preventDefault());

// --- keyboard camera: held W/A/S/D pan along the ground, Q/E turn, relative to the view ---
/** [right, forward, turn left] per key; speeds and easing live in `KeyCamera`. */
const CAMERA_KEYS: Record<string, [number, number, number]> = {
  w: [0, 1, 0],
  a: [-1, 0, 0],
  s: [0, -1, 0],
  d: [1, 0, 0],
  q: [0, 0, 1],
  e: [0, 0, -1],
};
const TEXT_ENTRY = 'input, textarea, select, [contenteditable]:not([contenteditable="false"])';
const heldCameraKeys = new Set<string>();
function moveWithKeys(seconds: number) {
  const input = [0, 0, 0];
  for (const key of heldCameraKeys) for (let i = 0; i < 3; i++) input[i] += CAMERA_KEYS[key][i];
  // Panning takes the camera back from follow; turning orbits the followed car.
  if (input[0] !== 0 || input[1] !== 0) inspector.setFollow(false);
  if (renderer.keyCamera.update(input[0], input[1], input[2], seconds)) zoning.cameraMoved();
}
function stopKeyCamera() {
  heldCameraKeys.clear();
  renderer.keyCamera.stop();
}
// Keyup can go missing when the page loses focus or a modifier is down, so stop on those.
addEventListener('keyup', (e) => {
  if (e.key === 'Shift') roads.setShift(false);
  heldCameraKeys.delete(e.key.toLowerCase());
  ignoredCameraKeys.delete(e.key.toLowerCase());
});
addEventListener('blur', () => {
  stopKeyCamera();
  roads.setShift(false);
});
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'hidden') stopKeyCamera();
});
addEventListener('focusin', (e) => {
  if ((e.target as HTMLElement | null)?.closest?.(TEXT_ENTRY)) stopKeyCamera();
});

/** Esc closes an open panel first, then puts the tool away, closes the item row, and last
 * closes the inspector. */
function cancel() {
  if (popovers.close() || designer.close() || tools.cancel() || menu.closeCategory()) return;
  inspector.select(null);
}

addEventListener('keydown', (e) => {
  // Undo and redo work in any tool, but not while typing.
  if (!(e.target as HTMLElement | null)?.closest?.(TEXT_ENTRY))
    if (designer.undoKey(e) || undoRedo.key(e)) return;
  if (!['Meta', 'Control', 'Shift'].includes(e.key)) undoRedo.cancelKey();
  // Holding Shift places road points freely (no angle, guide or length snapping).
  if (e.key === 'Shift') roads.setShift(true);
  // Keep browser shortcuts, held keys and text entry from toggling tools or panning.
  if (e.ctrlKey || e.metaKey || e.altKey) {
    stopKeyCamera();
    return;
  }
  if (e.isComposing) return;
  const target = e.target as HTMLElement | null;
  if (target?.closest(TEXT_ENTRY)) {
    // Esc still closes the panel holding the field, such as the ☰ menu's share link.
    if (e.key === 'Escape') popovers.close() || designer.close();
    return;
  }
  if (designer.key(e)) return;
  const cameraKey = e.key.toLowerCase();
  if (Object.hasOwn(CAMERA_KEYS, cameraKey)) {
    if (!ignoredCameraKeys.has(cameraKey)) heldCameraKeys.add(cameraKey);
    return;
  }
  if (e.repeat) return;
  // Space activates a focused button natively; it must not also pause the sim.
  if (e.key === ' ' && target?.closest('button, a[href], [role="button"]')) return;
  if (e.key === 'Escape') return cancel();
  if (e.key === '/') {
    e.preventDefault?.();
    return menu.openFind();
  }
  // With the page itself in focus Tab swaps what is being built; on a control it moves on.
  if (e.key === 'Tab' && !e.shiftKey && !target?.closest('button') && menu.unfold(true))
    return e.preventDefault?.();
  if (debug.key(e.key) || tools.key(e.key) || views.key(e.key)) return;
  const key = e.key.toLowerCase();
  if (key === 'f') inspector.toggleFollow();
  else if (key === 'n') sound.toggle();
  else if (key === ' ') setSpeed(speed === 0 ? 1 : 0);
  else if (key === '1') setSpeed(1);
  else if (key === '2') setSpeed(3);
  else if (key === '3') setSpeed(10);
});

// A control clicked with the pointer gives the keyboard back to the game: Space pauses and Tab
// swaps what is being built, instead of pressing that control again.
document.addEventListener('click', (e) => {
  const control = document.activeElement as HTMLElement | null;
  if (e.detail > 0 && control?.closest('button')) control.blur();
});

// --- frame loop ---
let fps = 60;
let lastFrame = performance.now();
function frame() {
  const now = performance.now();
  fps = fps * 0.95 + (1000 / Math.max(now - lastFrame, 1)) * 0.05;
  const seconds = (now - lastFrame) / 1000;
  moveWithKeys(seconds);
  lastFrame = now;
  if (curr) {
    // Comings and goings take game time, but never so little that they flash by.
    const passed = Math.min(seconds, 0.1) * Math.min(speed, 3);
    renderer.drawAgents(prev, curr, playback.between(now, speed === 0), inspector.selected, passed);
  }
  inspector.update(seconds);
  // A camera move slides the ground under a still cursor; ask again what the cursor is over.
  if (renderer.render() && pointer) hover(pointer);
  sound.update(now / 1000, curr, stats?.secondOfDay ?? 43200, renderer.listener());
  topBar.draw(stats, Date.now());
  guide.draw(stats, tools.active);
  // The welcome sign leaves room for one more.
  viewKey.draw();
  notices.draw(guide.visible ? 1 : 3, viewKey.need);
  debug.draw(stats, fps, tickMs);
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
if (import.meta.env.DEV) Object.assign(window, { renderer, sound });
