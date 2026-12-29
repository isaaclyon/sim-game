// Organic road tools: parallel offset, cul-de-sac and crescent presets.
import type { RoadClass } from './protocol-designs.ts';

/** 0 = cul-de-sac, 1 = crescent, matching `sim::world::organic`. */
export type PresetKind = 0 | 1;

export type OrganicCommand =
  | {
      type: 'previewParallel';
      revision: number;
      x: number;
      y: number;
      offset: number;
      class: RoadClass;
    }
  | {
      type: 'buildParallel';
      id: number;
      shown?: Float32Array;
      x: number;
      y: number;
      offset: number;
      class: RoadClass;
    }
  | {
      type: 'previewPreset';
      revision: number;
      kind: PresetKind;
      points: number[];
      reach?: number;
      class: RoadClass;
    }
  | {
      type: 'buildPreset';
      id: number;
      kind: PresetKind;
      points: number[];
      reach?: number;
      class: RoadClass;
    };

export type OrganicMessage = {
  type: 'presetPreview';
  revision: number;
  /** `[ax, ay, a_join, bx, by, b_join]` per preview segment, as `gridPreview.roads`. */
  roads: Float32Array;
  /** Guided `[ax, ay, bx, by]` span line shown in red when refused. */
  edge: Float32Array;
  length: number;
  cost: number | null;
  affordable: boolean;
};
