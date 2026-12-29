// Zoned land as a translucent tint over the ground: each lot to its edges, the zone grid's
// cells where there is no lot, and lot edges over both. They draw in
// the transparent pass after every opaque mesh, then roads cover them. Freshly painted cells
// flash a lighter shade of their new zone (white when unzoned), then fade to the plain tint.
import * as THREE from 'three';
import { clearMesh, flat, mesh, Triangles } from './overlay-mesh.ts';
import { ZONE_OVERLAY, ZONE_OVERLAY_ALPHA } from './palette.ts';
import { MARK_LOTS, OFF_LOTS, ON_LAND } from './scenery/river-bed.ts';

// Match the old RGBA8 tints, including rounding, using the worker's single byte
// per cell. A flash uses zero for unchanged and zone + 1 for changed (even unzoning).
const WHITE = new THREE.Color(0xffffff);
const CLEAR = new THREE.Vector4(0, 0, 0, 0);
const byte = (v: number) => Math.floor(v * 255) / 255;
const tint = (c: THREE.Color, a: number) =>
  new THREE.Vector4(byte(c.r), byte(c.g), byte(c.b), byte(a));
const TINTS = ZONE_OVERLAY.map((hex) =>
  hex === null ? CLEAR : tint(new THREE.Color(hex), ZONE_OVERLAY_ALPHA),
);
const FLASH_TINTS = [
  CLEAR,
  ...ZONE_OVERLAY.map((hex) =>
    tint(hex === null ? WHITE : new THREE.Color(hex).lerp(WHITE, 0.5), 1),
  ),
];

function zoneMaterial(palette: THREE.Vector4[], alphaTest: number, where: object) {
  const material = new THREE.MeshBasicMaterial({
    alphaTest,
    transparent: true,
    depthWrite: false,
    side: THREE.DoubleSide,
    ...where,
  });
  material.customProgramCacheKey = () => `zone-${palette.length}`;
  material.onBeforeCompile = (shader) => {
    shader.uniforms.zoneTints = { value: palette };
    shader.fragmentShader =
      `uniform vec4 zoneTints[${palette.length}];\n${shader.fragmentShader}`.replace(
        '#include <map_fragment>',
        'diffuseColor *= zoneTints[int(texture2D(map, vMapUv).r * 255.0 + 0.5)];',
      );
  };
  return material;
}

function zoneTexture(data: Uint8Array, cols: number, rows: number) {
  const texture = new THREE.DataTexture(data, cols, rows, THREE.RedFormat);
  texture.magFilter = texture.minFilter = THREE.NearestFilter;
  texture.needsUpdate = true;
  return texture;
}

const LOT_COLOR = 0x5d6656;
/** How long painted cells glow, in seconds, and how strongly at first. */
export const FLASH_SECONDS = 0.6;
const FLASH_PEAK = 0.75;

export class ZoneOverlay {
  readonly group = new THREE.Group();
  private zones?: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  private lots?: THREE.LineSegments;
  /** The tint of zoned lots. Cells keep off it, so where both reach it is not darker. */
  private readonly fills = mesh(
    Object.assign(flat(ZONE_OVERLAY_ALPHA), MARK_LOTS) as THREE.Material,
    0.9,
    0,
  );
  private lotZones: Uint8Array = new Uint8Array();
  private rings: Float32Array = new Float32Array();
  private flash?: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  private flashStart = 0;
  private cells?: Uint8Array;
  private layout = '';

  constructor() {
    this.group.visible = false;
  }

  /**
   * `cells` is one `Zone` byte per cell, row-major; `layout` is
   * `[originX, originY, cellSize, cols, rows]` (see `zones` in protocol.ts). With `now`
   * (seconds), cells that changed since the last grid flash from that time.
   */
  setZones(
    cells: Uint8Array,
    layout: [number, number, number, number, number],
    now: number | null = null,
  ) {
    const [x0, y0, size, cols, rows] = layout;
    // Row 0 of the texture is the grid's first row, at v = 0, which the geometry puts at y0.
    const texture = zoneTexture(cells, cols, rows);
    if (!this.zones) {
      // Unzoned texels are discarded; zoned ones blend over the ground.
      this.zones = new THREE.Mesh(new THREE.BufferGeometry(), zoneMaterial(TINTS, 0.05, OFF_LOTS));
      this.zones.renderOrder = 1;
      this.zones.frustumCulled = false;
      this.group.add(this.zones);
    }
    // Another city's map can be another size.
    if (`${layout}` !== this.layout) {
      this.layout = `${layout}`;
      const [x1, y1] = [x0 + cols * size, y0 + rows * size];
      const corners = [x0, 0, y0, x1, 0, y0, x1, 0, y1, x0, 0, y1];
      const geom = new THREE.BufferGeometry();
      geom.setAttribute('position', new THREE.Float32BufferAttribute(corners, 3));
      geom.setAttribute('uv', new THREE.Float32BufferAttribute([0, 0, 1, 0, 1, 1, 0, 1], 2));
      geom.setIndex([0, 1, 2, 0, 2, 3]);
      this.zones.geometry.dispose();
      this.zones.geometry = geom;
      if (this.flash) this.flash.geometry = geom;
    }
    this.zones.material.map?.dispose();
    this.zones.material.map = texture;
    this.zones.material.needsUpdate = true;
    const before = this.cells;
    this.cells = cells;
    if (now === null || before?.length !== cells.length) {
      this.clearFlash();
      return;
    }
    let glow: Uint8Array | undefined;
    for (let i = 0; i < cells.length; i++) {
      if (cells[i] === before[i]) continue;
      glow ??= new Uint8Array(cells.length);
      glow[i] = cells[i] + 1;
    }
    if (!glow) return;
    const flashTexture = zoneTexture(glow, cols, rows);
    if (!this.flash) {
      this.flash = new THREE.Mesh(this.zones.geometry, zoneMaterial(FLASH_TINTS, 0.02, ON_LAND));
      this.flash.renderOrder = 1.5;
      this.flash.frustumCulled = false;
      this.group.add(this.flash);
    }
    this.flash.material.map?.dispose();
    this.flash.material.map = flashTexture;
    this.flash.material.opacity = FLASH_PEAK;
    this.flash.material.needsUpdate = true;
    this.flash.visible = true;
    this.flashStart = now;
  }

  private clearFlash() {
    if (!this.flash) return;
    this.flash.visible = false;
    this.flash.material.map?.dispose();
    this.flash.material.map = null;
  }

  /** Fades the paint flash at `now` (seconds); true while it still shows. */
  animate(now: number): boolean {
    if (!this.flash?.visible) return false;
    const p = (now - this.flashStart) / FLASH_SECONDS;
    if (p >= 1) this.clearFlash();
    this.flash.material.opacity = FLASH_PEAK * (1 - Math.min(Math.max(p, 0), 1)) ** 2;
    return this.flash.visible;
  }

  /** Editing aids can stay hidden for the entire session. Hold the worker
   * snapshot, expanding each edge into a line only while zoning. */
  setVisible(visible: boolean) {
    if (visible === this.group.visible) return;
    this.group.visible = visible;
    this.drawLots();
  }

  /** `[n, x0, y0, …]` per lot (see `lots` in protocol.ts). */
  setLots(rings: Float32Array) {
    this.rings = rings;
    this.drawLots();
  }

  /** `loose` replaces the tinted cells of `setZones` and `lots` has a zone per lot (see
   * `zoneColors` in protocol-zoning.ts). */
  setColors(loose: Uint8Array, lots: Uint8Array) {
    const map = this.zones?.material.map;
    if (map) {
      (map.image as { data: Uint8Array }).data = loose;
      map.needsUpdate = true;
    }
    this.lotZones = lots;
    this.drawLots();
  }

  private drawFills() {
    clearMesh(this.fills);
    this.fills.visible = this.group.visible && this.lotZones.length > 0;
    if (!this.fills.visible) return;
    if (!this.fills.parent) this.group.add(this.fills);
    const { rings } = this;
    const out = new Triangles();
    for (let i = 0, lot = 0; i < rings.length; i += 1 + 2 * rings[i], lot++) {
      const hex = ZONE_OVERLAY[this.lotZones[lot]];
      if (hex) out.ring(rings, i + 1, rings[i], new THREE.Color(hex));
    }
    out.upload(this.fills);
  }

  private drawLots() {
    this.drawFills();
    if (!this.group.visible) {
      if (this.lots) {
        this.lots.geometry.dispose();
        this.lots.geometry = new THREE.BufferGeometry();
      }
      return;
    }
    const { rings } = this;
    const pos: number[] = [];
    for (let i = 0; i < rings.length; ) {
      const n = rings[i];
      const at = (k: number) => i + 1 + 2 * (k % n);
      for (let k = 0; k < n; k++) {
        const [a, b] = [at(k), at(k + 1)];
        pos.push(rings[a], 0.1, rings[a + 1], rings[b], 0.1, rings[b + 1]);
      }
      i += 1 + 2 * n;
    }
    const geom = new THREE.BufferGeometry();
    geom.setAttribute('position', new THREE.BufferAttribute(new Float32Array(pos), 3));
    if (!this.lots) {
      const material = new THREE.LineBasicMaterial({
        color: LOT_COLOR,
        transparent: true,
        opacity: 0.35,
        depthWrite: false,
      });
      this.lots = new THREE.LineSegments(geom, material);
      this.lots.renderOrder = 2;
      this.lots.frustumCulled = false;
      this.group.add(this.lots);
    } else {
      this.lots.geometry.dispose();
      this.lots.geometry = geom;
    }
  }
}
