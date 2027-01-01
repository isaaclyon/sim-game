// Which tool is in use: a road tool, bulldoze, a zone brush, a power tool, the fire station
// tool, a school tool or the bus line tool, never two at once.
// The build menu and the keys both start tools here (M4.6); each tool keeps its own canvas
// handling and sim commands. Picking a power, water, fire station or bus tool shows that service's
// view until it is put away. Tools the city's era has not unlocked are refused with a hint
// (ADR 0059).
import type { Vector3 } from 'three';
import { type DistrictMode, DistrictTool, type DragTool } from './district-tool';
import { FireTools } from './fire-tools';
import type { GrowthTool } from './growth-tool';
import { ParkingTools } from './parking-tools';
import { PowerTools, WATER_TOOLS } from './power-tools';
import {
  Era,
  type Prices,
  RoadClass,
  type ToWorker,
  type WaterKind,
  Zone,
  type ZonePreview,
} from './protocol';
import { QuarterTool } from './quarter-tool';
import type { Renderer } from './renderer';
import type { RequestTool } from './request-tool';
import { RoadTool } from './road-tool';
import { SchoolTools } from './school-tools';
import { StopTools } from './stop-tools';
import { type Selection, sameTool } from './ui/build-menu';
import { CATEGORIES, type OptionAction, type RoadMode, type Tool } from './ui/catalog';
import type { HintLine } from './ui/hint-line';
import { lockedText } from './ui/hints';
import { unlockEra } from './ui/unlocks';
import type { Views } from './ui/views';
import { zoneHelp, zoneNews, zoneRefusal } from './ui/zone-words';
import { ZoneTool } from './zone-tool';

export class Toolbox {
  readonly roads: RoadTool;
  readonly zoning: ZoneTool;
  readonly power: PowerTools;
  readonly fire: FireTools;
  readonly schools: SchoolTools;
  readonly stops: StopTools;
  readonly parking: ParkingTools;
  readonly districts: DistrictTool;
  readonly quarters: QuarterTool;
  /** What residents ask for, while its card is up; any other tool puts it away. */
  request: RequestTool | null = null;
  growth: GrowthTool | null = null;
  /** The drag tool the button is down with. */
  private held: DragTool | null = null;
  /** The road shape the road items start with: the last one picked. */
  private shape: RoadMode = 'straight';
  private readonly renderer: Renderer;
  private readonly hint: HintLine;
  private readonly views: Views;
  private readonly changed: () => void;
  /** The city's era, and the residents still needed for the next; town until the sim says. */
  private era: Era = Era.Town;
  private needed = 0;
  /** Whether the hint says why a locked tool was refused. */
  private lockHint = false;

  /** `changed` runs after every switch, so the menu can show what is in use. */
  constructor(
    toWorker: (msg: ToWorker) => void,
    renderer: Renderer,
    el: { hint: HintLine; readout: HTMLElement },
    views: Views,
    changed: () => void,
  ) {
    this.renderer = renderer;
    this.hint = el.hint;
    // Asking is free; anything else a tool sends changes the map, so its lesson is learnt.
    const send = (msg: ToWorker) => {
      if (!msg.type.startsWith('preview')) this.hint.learnt();
      toWorker(msg);
    };
    this.views = views;
    this.changed = changed;
    this.roads = new RoadTool(send, renderer, { help: el.hint, readout: el.readout });
    this.zoning = new ZoneTool(send, renderer);
    this.zoning.onPreview = (preview) => this.sayZoning(preview);
    this.power = new PowerTools(send, renderer, el, () => this.use(null));
    this.fire = new FireTools(send, renderer, el.hint, () => this.use(null));
    this.schools = new SchoolTools(send, renderer, el.hint, () => this.use(null));
    this.stops = new StopTools(send, renderer, el.hint, () => this.use(null));
    this.parking = new ParkingTools(send, renderer, el.hint, () => this.use(null));
    const draw = (mode: DistrictMode) => this.use({ kind: 'district', mode });
    this.districts = new DistrictTool(send, renderer, el.hint, draw);
    this.quarters = new QuarterTool(send, renderer, el, changed);
  }

  get active() {
    const { roads, power, fire, schools, stops, parking } = this;
    const placing = power.active || fire.active || schools.active || stops.active || parking.active;
    return roads.mode !== null || this.drag !== null || placing || this.quarters.active;
  }

  /** The tool in use, if it works by dragging over the ground. */
  get drag(): DragTool | null {
    if (this.zoning.zone !== null) return this.zoning;
    if (this.districts.active) return this.districts;
    return this.request?.grabs ? this.request : null;
  }

  get selection(): Selection {
    const { roads, zoning, power, districts } = this;
    const p = power.tool;
    const tool: Tool | null = roads.roadMode
      ? { kind: 'road', roadClass: roads.roadClass }
      : roads.mode === 'bulldoze'
        ? { kind: 'bulldoze' }
        : zoning.zone !== null
          ? { kind: 'zone', zone: zoning.zone }
          : p === 'line'
            ? { kind: 'line' }
            : p === 'pump' || p === 'tower'
              ? { kind: 'water', water: WATER_TOOLS.indexOf(p) as WaterKind }
              : p !== null
                ? { kind: 'plant', plant: p }
                : this.fire.active
                  ? { kind: 'station' }
                  : this.schools.tool !== null
                    ? this.schools.tool
                    : this.stops.active
                      ? { kind: 'stop' }
                      : this.parking.tool !== null
                        ? { kind: 'garage', garage: this.parking.tool }
                        : districts.mode
                          ? { kind: 'district', mode: districts.mode }
                          : this.quarters.kind !== null
                            ? { kind: 'quarter', quarter: this.quarters.kind }
                            : null;
    const roadMode = roads.roadMode ? this.shape : null;
    return {
      tool,
      roadMode,
      snap: roads.snaps,
      gridCell: roads.cell,
      zonePick: zoning.pick,
      quarterPlanned: this.quarters.planned,
    };
  }

  /** Whether the city's era has not unlocked `tool` yet. */
  locked(tool: Tool | null): boolean {
    return unlockEra(tool) > this.era;
  }

  /** The city's era from the sim's stats. A tool it locks, such as after loading a village,
   * is put away. */
  setEra(era: Era, needed: number) {
    this.needed = needed;
    if (era === this.era) return;
    this.era = era;
    this.roads.setVillage(era === Era.Village);
    // A refused tool's hint is out of date once the era changes.
    if (this.lockHint) {
      this.lockHint = false;
      this.hint.clear();
      this.changed();
    }
    if (this.locked({ kind: 'road', roadClass: this.roads.roadClass })) {
      if (this.roads.roadMode) this.use(null);
      this.roads.setRoadClass(RoadClass.Street);
    }
    if (this.locked(this.selection.tool)) this.use(null);
  }

  /** Puts every tool away, then starts `tool`, if any. A locked tool changes nothing but the
   * hint, which says what it waits for. */
  use(tool: Tool | null) {
    if (this.locked(tool)) {
      const item = CATEGORIES.flatMap((c) => c.items).find((i) => sameTool(i.tool, tool));
      this.hint.say(`${item?.label ?? 'This tool'}. ${lockedText(this.needed)}`);
      this.lockHint = true;
      return this.changed();
    }
    this.lockHint = false;
    if (tool?.kind === 'road' && this.roads.roadMode) {
      // Street and main road are a setting of the road tool; a road being drawn carries on.
      this.roads.setRoadClass(tool.roadClass);
      return this.changed();
    }
    if (tool?.kind === 'quarter' && this.quarters.active) {
      // The outline stays, to see the same land as another kind.
      this.quarters.set(tool.quarter);
      return this.changed();
    }
    this.request?.close();
    this.growth?.close();
    // The hint line is shared, and each tool clears only what it wrote: stop them all first.
    this.power.set(null);
    this.fire.set(false);
    this.schools.set(null);
    this.stops.set(false);
    this.parking.set(null);
    this.renderer.showVias(tool?.kind === 'bulldoze');
    this.zoning.set(null);
    this.districts.set(null);
    this.quarters.set(null);
    this.roads.setMode(null);
    this.hint.clear();
    if (tool) this.hint.picked(tool.kind === 'road' ? this.shape : lesson(tool));
    if (tool?.kind === 'road') {
      this.roads.setRoadClass(tool.roadClass);
      this.roads.setMode(this.shape);
    } else if (tool?.kind === 'bulldoze') this.roads.setMode('bulldoze');
    else if (tool?.kind === 'zone') {
      this.zoning.set(tool.zone);
      this.sayZoning(null);
    } else if (tool?.kind === 'plant') this.power.set(tool.plant);
    else if (tool?.kind === 'line') this.power.set('line');
    else if (tool?.kind === 'water') this.power.set(WATER_TOOLS[tool.water]);
    else if (tool?.kind === 'station') this.fire.set(true);
    else if (
      tool?.kind === 'school' ||
      tool?.kind === 'park' ||
      tool?.kind === 'crosswalk' ||
      tool?.kind === 'railStation'
    )
      this.schools.set(tool);
    else if (tool?.kind === 'stop') this.stops.set(true);
    else if (tool?.kind === 'garage') this.parking.set(tool.garage);
    else if (tool?.kind === 'district') this.districts.set(tool.mode);
    else if (tool?.kind === 'quarter') this.quarters.set(tool.quarter);
    const t = this.power.tool;
    const water = t === 'pump' || t === 'tower';
    const supply =
      this.zoning.zone === Zone.Agriculture
        ? 'fields'
        : water
          ? 'water'
          : t !== null
            ? 'power'
            : null;
    this.views.forTool(this.fire.active ? 'fire' : this.stops.active ? 'buses' : supply);
    this.renderer.renderer.domElement.style.cursor = tool ? 'crosshair' : '';
    this.changed();
  }

  /** A button went down over the ground. Returns whether a drag began. */
  press(button: number, point: Vector3 | null): boolean {
    this.held = button === 0 ? this.drag : null;
    this.held?.press(point);
    return this.held !== null;
  }

  /** The button came up. Returns whether that was for a drag tool: the one in use, or the one it went
   * down with, so that a tool picked mid-drag does not take the release for a click. */
  release(button: number, end: Vector3 | null, moved: boolean): boolean {
    const { held, drag } = this;
    this.held = null;
    if (!drag) return held !== null;
    if (!drag.release(end, moved) && button === 2) this.use(null);
    return true;
  }

  /** The tool in use, if it puts one piece down with a click. */
  get placing() {
    const { power, fire, schools, parking } = this;
    return [power, fire, schools, parking].find((tool) => tool.active) ?? null;
  }

  /** The cursor is over what `pick` finds, at `at` on screen. Returns whether a tool minds. */
  hover(pick: () => Vector3 | null, at: { clientX: number; clientY: number }, moved: boolean) {
    const { request, stops, quarters, roads, placing } = this;
    if (request?.open) request.look(pick());
    if (this.drag) this.drag.hover(pick(), moved);
    else if (placing) placing.hover(pick(), at);
    else if (stops.active) stops.hover(pick());
    else if (quarters.active) quarters.hover(pick(), at);
    else if (roads.mode) roads.hover(pick(), at);
    else return false;
    return true;
  }

  /** The cursor left the map. */
  leave() {
    for (const tool of [this.power, this.fire, this.schools, this.stops]) tool.hover(null);
    this.drag?.leave();
    this.roads.leave();
  }

  /** Another city: everything away, and what it was asked is no longer awaited. */
  reset() {
    this.use(null);
    this.request?.reset();
    this.zoning.reset();
    this.districts.reset();
    this.quarters.reset();
  }

  /** The sim's prices, for the placement tools' hints. */
  setPrices(prices: Prices) {
    this.power.prices = this.fire.prices = this.schools.prices = this.stops.prices = prices;
    if (this.request) this.request.prices = prices;
  }

  /** Undo or redo changed the map under a road or power line being drawn: start it again. A bus
   * line goes on from the stops it has. */
  dropDrafts() {
    if (this.roads.mode) this.roads.setMode(this.roads.mode);
    if (this.power.tool) this.power.set(this.power.tool);
  }

  /** Esc: drops a zoning drag, or puts the tool in use away; false if none was. */
  cancel(): boolean {
    if (this.stops.finish() || this.quarters.back() || this.drag?.cancelDrag()) return true;
    if (this.request?.open) {
      this.request.close();
      return true;
    }
    if (this.growth?.open) {
      this.growth.close();
      return true;
    }
    if (!this.active) {
      if (this.hint.empty) return false;
      // A locked tool's hint shows on its own; Esc dismisses it.
      this.hint.clear();
      this.lockHint = false;
      this.changed();
      return true;
    }
    this.use(null);
    return true;
  }

  /** An option in the build menu's options row. A block size starts the grid tool. */
  option(action: OptionAction) {
    if (action.kind === 'roadMode') this.setShape(action.mode);
    else if (action.kind === 'gridCell') {
      this.roads.setCell(action.cell);
      if (this.shape !== 'parallel') this.setShape('grid');
      else this.changed();
    } else if (action.kind === 'zonePick') {
      this.zoning.setPick(action.pick);
      this.pickChanged();
    } else if (action.kind === 'quarter') {
      this.quarters[action.act]();
    } else {
      this.roads.toggleSnap(action.flag);
      this.changed();
    }
  }

  private pickChanged() {
    this.sayZoning(null);
    this.changed();
  }

  private sayZoning(preview: ZonePreview | null) {
    const { zone, pick, refused, full } = this.zoning;
    if (zone === null) return;
    const news = zoneRefusal(refused, full) || zoneNews(preview, zone, pick);
    this.hint.say(news, zoneHelp(zone, pick));
  }

  /** The tool keys: R, V, B, M, Z, X, J, C, U, K, G, L and H. False for any other key. */
  key(key: string): boolean {
    const k = key.toLowerCase();
    const toggle = (mode: RoadMode) =>
      this.roads.mode === mode ? this.use(null) : this.setShape(mode);
    if (k === 'r') toggle('straight');
    else if (k === 'v') toggle('curve');
    else if (k === 'b') this.use(this.roads.mode === 'bulldoze' ? null : { kind: 'bulldoze' });
    else if (k === 'm') this.toggleMainRoad();
    else if (k === 'z') this.zoneKey(Zone.ResidentialLow, Zone.Homes);
    else if (k === 'x') this.zoneKey(Zone.CommercialLow, Zone.Shops, Zone.HomesMixed);
    else if (k === 'j') this.zoneKey(Zone.Office);
    else if (k === 'c') this.zoneKey(Zone.IndustrialLow, Zone.Industry);
    else if (k === 'u') this.useZone(this.zoning.zone === Zone.None ? null : Zone.None);
    else if (k === 'k' && this.quarters.active) this.quarters.another();
    else if (k === 'g' && this.quarters.planned) this.quarters.grow();
    else if (k === 'enter' && this.quarters.active) this.quarters.enter();
    else if (k === 'k' && this.zoning.zone !== null) {
      this.zoning.nextPick();
      this.pickChanged();
    } else if (k === 'g') {
      const plant = this.power.nextPlant();
      this.use(plant === null ? null : { kind: 'plant', plant });
    } else if (k === 'l') this.use(this.power.tool === 'line' ? null : { kind: 'line' });
    else if (k === 'h') this.use(this.fire.active ? null : { kind: 'station' });
    else return false;
    return true;
  }

  /** Starts the road tool in `mode`, or switches the one in use to it. */
  private setShape(mode: RoadMode) {
    this.shape = mode;
    if (this.roads.roadMode) {
      this.hint.picked(mode);
      this.roads.setMode(mode);
      this.changed();
    } else this.use({ kind: 'road', roadClass: this.roads.roadClass });
  }

  /** M switches street and main road, picking the straight road tool if no road tool is on. */
  private toggleMainRoad() {
    const roadClass = this.roads.roadClass === RoadClass.Main ? RoadClass.Street : RoadClass.Main;
    if (this.roads.roadMode) return this.use({ kind: 'road', roadClass });
    this.shape = 'straight';
    this.use({ kind: 'road', roadClass });
  }

  /** Z, X and C pick a zone; pressing again switches density. J has one zone, so pressing it
   * again puts the brush away. */
  private zoneKey(...zones: Zone[]) {
    const at = (zones as (Zone | null)[]).indexOf(this.zoning.zone);
    this.useZone(zones.length === 1 && at === 0 ? null : zones[(at + 1) % zones.length]);
  }

  private useZone(zone: Zone | null) {
    this.use(zone === null ? null : { kind: 'zone', zone });
  }
}

/** What a tool's lessons are counted by: tools explained in the same words share them. */
function lesson(tool: Tool) {
  if (tool.kind === 'plant') return `plant-${tool.plant}`;
  if (tool.kind === 'water') return `water-${tool.water}`;
  if (tool.kind === 'zone') return tool.zone === Zone.None ? 'unzone' : 'zone';
  if (tool.kind === 'district') return `district-${tool.mode}`;
  return tool.kind;
}
