import type { Sim } from './pkg/sim_wasm';
import type { BuildingMessage } from './protocol';

type Post = (msg: BuildingMessage, transfer: Transferable[]) => void;

/** Growth and condition changes share a clock so a paint update can never
 * overtake the geometry that determines its packed order. */
export class BuildingSender {
  private version = -1;
  private care = -1;
  private sentAt = -Infinity;
  private readonly post: Post;

  constructor(post: Post) {
    this.post = post;
  }

  reset() {
    this.version = this.care = -1;
    this.sentAt = -Infinity;
  }

  send(s: Sim, force = false, now = performance.now()) {
    if (!force && now - this.sentAt < 250) return;
    const version = s.buildings_version();
    const care = s.care_version();
    const paintOnly = version === this.version;
    if (paintOnly && care === this.care) return;

    const looks = s.home_looks();
    if (paintOnly) {
      this.post({ type: 'buildings', looks, paintOnly }, [looks.buffer]);
    } else {
      const data = s.building_snapshot();
      const ids = s.building_ids();
      const stalls = s.building_stalls();
      const sites = s.building_sites();
      this.post({ type: 'buildings', data, ids, looks, stalls, sites, paintOnly }, [
        data.buffer,
        stalls.buffer,
        sites.buffer,
        ids.buffer,
        looks.buffer,
      ]);
    }
    this.version = version;
    this.care = care;
    this.sentAt = now;
  }
}
