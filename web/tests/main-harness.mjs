import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { extname } from 'node:path';
import { createContext, SourceTextModule, SyntheticModule } from 'node:vm';

import * as protocol from '../src/protocol.ts';
import { FakeElement, fakeDocument } from './fake-dom.mjs';

// Exercise main.ts's event handlers without a WebGL context or a running clock. `catalog`, if
// given, may change the build menu's list (`src/ui/catalog.ts`) before the menu is built.
/** A price list like the sim's, for `cityReset` replies. */
const plantPrice = (cost, upkeep, facts) => ({
  ...{ cost, upkeep, most: 0, night: 0, least: 0, capacity: 0, air: 0, noise: 0, fuel: 0 },
  ...facts,
});
/** An answer to a `previewZones` request: one block, already zoned. */
export const zonePreview = (request) => ({
  type: 'zonePreview',
  revision: request.revision,
  outlines: new Float32Array([3, 0, 0, 100, 0, 100, 100]),
  changes: new Float32Array(),
  closing: new Float32Array(),
  gone: new Float32Array(),
  roads: new Float32Array(),
});
export const PRICES = {
  plants: [
    plantPrice(20000, 120, { most: 9000, night: 9000, least: 9000, air: 4, noise: 1 }),
    plantPrice(4000, 5, { most: 1600 }),
    plantPrice(4000, 15, { most: 900, night: 900, least: 200 }),
    plantPrice(6000, 15, { most: 3000, night: 3000, air: 1, noise: 0.5, fuel: 8 }),
    plantPrice(22000, 15, { most: 1500, night: 1500, least: 1500 }),
    plantPrice(100000, 160, { most: 20000, night: 20000, least: 20000 }),
    plantPrice(3000, 5, { capacity: 8000 }),
  ],
  line: { cost: 4, upkeep: 0.04, perMetre: true },
  water: [
    { cost: 6000, upkeep: 40 },
    { cost: 4000, upkeep: 20 },
  ],
  station: { cost: 6000, upkeep: 360 },
  schools: [
    { cost: 4000, upkeep: 180, seats: 510 },
    { cost: 7000, upkeep: 315, seats: 1020 },
  ],
  stop: { cost: 500, upkeep: 180 },
};

/** The inspector card's parts that show, one fact per line, as `name: value` for a pair. */
function cardText(card) {
  const lines = [];
  const text = (el) => el.textContent.trim();
  const part = (id) => [...card.descendants()].find((el) => el.id === `inspector-${id}`);
  for (const id of ['title', 'sub', 'alert']) if (!part(id).hidden) lines.push(text(part(id)));
  for (const row of part('people').children) {
    const name = row.querySelector('strong');
    lines.push(name ? `${text(name)}: ${text(row.querySelector('small'))}` : text(row));
  }
  for (const id of ['trip', 'land'])
    if (!part(id).hidden)
      lines.push(
        ...[...part(id).descendants()]
          .filter((el) => el.localName === 'span' || el.classList.contains('spoiled'))
          .map(text),
        ...[...part(id).querySelectorAll('small')].map(text),
      );
  const facts = part('facts').children;
  for (let i = 0; i < facts.length; i += 2) lines.push(`${text(facts[i])}: ${text(facts[i + 1])}`);
  return lines.filter(Boolean).join('\n');
}

export async function tools({ hash = '', clipboard = true, catalog } = {}) {
  const document = fakeDocument(new URL('../index.html', import.meta.url));
  const createElement = document.createElement;
  // A download is a link the game clicks; record it instead of leaving the page.
  document.createElement = (tag) => {
    const el = createElement(tag);
    if (tag === 'a') el.click = () => page.downloads.push({ name: el.download, href: el.href });
    return el;
  };
  /** The page's elements by ID, as main.ts finds them. */
  const elements = new Proxy({}, { get: (_, id) => document.getElementById(id) });
  const canvas = createElement('canvas');
  const leftDragPans = [];
  const messages = [];
  const previews = [];
  const events = {};
  const pans = [];
  // Ground metres per screen pixel; `pick` maps pixels to metres one to one.
  const zoom = { metresPerPixel: 1 };
  const clock = { now: 0, cameraMoved: false };
  const confirm = { answer: false, prompts: [] };
  // City sharing: the page URL, downloads made and text copied.
  const page = {
    /** What `setTimeout` was asked to run; the tests run it. */
    timers: [],
    hash,
    replaced: [],
    downloads: [],
    copied: [],
  };
  // Inspector: the car under the next click, and what the renderer was asked to do.
  const cars = {
    at: null,
    visible: true,
    drawnSelected: [],
    follows: [],
    following: [],
    draws: [],
  };
  const buildings = { at: null };
  // Ambient sound: what main.ts asked of it.
  const sound = { toggles: 0, buildings: [], updates: [] };
  const lightingTimes = [];
  // The build menu's pictures: which models it asked for, and the data URLs it got back.
  const pictures = { asked: [] };
  class AmbientSound {
    toggle() {
      sound.toggles++;
    }
    setBuildings(data) {
      sound.buildings.push(data);
    }
    update(...args) {
      sound.updates.push(args);
    }
  }
  let renderer;
  let worker;
  let frame;
  class Worker {
    constructor() {
      worker = this;
    }
    postMessage(msg) {
      messages.push(msg);
    }
  }
  class Renderer {
    onUserPan = null;
    setTime(time) {
      lightingTimes.push(time);
    }
    setEra(era) {
      this.era = era;
    }
    constructor() {
      renderer = this;
    }
    carAt(x, y) {
      cars.clicked = [x, y];
      return cars.at;
    }
    /** `buildings.at` is a building ID, or what else stands there. */
    thingAt() {
      const { at } = buildings;
      return typeof at === 'number' ? { kind: 'building', id: at } : at;
    }
    follow(agent, seconds) {
      cars.follows.push([agent, seconds]);
      return cars.visible;
    }
    setFollowing(on) {
      cars.following.push(on);
    }
    render() {
      return clock.cameraMoved;
    }
    keyCamera = {
      update(right, forward, turn, seconds) {
        pans.push([right, forward, turn, seconds]);
        return right !== 0 || forward !== 0 || turn !== 0;
      },
      stop() {
        pans.push('stop');
      },
      stopPan() {
        pans.push('stopPan');
      },
    };
    drawAgents(...args) {
      cars.draws.push(args);
      const selected = args[3];
      cars.drawnSelected.push(selected);
    }
    drawSignals() {}
    drawPictures(list) {
      pictures.asked.push(list);
      return new Map(
        list.map((p) => [Object.values(p).join(':'), `data:image/png;base64,${p.kind}`]),
      );
    }
    setRoads(segments, bounds, fitCamera) {
      previews.push({ type: 'roads', segments, bounds, fitCamera });
    }
    setLand(river) {
      previews.push({ type: 'land', river });
    }
    setBridges(bridges) {
      previews.push({ type: 'bridges', bridges });
    }
    setTrafficView(on) {
      previews.push({ type: 'trafficView', on });
    }
    setHighlight(ground) {
      previews.push({ type: 'highlight', ground });
    }
    setSample(on) {
      previews.push({ type: 'sample', on });
    }
    bearing(x, y) {
      return { distance: Math.hypot(x, y), degrees: 90 };
    }
    setBuildings(_data, _ids, rise) {
      previews.push({ type: 'buildings', rise });
    }
    listener() {
      return { x: 1, y: 2, distance: 300 };
    }
    renderer = { domElement: canvas };
    pick(x, z) {
      return { x, z };
    }
    metresPerPixel() {
      return zoom.metresPerPixel;
    }
    setPreview(stops, a, b, roadClass, reclass, bridges) {
      previews.push({ type: 'road', stops, a, b, roadClass, reclass, bridges });
    }
    setGuides(lines) {
      previews.push({ type: 'guides', lines });
    }
    setAngles(marks) {
      previews.push({ type: 'angles', marks });
    }
    setZoningVisible(visible) {
      previews.push({ type: 'zoningVisible', visible });
    }
    setLeftDragPans(on) {
      leftDragPans.push(on);
    }
    setZonePreview(preview, zone) {
      previews.push({ type: 'zoning', preview, zone });
    }
    setZones(cells, layout, flash) {
      previews.push({ type: 'zones', cells, layout, flash });
    }
    setBulldozePreview(segment) {
      previews.push({ type: 'bulldoze', segment });
    }
    setCutOff(cutOff) {
      if (cutOff) previews.push({ type: 'cutOff', cutOff });
    }
    setUpgradePreview(segment, ok, roadClass) {
      previews.push({ type: 'upgrade', segment, ok, roadClass });
    }
    setGridPreview(roads, dropped, edge, ok, roadClass) {
      previews.push({ type: 'grid', roads, dropped, edge, ok, roadClass });
    }
    setLots(rings) {
      previews.push({ type: 'lots', rings });
    }
    setPower(plants, lines, buildings) {
      previews.push({ type: 'power', plants, lines, buildings });
    }
    setPowerView(on) {
      previews.push({ type: 'powerView', on });
    }
    setWater(pieces, buildings) {
      previews.push({ type: 'water', pieces, buildings });
    }
    setWaterView(on) {
      previews.push({ type: 'waterView', on });
    }
    setFire(fire) {
      previews.push({ type: 'fire', fire });
    }
    setSchools(schools) {
      previews.push({ type: 'schools', schools });
    }
    setBusView(on) {
      previews.push({ type: 'busView', on });
    }
    showVias() {}
    transit = {
      set: (stops, routes) => previews.push({ type: 'transit', stops, routes }),
      preview: (way) => previews.push({ type: 'busDraft', way }),
      setDrawing: (line) => previews.push({ type: 'drawing', line }),
      setPicked: (line) => previews.push({ type: 'pickedLine', line }),
    };
    setFireView(on) {
      previews.push({ type: 'fireView', on });
    }
    showPoint(x, y) {
      previews.push({ type: 'showPoint', x, y });
    }
    setHistoryPreview(remove, restore, ok) {
      previews.push({ type: 'history', remove, restore, ok });
    }
    setPlantPreview(outline, ok) {
      previews.push({ type: 'plant', outline, ok });
    }
    setLinePreview(ends, a, b, ok) {
      previews.push({ type: 'line', ends, a, b, ok });
    }
    setPollutionView(view) {
      previews.push({ type: 'pollutionView', view });
    }
    ground = {
      setPollution: (cells, layout, mood) =>
        previews.push({ type: 'pollution', cells, layout, mood }),
      setTraffic: (segments) => previews.push({ type: 'traffic', segments }),
      setServices: (lots) => previews.push({ type: 'services', lots }),
      setTaxes: () => {},
      schools: { set: () => {} },
    };
  }
  const context = createContext({
    innerWidth: 1000,
    innerHeight: 700,
    document,
    location: {
      get hash() {
        return page.hash;
      },
      href: `https://example.test/game/${hash}`,
      pathname: '/game/',
      search: '',
    },
    history: {
      replaceState(_state, _title, url) {
        page.replaced.push(url);
        page.hash = '';
      },
    },
    navigator: {
      clipboard: {
        async writeText(text) {
          if (!clipboard) throw new Error('denied');
          page.copied.push(text);
        },
      },
    },
    Blob,
    Response,
    CompressionStream,
    DecompressionStream,
    atob,
    btoa,
    setTimeout: (fn) => page.timers.push(fn),
    clearTimeout: (n) => {
      if (n) page.timers[n - 1] = null;
    },
    setInterval: () => 0,
    clearInterval: () => {},
    Element: FakeElement,
    HTMLElement: FakeElement,
    URL,
    Worker,
    confirm: (prompt) => {
      confirm.prompts.push(prompt);
      return confirm.answer;
    },
    performance: { now: () => clock.now },
    requestAnimationFrame: (fn) => {
      frame = fn;
    },
    addEventListener: (key, fn) => {
      events[key] = fn;
    },
  });
  const mainUrl = new URL('../src/main.ts', import.meta.url);
  const modules = new Map();
  for (const [name, exports] of [
    ['renderer', { Renderer }],
    ['ambient-sound', { AmbientSound }],
    ['protocol', { ...protocol }],
  ]) {
    const identifier = new URL(`./${name}.ts`, mainUrl).href;
    modules.set(
      identifier,
      new SyntheticModule(
        Object.keys(exports),
        function () {
          for (const [name, value] of Object.entries(exports)) this.setExport(name, value);
        },
        { context, identifier },
      ),
    );
  }
  function source(url) {
    if (modules.has(url.href)) return modules.get(url.href);
    const module = new SourceTextModule(stripTypeScriptTypes(readFileSync(url, 'utf8')), {
      context,
      identifier: url.href,
      initializeImportMeta(meta) {
        if (url.href === mainUrl.href) {
          meta.url = import.meta.url;
          meta.env = { DEV: false };
        }
      },
    });
    modules.set(url.href, module);
    return module;
  }
  const module = source(mainUrl);
  await module.link((specifier, referencingModule) => {
    if (!specifier.startsWith('./') && !specifier.startsWith('../')) {
      throw new Error(`Unsupported import "${specifier}" from ${referencingModule.identifier}`);
    }
    const url = new URL(specifier, referencingModule.identifier);
    if (!extname(url.pathname)) url.pathname += '.ts';
    return source(url);
  });
  if (catalog) {
    const list = source(new URL('../src/ui/catalog.ts', import.meta.url));
    await list.evaluate();
    catalog(list.namespace);
  }
  await module.evaluate();
  const move = (x, y) => canvas.events.pointermove({ clientX: x, clientY: y });
  const click = (x, y, button = 0, shiftKey = false) => {
    const e = { clientX: x, clientY: y, button, shiftKey };
    canvas.events.pointerdown(e);
    canvas.events.pointerup(e);
  };
  /** A click on a page control as a person makes it, which first closes an open panel. Only a
   * control on screen can be clicked. */
  const press = (el) => {
    for (let n = el; n !== document.body; n = n.parentNode)
      if (n.hidden) throw new Error(`#${el.id} is not on screen`);
    document.events.pointerdown?.({ target: el });
    el.click();
  };
  return {
    document,
    elements,
    press,
    /** Picks an item in the build menu as a person does, opening its board if it is folded. */
    build(id) {
      const board = elements[id].closest('.board');
      if (board?.hidden) press(elements[board.id.replace('items-', 'category-')]);
      press(elements[id]);
    },
    /** Presses the control with this ID. */
    pressId: (id) => press(elements[id]),
    /** The inspector card as text, one fact per line. */
    card: () => cardText(elements.inspector),
    pictures,
    confirm,
    page,
    frame: () => frame(),
    messages,
    previews,
    pans: leftDragPans,
    cameraPans: pans,
    zoom,
    canvas,
    clock,
    cars,
    buildings,
    sound,
    lightingTimes,
    /** The era the page last gave the renderer, for its road surface. */
    rendererEra: () => renderer.era,
    userPan: () => renderer.onUserPan?.(),
    down: (x, y) => canvas.events.pointerdown({ clientX: x, clientY: y, button: 0 }),
    up: (x, y) => canvas.events.pointerup({ clientX: x, clientY: y, button: 0 }),
    move,
    click,
    /** What the sim answers; a road preview stands clear of any river unless it says so. */
    reply: (data) =>
      worker.onmessage({
        data:
          data.type === 'roadPreview'
            ? { land: { refusal: 0, cost: 0, bridges: new Float32Array() }, ...data }
            : data,
      }),
    key: (key, options = {}) => events.keydown({ key, ...options }),
    keyup: (key, options = {}) => events.keyup({ key, ...options }),
    event: (key, e = {}) => events[key](e),
    hide() {
      document.visibilityState = 'hidden';
      document.events.visibilitychange();
    },
  };
}
