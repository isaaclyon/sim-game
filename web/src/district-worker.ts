// The worker's side of districts (ADR 0099): it asks the sim and passes its answers on.
import type { Sim } from './pkg/sim_wasm';
import type {
  CouncilCommand,
  DistrictCommand,
  DistrictMap,
  DistrictPreview,
  DistrictRefusal,
  DistrictState,
  FromWorker,
} from './protocol';

type Post = (msg: FromWorker, transfer?: Transferable[]) => void;
type Preview = Extract<DistrictCommand, { type: 'previewDistrict' }>;
const STRIDE = 9;

/** Carries out what the council decided or the mayor drew. Returns whether anything changed. */
export function decide(s: Sim, msg: Exclude<CouncilCommand, Preview>): boolean {
  if (msg.type === 'enact') return s.enact(msg.policy, msg.level, msg.until);
  if (msg.type === 'enactIn') {
    const { district, policy, level, until, version } = msg;
    return s.enact_in(district, policy, level, until, version);
  }
  return s.draw_district(new Float32Array(msg.path), msg.erase);
}

export function previewDistrict(s: Sim | undefined, msg: Preview, post: Post) {
  const data = s?.district_preview(new Float32Array(msg.path), msg.erase);
  const [refusal, district, isNew] = data ?? [1, 0, 0];
  const outlines = data?.slice(3) ?? new Float32Array();
  const answer: DistrictPreview = {
    type: 'districtPreview',
    revision: msg.revision,
    refusal: refusal as DistrictRefusal,
    district,
    isNew: isNew === 1,
    outlines,
  };
  post(answer, [outlines.buffer]);
}

export function readDistricts(s: Sim, data: Float32Array): DistrictState[] {
  const out: DistrictState[] = [];
  for (let i = 0; i < data.length; i += STRIDE) {
    const [id, , , calm, held, streets, residents, cars, passing] = data.subarray(i, i + STRIDE);
    out.push({
      id,
      name: s.district_name(id),
      calm: calm === 1,
      heldUntil: held || null,
      streets,
      residents,
      cars,
      passing,
    });
  }
  return out;
}

/** What the map shows of the districts, which changes with them and, once there are any, the roads. */
export function districtKey(s: Sim, data: Float32Array): string {
  return data.length > 0 ? `${s.districts_version()}/${s.roads_version()}` : 'none';
}

export function districtMap(s: Sim, data: Float32Array): DistrictMap {
  const names: DistrictMap['names'] = [];
  for (let i = 0; i < data.length; i += STRIDE) {
    const [id, x, y, calm] = data.subarray(i, i + STRIDE);
    names.push({ id, name: s.district_name(id), x, y, calm: calm === 1 });
  }
  const [x0, y0, cell, cols, rows] = s.zone_layout();
  return {
    type: 'districts',
    cells: s.district_cells(),
    layout: [x0, y0, cell, cols, rows],
    streets: s.district_streets(),
    names,
  };
}
