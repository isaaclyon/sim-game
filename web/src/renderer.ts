// Three.js scene. Sim (x, y) maps to scene-local (x, z), then world (x, -z) with y up (see scene.ts).
// - Ground, water, fields and trees are decoration from `scenery/`, never sim state. So are
//   streetlights (`streetlights.ts`), placed along the roads snapshot and lit at night.
// - The sky and hills (`scenery/hills.ts`) draw before everything, in that order.
// - Flat layers share y = 0 without depth writes. Ground draws first; the zone overlay, pollution
//   or services, lots, sidewalks, roads, lane paint and the traffic view draw in the transparent
//   pass, after buildings and cars, in that order.
// - Curve sampling belongs to the sim; `tool-preview.ts` draws its answers.
// - Rising buildings, zone paint flashes and gliding markers are skipped for reduced motion.

import CameraControls from 'camera-controls';
import * as THREE from 'three';
import { AgentLayer } from './agent-layer';
import { pixelsPerMetre } from './agent-lod.ts';
import type { Listener } from './ambience';
import { BridgeLayer } from './bridge-layer.ts';
import { homeMaterial, study } from './building-kit/condition.ts';
import { BuildingLayer } from './building-kit/layer.ts';
import {
  bearing,
  clearLand,
  configureCamera,
  followPoint,
  frameMap,
  KeyCamera,
  limitTilt,
  rideLand,
} from './camera';
import { carPosition, nearestCar } from './car-pick';
import { DataOverlays } from './data-overlays.ts';
import { drape, LEVEL } from './drape.ts';
import { FireLayer } from './fire-layer.ts';
import { GroundPicker } from './ground-pick.ts';
import { Highlight } from './highlight.ts';
import { Lighting, nightMaterial } from './lighting.ts';
import { LotLayer } from './lot-scenery/layer.ts';
import { SKY } from './palette';
import { ParkLayer } from './park-layer.ts';
import { PowerLayer } from './power-layer.ts';
import type { Spot } from './power-tools.ts';
import { ProblemBadges } from './problem-badges.ts';
import type { BuildingMessage, Calendar, Era, FromWorker, Zone, ZonePreview } from './protocol.ts';
import type { FrameMessage } from './protocol-frame.ts';
import { RailLayer } from './rail-layer.ts';
import { hilly, liftAt, setContours } from './relief.ts';
import { RoadSurface } from './road-surface.ts';
import { isUnbuilt } from './road-widths.ts';
import { createSimScene } from './scene';
import { SceneDetail } from './scene-detail.ts';
import { Clearance } from './scenery/clearance.ts';
import { COUNTRYSIDE, Scenery } from './scenery/index.ts';
import { SchoolLayer } from './school-layer.ts';
import { Seasons } from './seasons/index.ts';
import { SignalLayer } from './signal-layer.ts';
import { Sky } from './sky.ts';
import { SmokeLayer } from './smoke-layer.ts';
import { StreetlightLayer } from './streetlights.ts';
import { type Thing, thingUnder } from './thing-pick.ts';
import { type Ground, PREVIEW_COLOR, ToolPreview } from './tool-preview.ts';
import { TransitLayer } from './transit-layer.ts';
import type { Picture } from './ui/catalog.ts';
import type { HistoryDrawing } from './ui/history-buttons';
import { drawPictures } from './ui/pictures.ts';
import type { Bearing } from './ui/signs';
import type { PollutionView } from './ui/views.ts';
import { WaterLayer } from './water-layer.ts';
import { ZoneOverlay } from './zone-overlay';
import { ZonePreviewLayer } from './zone-preview.ts';

CameraControls.install({ THREE });

const reducedMotion = (): boolean =>
  globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
const seconds = () => performance.now() / 1000;

export class Renderer {
  readonly renderer: THREE.WebGLRenderer;
  readonly scene = createSimScene();
  readonly camera: THREE.PerspectiveCamera;
  readonly controls: CameraControls;
  readonly keyCamera: KeyCamera;
  private readonly picker: GroundPicker;
  private readonly clock = new THREE.Clock();
  private readonly detail = new SceneDetail();
  private readonly roads = new RoadSurface();
  readonly lighting = new Lighting(this.scene);
  private readonly sky = new Sky(this.lighting.sky);
  readonly buildings = new BuildingLayer(
    homeMaterial(this.lighting.buildingMaterial()),
    undefined,
    this.detail,
  );
  private readonly clearance = new Clearance();
  private readonly scenery = new Scenery(this.clearance);
  private readonly seasons = new Seasons(this.scene, this.scenery, this.lighting);
  readonly weather = this.seasons.weather;
  readonly farms = this.scenery.farms;
  private readonly bridges = new BridgeLayer(this.clearance);
  readonly rail = new RailLayer(nightMaterial(this.lighting.streetlights));
  private readonly lotScenery = new LotLayer(this.clearance);
  private readonly overlay = new ZoneOverlay();
  readonly ground = new DataOverlays();
  private readonly smoke = new SmokeLayer(this.lighting.night);
  private firstStreet: Float32Array = new Float32Array();
  private readonly agents = new AgentLayer(
    this.scene,
    nightMaterial(this.lighting.night),
    this.lighting.streetlights,
  );
  private readonly signals = new SignalLayer(this.scene);
  private readonly streetlights = new StreetlightLayer(nightMaterial(this.lighting.streetlights));
  private readonly tools = new ToolPreview();
  private readonly zoning = new ZonePreviewLayer();
  private readonly zoneHistory = new ZonePreviewLayer();
  private readonly power = new PowerLayer();
  private readonly water = new WaterLayer();
  private readonly badges = new ProblemBadges();
  private readonly highlight = new Highlight();
  private readonly fire = new FireLayer(this.lighting.night);
  readonly parks = new ParkLayer(nightMaterial(this.lighting.streetlights));
  private readonly schools = new SchoolLayer();
  readonly transit = new TransitLayer();
  private readonly look = new THREE.Vector3();
  onUserPan: (() => void) | null = null;

  constructor(container: HTMLElement) {
    this.renderer = new THREE.WebGLRenderer({ antialias: true, stencil: true });
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
    this.renderer.setSize(innerWidth, innerHeight);
    container.appendChild(this.renderer.domElement);
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    this.renderer.domElement.addEventListener('webglcontextrestored', () => {
      this.sky.restore();
      this.roads.restore();
      this.streetlights.set(this.clearance.segments, this.detail);
      this.scenery.restore();
      this.buildings.restore();
      this.lotScenery.restore();
    });
    this.sky.group.userData = LEVEL;
    this.scene.add(
      this.sky.group,
      this.scenery.group,
      this.roads.group,
      this.bridges.group,
      this.rail.group,
      this.lotScenery.group,
      this.overlay.group,
      this.ground.group,
      this.buildings.group,
      this.power.group,
      this.water.group,
      this.fire.group,
      this.parks.group,
      this.parks.people.group,
      this.schools.group,
      this.transit.group,
      this.smoke.group,
      this.streetlights.group,
      this.tools.group,
      this.zoning.group,
      this.zoneHistory.group,
      this.badges.group,
      this.highlight.mesh,
    );

    this.camera = new THREE.PerspectiveCamera(45, innerWidth / innerHeight, 1, 50000);
    this.picker = new GroundPicker(this.scene, this.camera, this.scenery);
    this.controls = new CameraControls(this.camera, this.renderer.domElement);
    configureCamera(this.controls, () => this.onUserPan?.());
    this.keyCamera = new KeyCamera(this.controls);

    addEventListener('resize', () => {
      this.camera.aspect = innerWidth / innerHeight;
      this.camera.updateProjectionMatrix();
      this.renderer.setSize(innerWidth, innerHeight);
    });
  }

  /** `segments` is `[ax, ay, bx, by, class]` per active rendered segment (many per curve), not per road ID. */
  setRoads(segments: Float32Array, bounds: [number, number, number, number], fitCamera: boolean) {
    this.roads.set(segments);
    this.clearance.setRoads(segments);
    this.streetlights.set(segments, this.detail);
    this.signals.setRoads(segments);

    if (fitCamera) {
      this.roads.setMap(bounds);
      const [x0, y0, x1, y1] = bounds;
      const span = Math.max(x1 - x0, y1 - y0);
      // Land reaches past the pan boundary and into solid fog, so it never visibly ends.
      const land = span * COUNTRYSIDE;
      this.scenery.setExtent([x0 - land, y0 - land, x1 + land, y1 + land], span * 6);
      this.seasons.setFog(SKY, span * 1.3, span * 3);
      frameMap(this.controls, bounds, isUnbuilt(segments) ? this.firstStreet : null);
    }
  }

  /** The sim's river (`land` in protocol-land.ts); give it before a new city's roads. */
  setLand(land: Extract<FromWorker, { type: 'land' }>) {
    this.firstStreet = land.firstStreet;
    this.power.river = this.scenery.receive(land);
    this.rail.setLand(land.rail);
    this.buildings.region = this.scenery.region;
  }

  /** What the `roads` message says of bridges and the railway; give it before `setRoads`. */
  setTracks({ bridges, station, bounds }: Extract<FromWorker, { type: 'roads' }>) {
    this.bridges.set(bridges);
    if (!this.rail.setStation(station, bounds)) return;
    this.streetlights.rail = this.rail.site;
    this.clearance.setRail(this.rail.site);
  }

  setBuildings(message: BuildingMessage, rise: boolean) {
    const layout = message.paintOnly ? this.buildings.layout : message;
    if (!layout) return;
    const { data, ids } = layout;
    const from = rise && !reducedMotion() ? seconds() : null;
    const shown = import.meta.env.DEV ? study(data, ids, message.looks) : message.looks;
    if (message.paintOnly) {
      this.buildings.setLooks(shown, from);
      this.lotScenery.setLooks(shown, from !== null);
    } else {
      this.buildings.update(data, ids, from, shown);
      this.smoke.update(data, ids, from);
      this.lotScenery.setBuildings(data, shown, from !== null, ids, message.stalls);
    }
  }

  receiveFrame({ signals, crosswalks, rail, stats }: FrameMessage) {
    this.rail.receive(rail, stats.tick);
    this.signals.draw(signals, crosswalks);
    if (this.roads.crossings(crosswalks)) {
      this.scenery.crossings(crosswalks);
      this.streetlights.crossings(crosswalks, this.detail);
    }
  }

  drawAgents(
    prev: Float32Array | undefined,
    curr: Float32Array,
    t: number,
    selected: number | null = null,
    seconds = 0,
  ) {
    const pixels = pixelsPerMetre(this.camera, innerHeight);
    this.agents.draw(prev, curr, t, selected, this.camera, pixels, seconds);
    this.rail.draw(t, seconds);
  }

  /** Colours cars by speed instead of paint. */
  setTrafficView(on: boolean) {
    this.agents.trafficView = on;
  }

  /** Marks the first street to draw, or clears it. */
  setSample = (on: boolean) => this.tools.setSample(on ? this.firstStreet : []);

  /** Outlines the ground of the building picked, `[x, y]` per point; empty clears it. */
  setHighlight = (ring: Float32Array) => this.highlight.set(ring);

  /** Where sim point (x, y) is from the middle of the view, and which way on screen. */
  bearing(x: number, y: number): Bearing {
    const { x: cx, y: cy } = this.listener();
    return bearing(x - cx, y - cy, this.controls.azimuthAngle);
  }

  /** Plain shows haze and stains; the others tint the ground, roads or lots by one measure. */
  setPollutionView = (view: PollutionView) => this.ground.setView(view);

  /** Left drag pans the camera, unless a tool needs the drag (the zone brush). */
  setLeftDragPans(pans: boolean) {
    this.controls.mouseButtons.left = pans
      ? CameraControls.ACTION.TRUCK
      : CameraControls.ACTION.NONE;
  }

  /** The agent id of the drawn car or walker nearest a screen point, within a few pixels, or null. */
  carAt(clientX: number, clientY: number): number | null {
    const { scene, camera } = this;
    const at = [clientX, clientY, innerWidth, innerHeight] as const;
    return nearestCar(this.agents.drawn, scene, camera, ...at);
  }

  /** What `Thing` stands under this screen point, or null. */
  thingAt(clientX: number, clientY: number): Thing | null {
    return thingUnder(this.picker.sight(clientX, clientY), this.pick(clientX, clientY), {
      parks: this.parks,
      buildings: this.buildings,
      schools: this.schools.group,
      stations: this.fire.stations,
      stops: this.transit.stops,
      plants: this.power.plants,
      railway: this.rail.stations,
      schoolAt: (x, y) => this.ground.schools.at(x, y),
      stationAt: (x, y) => this.fire.at(x, y),
      stopAt: (x, y) => this.transit.at(x, y),
      plantAt: (x, y) => this.power.at(x, y),
    });
  }

  /** Eases the camera toward agent `agent`; holds still and returns false while it is hidden. */
  follow(agent: number, seconds: number): boolean {
    if (!carPosition(this.agents.drawn, this.scene, agent, this.look)) return false;
    followPoint(this.controls, this.look, seconds);
    return true;
  }

  /** Moves the camera, smoothly, to look at sim point (x, y), from no farther than `within` metres. */
  showPoint(x: number, y: number, within = Infinity) {
    if (this.controls.distance > within) void this.controls.dollyTo(within, true);
    this.scene.localToWorld(this.look.set(x, liftAt(x, y), y));
    void this.controls.moveTo(this.look.x, this.look.y, this.look.z, true);
  }

  /** While following, the wheel zooms toward the followed car instead of the cursor. */
  setFollowing(on: boolean) {
    this.controls.dollyToCursor = !on;
  }

  listener(): Listener {
    const { x, z: y } = this.scene.worldToLocal(this.controls.getTarget(this.look, false));
    const { distance, azimuthAngle: azimuth } = this.controls;
    const height = distance * Math.cos(this.controls.polarAngle);
    return { x, y, distance, azimuth, height, river: this.power.river };
  }

  /** Point on the ground in scene-local (sim x, y as x, z), or null for sky and distant hills. */
  pick = (clientX: number, clientY: number) => this.picker.ground(clientX, clientY);
  metresPerPixel = (x: number, y: number) => this.picker.metresPerPixel(x, y);

  /**
   * Draws the road the sim would build from `a` to `b`, along `stops` as in `roadPreview`, with a
   * marker where it joins the network. Empty `stops` means refused: a red straight line. A single
   * stop marks where a road would start. `null` hides the preview. `reclass` lists the roads the
   * build would change to `roadClass` (ADR 0048), highlighted at that class's width; `bridges`
   * those it would build, as in `roads`.
   */
  setPreview(
    stops: Float32Array | null,
    a: Ground | null,
    b: Ground | null,
    roadClass = 0,
    reclass = new Float32Array(),
    bridges = new Float32Array(),
  ) {
    this.tools.setRoad(stops, a, b, roadClass, reclass);
    this.bridges.setDraft(bridges, PREVIEW_COLOR);
  }

  /** Dashed drawing guides, `[x0, y0, x1, y1]` per line (ADR 0038); null hides them. */
  setGuides = (lines: Float32Array | null) => this.tools.setGuides(lines);

  /** Angle marks where a drawn road joins roads, `[x, y, rx, ry, dx, dy]` each; null hides. */
  setAngles = (marks: Float32Array | null) => this.tools.setAngles(marks);

  /**
   * Tints zoned ground. `cells` is one `Zone` byte per cell, row-major; `layout` is
   * `[originX, originY, cellSize, cols, rows]` (see `zones` in protocol.ts). With `flash`,
   * cells that changed since the last grid briefly glow.
   */
  setZones(cells: Uint8Array, layout: [number, number, number, number, number], flash = false) {
    this.overlay.setZones(cells, layout, flash && !reducedMotion() ? seconds() : null);
    this.clearance.setZones(cells, layout);
  }

  /** Editing aids, not permanent scenery. */
  setZoningVisible = (visible: boolean) => this.overlay.setVisible(visible);

  /** What a zoning click or drag would change; `null` hides it. */
  setZonePreview = (preview: ZonePreview | null, zone: Zone) => this.zoning.set(preview, zone);

  /** Draws lot edges over the zones: `[n, x0, y0, …]` per lot (see `lots` in protocol.ts). */
  setLots(rings: Float32Array) {
    this.overlay.setLots(rings);
    this.clearance.setLots(rings);
  }

  /** Colours zoned lots, and the zoned ground around them; see `zoneColors`. */
  setZoneColors = (loose: Uint8Array, lots: Uint8Array) => this.overlay.setColors(loose, lots);

  /** Draw the full centreline selected by the sim, in the destructive-action color. */
  setBulldozePreview = (segment: Float32Array) => this.tools.setBulldoze(segment);

  /** The road an upgrade click would change, at its new class's width (ADR 0050). */
  setUpgradePreview = (...a: Parameters<ToolPreview['setUpgrade']>) => this.tools.setUpgrade(...a);

  /** Mark roads cut off by car and buildings to demolish. Call last. */
  setCutOff = (...args: Parameters<ToolPreview['setCutOff']>) => this.tools.setCutOff(...args);

  /** The grid a click would build; see `ToolPreview.setGrid` (ADR 0049). */
  setGridPreview = (...args: Parameters<ToolPreview['setGrid']>) => this.tools.setGrid(...args);
  setContours = setContours;
  liftAt = (x: number, y: number) => (hilly() ? liftAt(x, y) : null);

  /** Draws plants, lines and power badges; see `power` in protocol.ts. */
  setPower(plants: Float32Array, lines: Float32Array, buildings: Float32Array) {
    this.badges.set('power', this.power.set(plants, lines, buildings));
    this.smoke.setPlants(plants);
  }

  /** The power view tints every lot with its grid's colour. */
  setPowerView = (on: boolean) => this.power.setView(on);

  /** Draws pumps, towers and water badges; see `water` in protocol.ts. */
  setWater = (pieces: Float32Array, buildings: Float32Array) =>
    this.badges.set('water', this.water.set(pieces, buildings));

  /** The water view tints dense lots, pumps and towers with their network's colour. */
  setWaterView = (on: boolean) => this.water.setView(on);

  /** Draws stations, fires, ruins and coverage; see `fire` in protocol.ts. */
  setFire = (fire: Extract<FromWorker, { type: 'fire' }>) => this.fire.set(fire);

  setParks(data: Float32Array, ids: Uint32Array) {
    this.parks.set(data, ids);
    this.clearance.setParks(data);
  }
  setSchools = (schools: Float32Array) => this.schools.set(schools);

  /** The fire view shows the roads and buildings stations reach (ADR 0053). */
  setFireView = (on: boolean) => this.fire.setView(on);

  /** The bus view draws the way every line's buses drive (ADR 0069). */
  showVias = (on: boolean) => this.transit.showVias(on);
  setBusView = (on: boolean) => this.transit.setView(on);

  setHistoryPreview: HistoryDrawing['setHistoryPreview'] = (
    gone,
    back,
    ok,
    lost,
    zones,
    closing,
  ) => {
    this.tools.setHistory(gone, back, ok, lost, !!zones?.length);
    this.zoneHistory.setHistory(zones, closing);
  };

  setPlantPreview = (outline: Float32Array, ok: boolean, stripes = false) =>
    this.tools.setPlant(outline, ok, stripes);
  setLinePreview = (ends: Float32Array | null, a: Spot | null, b: Spot | null, ok = true) =>
    this.tools.setLine(ends, a, b, ok);

  /** The build menu's pictures, drawn once from the game's models: data URLs by `pictureKey`. */
  drawPictures = (pictures: Picture[]) => drawPictures(this.renderer, pictures);

  /** The city's era from frame stats: dirt village roads or paved town ones (ADR 0059). */
  setEra(era: Era) {
    this.roads.setEra(era);
    this.bridges.setVillage(era === 0);
  }

  /** Snapshot time only: paused frames keep the same lighting and weather. */
  setTime = (now: Calendar) => {
    this.lighting.setTime(now.secondOfDay);
    this.weather.time(now);
  };

  /** Draws a frame; true if the camera moved. */
  render(): boolean {
    const delta = this.clock.getDelta();
    const lifted = [limitTilt(this.controls), rideLand(this.controls, delta)].includes(true);
    const moved = this.controls.update(delta) || lifted;
    clearLand(this.camera);
    const now = seconds();
    this.buildings.animate(now);
    this.overlay.animate(now);
    this.power.animate(now, this.lighting.night.value);
    this.fire.animate(reducedMotion() ? 0 : now);
    // Reduced motion holds the smoke still, at a moment when every chimney has puffs out.
    const target = this.scene.worldToLocal(this.controls.getTarget(this.look, false));
    this.smoke.animate(reducedMotion() ? 1000 : now, [target.x, target.z]);
    this.badges.update(this.controls.distance, this.camera.fov, innerHeight);
    this.tools.update(delta, !reducedMotion());
    this.seasons.begin();
    const { distance } = this.controls;
    this.lighting.update(this.scene, this.controls.getTarget(this.look, false), distance);
    const moving = reducedMotion() ? null : now;
    this.sky.update(this.lighting, moving ?? 0);
    this.detail.update(this.scene, this.camera, this.lighting.shadowLight, innerHeight);
    this.scenery.update(this.detail, moving ?? 0);
    this.buildings.select();
    this.lotScenery.update(this.detail, now, this.ground.land, !reducedMotion());
    this.streetlights.update(this.lighting.streetlights.value, this.detail);
    this.parks.people.look(this.camera);
    this.seasons.update(this.camera, moving, this.renderer.domElement.height);
    drape(this.scene);
    this.renderer.render(this.scene, this.camera);
    return moved;
  }
}
