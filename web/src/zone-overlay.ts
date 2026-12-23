// The zone grid as a translucent tint over the ground, and lot edges over it. Both draw in
// the transparent pass after every opaque mesh, then roads cover them. Freshly painted cells
// flash a lighter shade of their new zone (white when unzoned), then fade to the plain tint.
import * as THREE from 'three';
import { ZONE_OVERLAY, ZONE_OVERLAY_ALPHA } from './palette.ts';
import { ON_LAND } from './scenery/river-bed.ts';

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

function zoneMaterial(palette: THREE.Vector4[], alphaTest: number) {
  const material = new THREE.MeshBasicMaterial({
    alphaTest,
    transparent: true,
    depthWrite: false,
    side: THREE.DoubleSide,
    ...ON_LAND,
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
  private rings: Float32Array = new Float32Array();
  private flash?: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
  private flashStart = 0;
  private cells?: Uint8Array;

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
      const geom = new THREE.BufferGeometry();
      geom.setAttribute('uv', new THREE.Float32BufferAttribute([0, 0, 1, 0, 1, 1, 0, 1], 2));
      geom.setIndex([0, 1, 2, 0, 2, 3]);
      // Unzoned texels are discarded; zoned ones blend over the ground.
      this.zones = new THREE.Mesh(geom, zoneMaterial(TINTS, 0.05));
      this.zones.renderOrder = 1;
      this.zones.frustumCulled = false;
      this.group.add(this.zones);
    }
    // Another city's map can be another size.
    const [x1, y1] = [x0 + cols * size, y0 + rows * size];
    const corners = [x0, 0, y0, x1, 0, y0, x1, 0, y1, x0, 0, y1];
    const geometry = this.zones.geometry;
    const position = geometry.getAttribute('position');
    if (!position) geometry.setAttribute('position', new THREE.Float32BufferAttribute(corners, 3));
    else {
      position.array.set(corners);
      position.needsUpdate = true;
      geometry.computeBoundingSphere();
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
      this.flash = new THREE.Mesh(this.zones.geometry, zoneMaterial(FLASH_TINTS, 0.02));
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

  private drawLots() {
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
