// What residents ask for (ADR 0116): the homes it is about, blue where the spot on show would help them
// and pale where it would not, and the site itself. The sim says which is which.
import * as THREE from 'three';
import { clearMesh, flat, mesh, Triangles } from './overlay-mesh.ts';
import type { RequestHelp } from './protocol.ts';
import { outline } from './zone-preview.ts';

const onTop = (opacity: number) => {
  const material = flat(opacity);
  material.depthTest = false;
  return material;
};

const HELPED = new THREE.Color(0x3d8bfd);
const NOT = new THREE.Color(0xf2eee2);
const SITE = new THREE.Color(0xffffff);
const FITS = new THREE.Color(0x0b9a63);
const REFUSED = new THREE.Color(0xe5484d);
const SITE_EDGE_M = 1.6;

export class RequestLayer {
  readonly group = new THREE.Group();
  private readonly fill = mesh(flat(0.34), 6.5, 0.2);
  private readonly edges = mesh(flat(0.95), 7, 0.3);
  /** Seen through houses, so it is never lost among them. */
  private readonly site = mesh(onTop(0.8), 8, 0.35);
  private readonly siteEdge = mesh(onTop(1), 9, 0.4);

  constructor() {
    this.group.add(this.fill, this.edges, this.site, this.siteEdge);
    this.group.visible = false;
  }

  /** What `requestHelp` said; null puts it all away. */
  set(help: Pick<RequestHelp, 'homes' | 'outline' | 'reason'> | null) {
    const meshes = [this.fill, this.edges, this.site, this.siteEdge];
    this.group.visible = !!help;
    for (const m of meshes) m.visible = !!help;
    if (!help) return meshes.forEach(clearMesh);
    const { homes, outline: ring } = help;
    const [site, siteEdge] = [new Triangles(), new Triangles()];
    // Closed: the last point is the first again.
    const corners = ring.length / 2 - 1;
    if (corners > 2) site.ring(ring, 0, corners, SITE);
    for (let i = 0; i + 3 < ring.length; i += 2) {
      const color = help.reason === 0 ? FITS : REFUSED;
      siteEdge.segment(ring[i], ring[i + 1], ring[i + 2], ring[i + 3], SITE_EDGE_M, color);
    }
    site.upload(this.site);
    siteEdge.upload(this.siteEdge);
    const [fill, edges] = [new Triangles(), new Triangles()];
    for (let i = 0; i < homes.length; i += 2 + 2 * homes[i + 1]) {
      const [helped, n] = homes.subarray(i, i + 2);
      if (helped) fill.ring(homes, i + 2, n, HELPED);
      outline(edges, homes.subarray(i + 2, i + 2 + 2 * n), helped ? HELPED : NOT);
    }
    fill.upload(this.fill);
    edges.upload(this.edges);
  }
}
