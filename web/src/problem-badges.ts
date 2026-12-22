// Red badges over buildings a service fails: a bolt for no power (ADR 0041), a drop for no
// water (ADR 0052). Nearby ones share a badge with a count, over an area that grows as the
// camera pulls back. Display only: the sim decides who is served.
import * as THREE from 'three';

export type Problem = 'power' | 'water';
/** Where a badge points: above a roof, in sim metres. */
export interface Spot {
  x: number;
  top: number;
  y: number;
}
export interface Badge extends Spot {
  count: number;
}

/** Badge height on screen, CSS pixels, and the space one is given before it shares. */
const BADGE_PX = 34;
const SHARE_PX = 100;
/** Areas smaller than this hold about one building, so badges stop sharing. */
const MIN_AREA_M = 32;
/** Texture pixels per CSS pixel. */
const SHARP = 3;

/** Side of the square area, in metres, whose problems share a badge; 0 = none do. Powers of
 * two, so badges regroup in steps as the camera zooms and hold still as it pans. */
export function shareArea(metresPerPixel: number): number {
  const side = 2 ** Math.ceil(Math.log2(SHARE_PX * metresPerPixel));
  return side < MIN_AREA_M ? 0 : side;
}

/** One badge per area with a problem, at the middle of its buildings and over the tallest. */
export function groupProblems(spots: readonly Spot[], area: number): Badge[] {
  if (area === 0) return spots.map((s) => ({ ...s, count: 1 }));
  const groups = new Map<string, Badge>();
  for (const s of spots) {
    const key = `${Math.floor(s.x / area)},${Math.floor(s.y / area)}`;
    const g = groups.get(key);
    if (!g) {
      groups.set(key, { ...s, count: 1 });
      continue;
    }
    g.x += (s.x - g.x) / ++g.count;
    g.y += (s.y - g.y) / g.count;
    g.top = Math.max(g.top, s.top);
  }
  return [...groups.values()];
}

/** The count beside the symbol; one building needs none. */
export const badgeLabel = (count: number) => (count < 2 ? '' : count > 99 ? '99+' : String(count));

/** Badge width for a label, CSS pixels: a circle alone, a pill with a count. */
const badgeWidth = (label: string) => BADGE_PX - 6 + (label ? 4 + label.length * 9 : 0);

/** White symbols in a 24 x 24 box, as in the top bar. */
const SYMBOLS: Record<Problem, string> = {
  power: 'M13.5 2 4.5 13.5h6.2L9.800 22l9.200-12h-6.300z',
  water: 'M12 2.500C9 7 6 10.400 6 14a6 6 0 0 0 12 0c0-3.600-3-7-6-11.500z',
};

function paintBadge(problem: Problem, label: string): THREE.Texture {
  const width = badgeWidth(label);
  const canvas = document.createElement('canvas');
  canvas.width = width * SHARP;
  canvas.height = BADGE_PX * SHARP;
  const g = canvas.getContext('2d');
  if (g) {
    g.scale(SHARP, SHARP);
    const [r, mid] = [BADGE_PX / 2 - 4.5, width / 2];
    const body = r * 2 + 1.5;
    // The pointer first, so the rim runs over its top.
    const shape = new Path2D();
    shape.roundRect(1.5, 1.5, width - 3, body, body / 2);
    const pointer = new Path2D(`M${mid - 5} ${body}h10L${mid} ${BADGE_PX - 1}z`);
    g.lineJoin = 'round';
    g.lineWidth = 3;
    g.strokeStyle = '#ffffff';
    g.stroke(pointer);
    g.stroke(shape);
    g.fillStyle = '#d6333a';
    g.fill(shape);
    g.fill(pointer);
    g.fillStyle = '#ffffff';
    g.save();
    g.translate(BADGE_PX / 2 - 3 - 8.5, 1.5 + body / 2 - 8.5);
    g.scale(17 / 24, 17 / 24);
    g.fill(new Path2D(SYMBOLS[problem]));
    g.restore();
    g.font = '700 14px system-ui, sans-serif';
    g.textBaseline = 'middle';
    g.fillText(label, BADGE_PX - 9, 2.5 + body / 2);
  }
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  return texture;
}

export class ProblemBadges {
  readonly group = new THREE.Group();
  private readonly spots: Record<Problem, Spot[]> = { power: [], water: [] };
  /** One material per symbol and label, kept: there are at most a hundred of each. */
  private readonly materials = new Map<string, THREE.SpriteMaterial>();
  private readonly paint: typeof paintBadge;
  private area = -1;
  private pixel = 0;

  constructor(paint = paintBadge) {
    this.paint = paint;
  }

  set(problem: Problem, spots: Spot[]) {
    this.spots[problem] = spots;
    this.area = -1;
  }

  /** Each frame: regroups when the zoom step, the window or a problem changed. `distance` is
   * how far the camera is from what it looks at; `fov` its vertical angle in degrees. */
  update(distance: number, fov: number, screenHeight: number) {
    const pixel = (2 * Math.tan(THREE.MathUtils.degToRad(fov / 2))) / screenHeight;
    const area = shareArea(pixel * distance);
    if (area === this.area && pixel === this.pixel) return;
    this.area = area;
    this.pixel = pixel;
    this.group.clear();
    const { power, water } = this.spots;
    const placed = new Set<string>();
    const key = (b: Spot) =>
      area ? `${Math.floor(b.x / area)},${Math.floor(b.y / area)}` : `${b.x},${b.y}`;
    const waterBadges = groupProblems(water, area);
    const dry = new Map(waterBadges.map((b) => [key(b), b]));
    for (const b of groupProblems(power, area)) {
      const w = dry.get(key(b));
      if (!w) {
        this.add('power', b, 0.5);
        continue;
      }
      // The same place lacks both: side by side over the middle of all of them.
      placed.add(key(b));
      const n = b.count + w.count;
      const x = (b.x * b.count + w.x * w.count) / n;
      const y = (b.y * b.count + w.y * w.count) / n;
      const top = Math.max(b.top, w.top);
      this.add('power', { x, y, top, count: b.count }, 1);
      this.add('water', { x, y, top, count: w.count }, 0);
    }
    for (const b of waterBadges) if (!placed.has(key(b))) this.add('water', b, 0.5);
  }

  /** `anchor` is the share of the badge's width left of the spot. */
  private add(problem: Problem, b: Badge, anchor: number) {
    const label = badgeLabel(b.count);
    const key = problem + label;
    let material = this.materials.get(key);
    if (!material) {
      material = new THREE.SpriteMaterial({
        map: this.paint(problem, label),
        sizeAttenuation: false,
        depthTest: false,
        depthWrite: false,
        fog: false,
        toneMapped: false,
      });
      this.materials.set(key, material);
    }
    const sprite = new THREE.Sprite(material);
    sprite.position.set(b.x, b.top, b.y);
    sprite.center.set(anchor, 0);
    sprite.scale.set(badgeWidth(label) * this.pixel, BADGE_PX * this.pixel, 1);
    sprite.renderOrder = 9;
    this.group.add(sprite);
  }
}
