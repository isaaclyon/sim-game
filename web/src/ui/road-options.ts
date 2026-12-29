// Road tool shape modes, snap toggles and block/offset distances.
import { Snap } from '../protocol';
import type { Option } from './catalog';

/** How the road tool works: draw a road of a shape, offset an existing road, lay a preset or
 * grid, or click roads to change their class. */
export type RoadMode =
  | 'straight'
  | 'curve'
  | 'continuous'
  | 'parallel'
  | 'culdesac'
  | 'crescent'
  | 'grid'
  | 'upgrade';

/** Block sizes for Grid and offset distances for Parallel, multiples of the 8 m zone cell. */
const GRID_CELLS = [48, 64, 80, 96, 112];
const gridCell = (cell: number): Option => ({
  id: `grid-${cell}`,
  label: `${cell} m`,
  tip: `Use ${cell} m spacing for grids and parallel roads.`,
  group: 'Block size',
  action: { kind: 'gridCell', cell },
});

export const ROAD_OPTIONS: Option[] = [
  {
    id: 'straight',
    icon: 'straight',
    label: 'Straight',
    tip: 'Click the start, then the end.',
    key: 'R',
    action: { kind: 'roadMode', mode: 'straight' },
  },
  {
    id: 'curve',
    icon: 'curve',
    label: 'Curve',
    tip: 'Click the start, a bend point, then the end.',
    key: 'V',
    action: { kind: 'roadMode', mode: 'curve' },
  },
  {
    id: 'continuous-curve',
    icon: 'winding',
    label: 'Winding',
    tip: 'A chain of smoothly joined curves.',
    action: { kind: 'roadMode', mode: 'continuous' },
  },
  {
    id: 'parallel-road',
    icon: 'parallel',
    label: 'Parallel',
    tip: 'Click beside any straight or curved road to lay a matching road one block back.',
    action: { kind: 'roadMode', mode: 'parallel' },
  },
  {
    id: 'culdesac-road',
    icon: 'culdesac',
    label: 'Cul-de-sac',
    tip: 'Click the start on a road, then the far end for a quiet turning circle.',
    action: { kind: 'roadMode', mode: 'culdesac' },
  },
  {
    id: 'crescent-road',
    icon: 'crescent',
    label: 'Crescent',
    tip: 'Click on a road, then pull out to arch a symmetrical loop back to it.',
    action: { kind: 'roadMode', mode: 'crescent' },
  },
  {
    id: 'grid-road',
    icon: 'grid',
    label: 'Grid',
    tip: 'Click the start and the end of the first edge, then click to fill whole blocks.',
    action: { kind: 'roadMode', mode: 'grid' },
  },
  {
    id: 'upgrade-road',
    icon: 'upgrade',
    label: 'Upgrade',
    tip: 'Click a road to give it the chosen type; alleys become streets.',
    action: { kind: 'roadMode', mode: 'upgrade' },
  },
  {
    id: 'snap-angle',
    label: 'Angle',
    tip: 'Snap to 15° steps from the road you start on.',
    group: 'Snaps',
    action: { kind: 'snap', flag: Snap.Angle },
  },
  {
    id: 'snap-guides',
    label: 'Guide lines',
    tip: 'Line up with nearby road ends.',
    group: 'Snaps',
    action: { kind: 'snap', flag: Snap.Guides },
  },
  {
    id: 'snap-length',
    label: 'Length',
    tip: 'Snap lengths to whole 8 m cells.',
    group: 'Snaps',
    action: { kind: 'snap', flag: Snap.Length },
  },
  ...GRID_CELLS.map(gridCell),
];
