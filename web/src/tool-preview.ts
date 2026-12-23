// What a tool would do, drawn over the city: a road-wide translucent ribbon along its centre
// line, snap markers, and the zone brush outline. The sim decides every shape; this module only
// draws its answers, and lets snap markers glide between answers instead of jumping.
import * as THREE from 'three';
import { Demolition } from './demolition.ts';
import type { Spot } from './power-tools.ts';
import { Zone } from './protocol.ts';
import { DRAFTED, eachArrow } from './road-arrows.ts';
import { buildRoadGeometry } from './road-geometry.ts';

export const PREVIEW_COLOR = new THREE.Color(0x1c8a66);
export const PREVIEW_REFUSED_COLOR = new THREE.Color(0xe5484d);
/** Snap markers, indexed by join: new end (not drawn), existing node, split road. */
const JOIN_COLORS = [null, new THREE.Color(0xffffff), new THREE.Color(0xf5c542)];
/** Existing roads a draft would change to its class (ADR 0048): the split marker's yellow, as
 * both change a road that is already there. */
const RECLASS_COLOR = JOIN_COLORS[2] as THREE.Color;
/** The hover marker before a road has a start: new ends get one too, so the start is visible. */
const JOIN_MARKER = [PREVIEW_COLOR, JOIN_COLORS[1], JOIN_COLORS[2]];
const MARKER_PX = 10;
/** Bright versions for the drag outline, which must stand out. */
const ZONE_OUTLINE: Record<number, number> = {
  [Zone.None]: 0xe5484d,
  [Zone.ResidentialLow]: 0x7bd88f,
  [Zone.Townhouse]: 0x58b84a,
  [Zone.ResidentialHigh]: 0x2e9e4f,
  [Zone.CommercialLow]: 0x6fb3ff,
  [Zone.CommercialHigh]: 0x2f6fd0,
  [Zone.IndustrialLow]: 0xf2c94c,
  [Zone.IndustrialHigh]: 0xd9822b,
  [Zone.Mixed]: 0x3fd6cd,
  [Zone.Office]: 0xb768e6,
};
/** Markers close this share of the remaining distance in 1/`GLIDE_RATE` seconds (about 63 %). */
const GLIDE_RATE = 30;
const GUIDE_COLOR = 0xc9d4df;
/** Angle marks (ADR 0038): an arc this far from the junction, or a square this wide at 90°. */
const ARC_M = 14;
const SQUARE_M = 9;
const ARC_STEPS = 24;
/** Within this sine of square, a mark shows the right-angle square instead of an arc. */
const RIGHT_SIN = 0.0087;
const MARK_COLOR = new THREE.Color(0xc9d4df);
const RIGHT_COLOR = new THREE.Color(0x7bd88f);
/** The warning diamond's yellow, over stranded roads (ADR 0066). */
const CUT_OFF_COLOR = new THREE.Color(0xf0bd3b);
const CUT_OFF_OPACITY = 0.7;
const MARK_OPACITY = 0.3;
const LINE_Y = 0.5;
const RIBBON_Y = 0.3;
const RIBBON_OPACITY = 0.35;
/** Grid edges left out (ADR 0049): faint dashes, so what is built stands out. */
const DROPPED_OPACITY = 0.45;

/** A ground position: x and z in world space, sim x and y. */
export type Ground = { x: number; z: number };

export class ToolPreview {
  readonly demolition = new Demolition();
  private readonly historyLoss = new Demolition();
  readonly group = new THREE.Group();
  readonly line: THREE.Line;
  readonly ribbon: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  /** Roads a drawn road would change to its class, over the draft's own ribbon. */
  readonly reclass: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  /** Roads whose buildings the draft would leave without a way in or out by car. */
  readonly cutOff: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  /** Which way cars would go on a one-way draft. */
  readonly arrows: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  /** What undo or redo would take away (red) and put back (blue) (ADR 0051). */
  readonly historyRemove: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  readonly historyRestore: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  readonly markers: THREE.Points;
  readonly zoneDrag: THREE.LineLoop;
  /** Dashed guide lines a drawn point snapped to, from each line's origin to the point. */
  readonly guides: THREE.LineSegments<THREE.BufferGeometry, THREE.LineDashedMaterial>;
  /** Lattice edges a grid leaves out. */
  readonly dropped: THREE.LineSegments<THREE.BufferGeometry, THREE.LineDashedMaterial>;
  /** Angles where the road joins roads: translucent wedges or squares, and their outlines. */
  readonly angleFill: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  readonly angleEdge: THREE.LineSegments<THREE.BufferGeometry, THREE.LineBasicMaterial>;
  /** Where the sim's latest answer puts each marker; drawn positions glide toward it. */
  private markerTarget = new Float32Array();

  constructor() {
    this.line = new THREE.Line(
      new THREE.BufferGeometry(),
      new THREE.LineBasicMaterial({ color: PREVIEW_COLOR }),
    );
    this.line.visible = false;
    this.ribbon = ribbonMesh();
    this.reclass = ribbonMesh();
    this.reclass.material.color.copy(RECLASS_COLOR);
    // Just above the draft's ribbon, so the changing roads show through it.
    this.reclass.position.y = RIBBON_Y + 0.05;
    this.cutOff = ribbonMesh();
    this.cutOff.material.color.copy(CUT_OFF_COLOR);
    this.cutOff.material.opacity = CUT_OFF_OPACITY;
    this.cutOff.position.y = RIBBON_Y + 0.1;
    this.arrows = ribbonMesh();
    this.arrows.material.color.set(0xffffff);
    this.arrows.material.opacity = 1;
    this.arrows.position.y = LINE_Y + 0.1;
    this.historyRemove = ribbonMesh();
    this.historyRemove.material.color.copy(PREVIEW_REFUSED_COLOR);
    this.historyRestore = ribbonMesh();
    this.markers = new THREE.Points(
      new THREE.BufferGeometry(),
      new THREE.PointsMaterial({ size: MARKER_PX, sizeAttenuation: false, vertexColors: true }),
    );
    this.zoneDrag = new THREE.LineLoop(new THREE.BufferGeometry(), new THREE.LineBasicMaterial());
    this.zoneDrag.visible = false;
    this.guides = new THREE.LineSegments(
      new THREE.BufferGeometry(),
      new THREE.LineDashedMaterial({ color: GUIDE_COLOR, dashSize: 4, gapSize: 3 }),
    );
    this.guides.visible = false;
    this.dropped = new THREE.LineSegments(
      new THREE.BufferGeometry(),
      new THREE.LineDashedMaterial({
        color: GUIDE_COLOR,
        dashSize: 3,
        gapSize: 4,
        transparent: true,
        opacity: DROPPED_OPACITY,
      }),
    );
    this.dropped.visible = false;
    this.angleFill = new THREE.Mesh(
      new THREE.BufferGeometry(),
      new THREE.MeshBasicMaterial({
        vertexColors: true,
        transparent: true,
        opacity: MARK_OPACITY,
        side: THREE.DoubleSide,
        depthWrite: false,
      }),
    );
    this.angleFill.renderOrder = 7;
    this.angleEdge = new THREE.LineSegments(
      new THREE.BufferGeometry(),
      new THREE.LineBasicMaterial({ vertexColors: true }),
    );
    const parts = [
      this.line,
      this.ribbon,
      this.reclass,
      this.cutOff,
      this.demolition,
      this.historyLoss,
      this.arrows,
      this.historyRemove,
      this.historyRestore,
      this.markers,
      this.zoneDrag,
      this.guides,
      this.dropped,
    ];
    for (const o of [...parts, this.angleFill, this.angleEdge]) {
      o.frustumCulled = false;
      this.group.add(o);
    }
  }

  /** A short street drawn as a draft near sim point `at`, to show what to do; null clears it. */
  setSample(at: { x: number; y: number } | null) {
    if (!at) return this.setRoad(null, null, null);
    const { x, y } = at;
    this.setRoad(new Float32Array([x - 60, y - 70, 0, x + 170, y - 20, 0]), null, null);
  }

  /** See `Renderer.setPreview`. `roadClass` sets the ribbon width. */
  setRoad(
    stops: Float32Array | null,
    a: Ground | null,
    b: Ground | null,
    roadClass = 0,
    reclass = new Float32Array(),
  ) {
    const line: number[] = [];
    const markers: number[] = [];
    const colors: number[] = [];
    let color = PREVIEW_COLOR;
    if (stops && stops.length > 0) {
      for (let i = 0; i < stops.length; i += 3) {
        line.push(stops[i], stops[i + 1]);
        const c = stops.length === 3 ? JOIN_MARKER[stops[2]] : JOIN_COLORS[stops[i + 2]];
        if (!c) continue;
        markers.push(stops[i], 1, stops[i + 1]);
        colors.push(c.r, c.g, c.b);
      }
    } else if (stops && a && b) {
      color = PREVIEW_REFUSED_COLOR;
      line.push(a.x, a.z, b.x, b.z);
    }
    // A road ends at a join; a curve's control guide ends at -1 and is not a road.
    const road = !!stops && (stops.length === 0 || stops[stops.length - 1] >= 0);
    this.setPath(line, color, road ? roadClass : null);
    this.setMarkers(markers, colors);
    // Each changing road at its new class's width, as the upgrade click draws one.
    const pieces: number[] = [];
    for (let i = 0; i < reclass.length; i += 1 + 2 * reclass[i])
      for (let j = i + 3; j < i + 1 + 2 * reclass[i]; j += 2)
        pieces.push(reclass[j - 2], reclass[j - 1], reclass[j], reclass[j + 1], roadClass);
    this.reclass.visible = pieces.length > 0;
    this.reclass.geometry.dispose();
    this.reclass.geometry = buildRoadGeometry(new Float32Array(pieces));
  }

  /** Call last: other road setters hide the warnings. A `refused` draft turns red. */
  setCutOff(cutOff?: Float32Array, clearance?: Float32Array, refused = false) {
    this.demolition.show(clearance);
    this.reclass.material.color.copy(refused ? PREVIEW_REFUSED_COLOR : RECLASS_COLOR);
    if (refused) this.ribbon.material.color.copy(PREVIEW_REFUSED_COLOR);
    const pieces: number[] = [];
    for (let i = 1; cutOff && i < cutOff.length; i += 1 + 2 * cutOff[i])
      for (let j = i + 3; j < i + 1 + 2 * cutOff[i]; j += 2)
        pieces.push(cutOff[j - 2], cutOff[j - 1], cutOff[j], cutOff[j + 1], 0);
    this.cutOff.visible = pieces.length > 0;
    this.cutOff.geometry.dispose();
    this.cutOff.geometry = buildRoadGeometry(new Float32Array(pieces));
  }

  /** `[x0, y0, x1, y1]` per guide line; null or empty hides them. */
  setGuides(lines: Float32Array | null) {
    setDashes(this.guides, lines);
  }

  /**
   * A grid the sim would build (ADR 0049): `roads` is `[ax, ay, aJoin, bx, by, bJoin]` per new
   * leg, drawn at `roadClass`'s width, blue when the city can pay (`ok`) and red when not, with
   * markers where legs join roads; `dropped` is `[ax, ay, bx, by]` per edge left out, dashed.
   * With no legs, the guided first edge `[ax, ay, bx, by]` is drawn as a refused red line.
   */
  setGrid(
    roads: Float32Array,
    dropped: Float32Array,
    edge: Float32Array,
    ok: boolean,
    roadClass: number,
  ) {
    const segments: number[] = [];
    const markers: number[] = [];
    const colors: number[] = [];
    for (let i = 0; i + 5 < roads.length; i += 6) {
      segments.push(roads[i], roads[i + 1], roads[i + 3], roads[i + 4], roadClass);
      for (const at of [i, i + 3]) {
        const c = JOIN_COLORS[roads[at + 2]];
        if (!c) continue;
        markers.push(roads[at], 1, roads[at + 1]);
        colors.push(c.r, c.g, c.b);
      }
    }
    this.setPath(segments.length ? [] : [...edge], PREVIEW_REFUSED_COLOR, null);
    this.setRibbon(segments, ok ? PREVIEW_COLOR : PREVIEW_REFUSED_COLOR);
    this.setMarkers(markers, colors);
    setDashes(this.dropped, dropped);
  }

  /**
   * `[x, y, rx, ry, dx, dy]` per angle mark: the junction, then unit directions along the road
   * measured from and along the new road. Square marks get a right-angle square, others an
   * arc. Null or empty hides them.
   */
  setAngles(marks: Float32Array | null) {
    const fill: number[] = [];
    const edge: number[] = [];
    const fillColor: number[] = [];
    const edgeColor: number[] = [];
    const v = (x: number, y: number) => [x, LINE_Y, y];
    for (let i = 0; marks && i + 5 < marks.length; i += 6) {
      const [x, y, rx, ry, dx, dy] = marks.subarray(i, i + 6);
      const right = Math.abs(rx * dx + ry * dy) < RIGHT_SIN;
      const c = right ? RIGHT_COLOR : MARK_COLOR;
      // The outline: points from the road measured from round to the new road.
      const rim: number[][] = [];
      if (right) {
        const s = SQUARE_M;
        rim.push(v(x + rx * s, y + ry * s), v(x + (rx + dx) * s, y + (ry + dy) * s));
        rim.push(v(x + dx * s, y + dy * s));
      } else {
        const from = Math.atan2(ry, rx);
        const sweep = Math.atan2(rx * dy - ry * dx, rx * dx + ry * dy);
        for (let k = 0; k <= ARC_STEPS; k++) {
          const t = from + (sweep * k) / ARC_STEPS;
          rim.push(v(x + Math.cos(t) * ARC_M, y + Math.sin(t) * ARC_M));
        }
      }
      const centre = v(x, y);
      for (let k = 1; k < rim.length; k++) {
        fill.push(...centre, ...rim[k - 1], ...rim[k]);
        edge.push(...rim[k - 1], ...rim[k]);
        for (let j = 0; j < 3; j++) fillColor.push(c.r, c.g, c.b);
        for (let j = 0; j < 2; j++) edgeColor.push(c.r, c.g, c.b);
      }
    }
    const geometry = (xyz: number[], rgb: number[]) => {
      const g = new THREE.BufferGeometry();
      g.setAttribute('position', new THREE.Float32BufferAttribute(xyz, 3));
      g.setAttribute('color', new THREE.Float32BufferAttribute(rgb, 3));
      return g;
    };
    this.angleFill.geometry.dispose();
    this.angleFill.geometry = geometry(fill, fillColor);
    this.angleEdge.geometry.dispose();
    this.angleEdge.geometry = geometry(edge, edgeColor);
    this.angleFill.visible = this.angleEdge.visible = edge.length > 0;
  }

  /** What the bulldozer would remove, `[x, y]` per sample (a road's centreline, or a plant's or
   * building's closed outline), in the refusal red. */
  setBulldoze(segment: Float32Array) {
    this.setMarkers([], []);
    this.setPath([...segment], PREVIEW_REFUSED_COLOR, 0);
  }

  /** The road a click would change to `roadClass`, `[x, y]` per centreline sample, at that
   * class's width: blue when the city can pay, red when not (ADR 0050). */
  setUpgrade(segment: Float32Array, ok: boolean, roadClass: number) {
    this.setMarkers([], []);
    this.setPath([...segment], ok ? PREVIEW_COLOR : PREVIEW_REFUSED_COLOR, roadClass);
  }

  setHistory(remove: Float32Array, restore: Float32Array, ok: boolean, clearance?: Float32Array) {
    this.historyLoss.show(clearance);
    const pieces = (xy: Float32Array) => {
      const out: number[] = [];
      for (let i = 0; i < xy.length; i += 1 + 2 * xy[i])
        for (let j = i + 3; j < i + 1 + 2 * xy[i]; j += 2)
          out.push(xy[j - 2], xy[j - 1], xy[j], xy[j + 1], 0);
      return new Float32Array(out);
    };
    this.historyRestore.material.color.copy(ok ? PREVIEW_COLOR : PREVIEW_REFUSED_COLOR);
    for (const [mesh, xy] of [
      [this.historyRemove, remove],
      [this.historyRestore, restore],
    ] as const) {
      mesh.visible = xy.length > 0;
      mesh.geometry.dispose();
      mesh.geometry = buildRoadGeometry(pieces(xy));
    }
  }

  /** A plant's footprint, closed `[x, y]`, blue where it fits and red where it does not. */
  setPlant(outline: Float32Array, ok: boolean) {
    this.setMarkers([], []);
    this.setPath([...outline], ok ? PREVIEW_COLOR : PREVIEW_REFUSED_COLOR, null);
  }

  /** A transmission line: `ends` is `[ax, ay, aJoin, bx, by, bJoin]`, white markers where an
   * end joins; empty draws a refused red line from `a` to `b`, and `ok` false
   * a red one the city cannot pay for. `null` ends hide it. */
  setLine(ends: Float32Array | null, a: Spot | null, b: Spot | null, ok = true) {
    const markers: number[] = [];
    const colors: number[] = [];
    let line: number[] = [];
    let color = ok ? PREVIEW_COLOR : PREVIEW_REFUSED_COLOR;
    if (ends && ends.length === 6) {
      line = [ends[0], ends[1], ends[3], ends[4]];
      for (const i of [0, 3]) {
        if (ends[i + 2] !== 1) continue;
        markers.push(ends[i], 1, ends[i + 1]);
        colors.push(1, 1, 1);
      }
    } else if (ends && a && b) {
      color = PREVIEW_REFUSED_COLOR;
      line = [a.x, a.z, b.x, b.z];
    }
    this.setPath(line, color, null);
    this.setMarkers(markers, colors);
  }

  /** Outlines the rectangle the zone brush would paint from `a` to `b`; `null` hides it. */
  setZoneDrag(a: THREE.Vector3 | null, b: THREE.Vector3 | null, zone: number) {
    this.zoneDrag.visible = !!(a && b);
    if (!a || !b) return;
    this.setZoneLoop([a.x, a.z, b.x, a.z, b.x, b.z, a.x, b.z], zone);
  }

  /** Outlines the block the zone brush would fill: `[x, y]` per sample, closed; empty hides it. */
  setBlockOutline(outline: Float32Array, zone: number) {
    this.setZoneLoop([...outline], zone);
    this.zoneDrag.visible = outline.length > 4;
  }

  /** Glides markers toward their targets over `seconds`; `glide` false jumps straight there. */
  update(seconds: number, glide: boolean) {
    const position = this.markers.geometry.getAttribute('position') as
      | THREE.BufferAttribute
      | undefined;
    if (!position) return;
    const shown = position.array as Float32Array;
    const k = glide ? 1 - Math.exp(-seconds * GLIDE_RATE) : 1;
    let moving = false;
    for (let i = 0; i < shown.length; i++) {
      const gap = this.markerTarget[i] - shown[i];
      if (gap === 0) continue;
      shown[i] = Math.abs(gap) < 0.01 ? this.markerTarget[i] : shown[i] + gap * k;
      moving = true;
    }
    if (moving) position.needsUpdate = true;
  }

  /** `xy` is `[x, y]` per centreline point; `roadClass` null draws no ribbon. Hides a grid's
   * left-out edges and a draft's changing roads, which only `setGrid` and `setRoad` draw. */
  private setPath(xy: number[], color: THREE.Color, roadClass: number | null) {
    const points: THREE.Vector3[] = [];
    const segments: number[] = [];
    for (let i = 0; i < xy.length; i += 2) {
      points.push(new THREE.Vector3(xy[i], LINE_Y, xy[i + 1]));
      if (i >= 2 && roadClass !== null)
        segments.push(xy[i - 2], xy[i - 1], xy[i], xy[i + 1], roadClass);
    }
    (this.line.material as THREE.LineBasicMaterial).color.copy(color);
    this.line.visible = points.length > 1;
    this.line.geometry.dispose();
    this.line.geometry = new THREE.BufferGeometry().setFromPoints(points);
    this.setRibbon(segments, color);
    this.dropped.visible = false;
    this.reclass.visible = false;
    this.cutOff.visible = false;
    this.demolition.visible = false;
  }

  /** `[ax, ay, bx, by, class]` per road-wide piece. */
  private setRibbon(segments: number[], color: THREE.Color) {
    this.ribbon.material.color.copy(color);
    this.ribbon.visible = segments.length > 0;
    this.ribbon.geometry.dispose();
    const pieces = new Float32Array(segments);
    this.ribbon.geometry = buildRoadGeometry(pieces);
    const arrows: number[] = [];
    eachArrow(pieces, DRAFTED, (corners) => {
      for (const [x, z] of corners) arrows.push(x, 0, z);
    });
    this.arrows.visible = arrows.length > 0;
    this.arrows.geometry.dispose();
    this.arrows.geometry = new THREE.BufferGeometry();
    this.arrows.geometry.setAttribute('position', new THREE.Float32BufferAttribute(arrows, 3));
  }

  /** Same marker count as now: keep drawn positions and glide. Otherwise jump. */
  private setMarkers(markers: number[], colors: number[]) {
    const target = new Float32Array(markers);
    const old = this.markers.geometry.getAttribute('position');
    const shown =
      old && old.array.length === target.length ? (old.array as Float32Array) : target.slice();
    this.markerTarget = target;
    const geom = new THREE.BufferGeometry();
    geom.setAttribute('position', new THREE.BufferAttribute(shown, 3));
    geom.setAttribute('color', new THREE.Float32BufferAttribute(colors, 3));
    this.markers.geometry.dispose();
    this.markers.geometry = geom;
  }

  private setZoneLoop(xy: number[], zone: number) {
    const points = [];
    for (let i = 0; i < xy.length; i += 2) points.push(new THREE.Vector3(xy[i], LINE_Y, xy[i + 1]));
    this.zoneDrag.geometry.dispose();
    this.zoneDrag.geometry = new THREE.BufferGeometry().setFromPoints(points);
    (this.zoneDrag.material as THREE.LineBasicMaterial).color.set(ZONE_OUTLINE[zone] ?? 0xffffff);
  }
}

/** A road-wide translucent ribbon, hidden until given pieces. */
function ribbonMesh() {
  const mesh = new THREE.Mesh(
    new THREE.BufferGeometry(),
    new THREE.MeshBasicMaterial({
      color: PREVIEW_COLOR,
      transparent: true,
      opacity: RIBBON_OPACITY,
      // Overlapping pads and ribbons sit at one height; Less rejects the second layer, so
      // joints are not darker. Buildings still hide what is behind them.
      depthFunc: THREE.LessDepth,
    }),
  );
  mesh.position.y = RIBBON_Y;
  mesh.renderOrder = 6;
  mesh.visible = false;
  return mesh;
}

/** Dashed lines, `[x0, y0, x1, y1]` each; null or empty hides them. */
function setDashes(
  lines: THREE.LineSegments<THREE.BufferGeometry, THREE.LineDashedMaterial>,
  xy: Float32Array | null,
) {
  const points: THREE.Vector3[] = [];
  for (let i = 0; xy && i + 3 < xy.length; i += 4)
    points.push(
      new THREE.Vector3(xy[i], LINE_Y, xy[i + 1]),
      new THREE.Vector3(xy[i + 2], LINE_Y, xy[i + 3]),
    );
  lines.geometry.dispose();
  lines.geometry = new THREE.BufferGeometry().setFromPoints(points);
  lines.computeLineDistances();
  lines.visible = points.length > 0;
}
