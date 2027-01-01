// The traffic and services views (ADR 0057): roads tinted by how backed up they are, and lots
// tinted by the services their building lacks; the schools view lives in `school-view.ts`. Display only: the sim owns every number. The
// pollution views and plain haze stay in `pollution-overlay.ts`; `DataOverlays` picks between
// them by the Views list's ground overlay.

import * as THREE from 'three';
import { DistrictLayer } from './district-layer.ts';
import { GrowthLayer } from './growth-layer.ts';
import type { LandGrid } from './lot-scenery/lawn.ts';
import { clearMesh, flat, mesh, Triangles } from './overlay-mesh.ts';
import { BUSTLE, DENSITY, SERVICES, TAXES, TRAFFIC } from './palette.ts';
import { ParkingLayer } from './parking-layer.ts';
import { PollutionOverlay } from './pollution-overlay.ts';
import { Gap, type OverlayMessage, TRAFFIC_STRIDE } from './protocol.ts';
import { QuarterLayer } from './quarter-layer.ts';
import { RequestLayer } from './request-layer.ts';
import { roadHalfWidth } from './road-widths.ts';
import { SchoolView } from './school-view.ts';
import { SidewalkView } from './sidewalk-view.ts';
import type { PollutionView } from './ui/views.ts';

const FREE = new THREE.Color(TRAFFIC.free);
const SLOW = new THREE.Color(TRAFFIC.slow);
const STUCK = new THREE.Color(TRAFFIC.stuck);
/** A quarter of a lane queued already reads as slow; well over half is a jam. */
const SLOW_AT = 0.25;
const STUCK_AT = 0.6;
/** Each message moves a road's colour this far toward its new jam, so lights cycling do not
 * flash whole roads between green and red. */
const EASE = 0.5;
/** The tint reaches this far past the asphalt, metres. */
const PAST_KERB = 0.5;

/** Colour for a road's `jam` (0 flowing to 1 stopped): green, then yellow, then red. */
export function jamColor(jam: number): THREE.Color {
  if (jam <= SLOW_AT) return FREE.clone().lerp(SLOW, jam / SLOW_AT);
  return SLOW.clone().lerp(STUCK, Math.min(1, (jam - SLOW_AT) / (STUCK_AT - SLOW_AT)));
}

/** Eases each road's shown jam toward the new `segments`; roads without cars drop out. */
export function easeJams(shown: Map<number, number>, segments: Float32Array): Map<number, number> {
  const next = new Map<number, number>();
  for (let i = 0; i < segments.length; i += TRAFFIC_STRIDE) {
    const [road, jam] = [segments[i + 5], segments[i + 6]];
    if (next.has(road)) continue;
    const was = shown.get(road);
    next.set(road, was === undefined ? jam : was + (jam - was) * EASE);
  }
  return next;
}

/** Colour for a building's `Gap` bits: every service, one missing, or more. */
export function gapColor(gaps: number): number {
  const missing = [Gap.Power, Gap.Water, Gap.Fire].filter((bit) => gaps & bit).length;
  return missing === 0 ? SERVICES.served : missing === 1 ? SERVICES.short : SERVICES.without;
}

const TAX_LOW = new THREE.Color(TAXES.low);
const TAX_MID = new THREE.Color(TAXES.mid);
const TAX_HIGH = new THREE.Color(TAXES.high);
const TAX_NONE = new THREE.Color(TAXES.none);

/** Colour for a building's tax `level` (0 least to 1 most, -1 nobody pays): red, yellow, green. */
export function taxColor(level: number): THREE.Color {
  if (level < 0) return TAX_NONE;
  return level < 0.5
    ? TAX_LOW.clone().lerp(TAX_MID, level * 2)
    : TAX_MID.clone().lerp(TAX_HIGH, level * 2 - 1);
}

const QUIET = new THREE.Color(BUSTLE.quiet);
const SOME = new THREE.Color(BUSTLE.some);
const BUSY = new THREE.Color(BUSTLE.busy);
/** No place gets close to 1, so the darkest colour stands for this. */
const BUSIEST = 0.8;
/** Colour for how busy a place is, 0 to 1. */
function bustleColor(level: number): THREE.Color {
  const t = Math.min(level / BUSIEST, 1) * 2;
  return t < 1 ? QUIET.clone().lerp(SOME, t) : SOME.clone().lerp(BUSY, t - 1);
}

/** Fills `m` with `[value, n, x0, y0, …]` lots, each in its value's colour. */
function fillLots(m: THREE.Mesh, lots: Float32Array, color: (value: number) => THREE.Color) {
  const fills = new Triangles();
  for (let i = 0; i < lots.length; i += 2 + 2 * lots[i + 1])
    fills.ring(lots, i + 2, lots[i + 1], color(lots[i]));
  fills.upload(m);
}

export class DataOverlays {
  readonly group = new THREE.Group();
  land?: LandGrid;
  private readonly pollution = new PollutionOverlay();
  /** Over roads and their paint, like the fire view's covered roads. */
  private readonly traffic = mesh(flat(0.85), 6, 0.05);
  /** Over the zone tint, under lot lines and roads, like the pollution views. */
  private readonly services = mesh(flat(0.6), 1.2, 0);
  /** The tax map (ADR 0060). Its mesh is built only while it shows. */
  private readonly taxes = mesh(flat(0.7), 1.2, 0);
  private taxLots: Float32Array = new Float32Array();
  /** What homes each place carries (ADR 0109). */
  private readonly density = mesh(flat(0.7), 1.2, 0);
  private densityLots: Float32Array = new Float32Array();
  /** How busy each place is (ADR 0112). */
  private readonly bustle = mesh(flat(0.7), 1.2, 0);
  private bustleLots: Float32Array = new Float32Array();
  private serviceLots: Float32Array = new Float32Array();
  private segments: Float32Array = new Float32Array();
  /** The schools view (ADR 0055); it also knows which school stands where. */
  readonly schools = new SchoolView();
  readonly parking = new ParkingLayer();
  /** The districts (ADR 0099), over any view while one is drawn or the council sits. */
  readonly districts = new DistrictLayer();
  /** The homes of people who ask for something (ADR 0116). */
  readonly requests = new RequestLayer();
  /** Land developers build on bit by bit (ADR 0119). */
  readonly growth = new GrowthLayer();
  /** The quarter being laid out (ADR 0108). */
  readonly quarters = new QuarterLayer();
  private readonly sidewalks = new SidewalkView();
  private jams = new Map<number, number>();

  constructor() {
    this.group.add(
      this.pollution.group,
      this.traffic,
      this.sidewalks.mesh,
      this.services,
      this.schools.group,
      this.parking.group,
      this.districts.group,
      this.requests.group,
      this.growth.group,
      this.quarters.group,
      this.taxes,
      this.density,
      this.bustle,
    );
  }

  /** `cells`, `layout` and `mood` as in the `pollution` message (ADR 0037, 0058). */
  setPollution(
    cells: Uint8Array,
    layout: [number, number, number, number, number],
    mood: Uint8Array,
  ) {
    this.land = { cells, layout };
    this.pollution.setCells(cells, layout, mood);
  }

  /** Any of the data views' messages. */
  receive(msg: OverlayMessage) {
    if (msg.type === 'traffic') this.setTraffic(msg.segments);
    else if (msg.type === 'sidewalks') this.sidewalks.set(msg.segments);
    else if (msg.type === 'services') this.setServices(msg.lots);
    else if (msg.type === 'taxes') this.setTaxes(msg.lots);
    else if (msg.type === 'density') this.setDensity(msg.lots);
    else if (msg.type === 'bustle') this.setBustle(msg.lots);
    else this.schools.set(msg);
  }

  /** The traffic, sidewalks, services, schools and taxes views keep the plain view's haze and stains under
   * them. */
  setView(view: PollutionView) {
    const data =
      view === 'traffic' ||
      view === 'sidewalks' ||
      view === 'services' ||
      view === 'schools' ||
      view === 'taxes' ||
      view === 'density' ||
      view === 'bustle' ||
      view === 'parking';
    this.pollution.setView(data ? 'plain' : view);
    this.sidewalks.visible = view === 'sidewalks';
    this.schools.visible = view === 'schools';
    this.parking.setParkingView(view === 'parking');
    if (this.traffic.visible !== (view === 'traffic')) {
      this.traffic.visible = view === 'traffic';
      this.drawTraffic();
    }
    if (this.services.visible !== (view === 'services')) {
      this.services.visible = view === 'services';
      this.drawServices();
    }
    if (this.taxes.visible !== (view === 'taxes')) {
      this.taxes.visible = view === 'taxes';
      this.drawTaxes();
    }
    if (this.density.visible !== (view === 'density')) {
      this.density.visible = view === 'density';
      this.drawDensity();
    }
    if (this.bustle.visible !== (view === 'bustle')) {
      this.bustle.visible = view === 'bustle';
      this.drawBustle();
    }
  }

  /** `segments` as in the `traffic` message: one quad per segment, coloured by its road. */
  setTraffic(segments: Float32Array) {
    // Keep easing on every message even while hidden.
    this.jams = easeJams(this.jams, segments);
    this.segments = segments;
    this.drawTraffic();
  }

  private drawTraffic() {
    if (!this.traffic.visible) return clearMesh(this.traffic);
    const { segments } = this;
    const quads = new Triangles();
    for (let i = 0; i < segments.length; i += TRAFFIC_STRIDE) {
      const [ax, ay, bx, by, cls, road] = segments.subarray(i, i + 6);
      const half = roadHalfWidth(cls) + PAST_KERB;
      quads.segment(ax, ay, bx, by, half, jamColor(this.jams.get(road) ?? 0));
    }
    quads.upload(this.traffic);
  }

  /** `lots` as in the `taxes` message: each building's lot, filled by `taxColor`. */
  setTaxes(lots: Float32Array) {
    this.taxLots = lots;
    this.drawTaxes();
  }

  private drawTaxes() {
    if (!this.taxes.visible) return clearMesh(this.taxes);
    fillLots(this.taxes, this.taxLots, taxColor);
  }

  /** `lots` as in the `density` message. */
  private setDensity(lots: Float32Array) {
    this.densityLots = lots;
    this.drawDensity();
  }

  private drawDensity() {
    if (!this.density.visible) return clearMesh(this.density);
    fillLots(this.density, this.densityLots, (level) => new THREE.Color(DENSITY[level]));
  }

  /** `lots` as in the `bustle` message. */
  private setBustle(lots: Float32Array) {
    this.bustleLots = lots;
    this.drawBustle();
  }

  private drawBustle() {
    if (!this.bustle.visible) return clearMesh(this.bustle);
    fillLots(this.bustle, this.bustleLots, bustleColor);
  }

  /** `lots` as in the `services` message: each building's lot, filled by `gapColor`. */
  setServices(lots: Float32Array) {
    this.serviceLots = lots;
    this.drawServices();
  }

  private drawServices() {
    if (!this.services.visible) return clearMesh(this.services);
    fillLots(this.services, this.serviceLots, (gaps) => new THREE.Color(gapColor(gaps)));
  }
}
