// A road drawn as its lanes, seen from above, for the roads board and the upgrade sign. Each
// class is one entry here; a new road type adds its own strips.
import {
  type Layout,
  type Strip as LayoutStrip,
  type Preset,
  RoadClass,
  StripKind,
} from '../protocol';
import { type Look, lookOf } from '../road-designs';
import { h } from './dom';

/** Strips from one side of the road to the other: `kerb` a sidewalk, `lane` plain asphalt,
 * `trees` a sidewalk with trees, `line` a lane under a dashed line, `middle` a lane under the
 * solid centre line, `go` a lane with an arrow, `walk` paving with
 * a row of trees, `bike` a bike lane,
 * `bus` a lane for buses. */
type Strip =
  | 'kerb'
  | 'trees'
  | 'lane'
  | 'line'
  | 'middle'
  | 'go'
  | 'go line'
  | 'walk'
  | 'bike'
  | 'bus';
const LANES: Record<Preset, Strip[]> = {
  [RoadClass.Street]: ['kerb', 'lane', 'line', 'kerb'],
  [RoadClass.Main]: ['kerb', 'lane', 'line', 'middle', 'line', 'kerb'],
  [RoadClass.Alley]: ['lane'],
  [RoadClass.TreeLined]: ['trees', 'lane', 'line', 'trees'],
  [RoadClass.OneWay]: ['kerb', 'go', 'go line', 'kerb'],
  [RoadClass.OneWayBack]: ['kerb', 'go', 'go line', 'kerb'],
  [RoadClass.Pedestrian]: ['kerb', 'walk', 'kerb'],
  [RoadClass.BikeLanes]: ['kerb', 'bike', 'lane', 'line', 'bike', 'kerb'],
  [RoadClass.BusLanes]: ['kerb', 'bus', 'lane', 'middle', 'bus', 'kerb'],
};

const KINDS = ['car', 'own-bus', 'own-bike', 'bed', 'median', 'barrier', '', 'platform'];

type Cell = Pick<LayoutStrip, 'kind' | 'back' | 'width'>;

/** A design's strips, as wide as they are on the ground, each lane with its arrow. */
function designLanes(strips: Cell[], walks: [number, number]): HTMLElement {
  const wide = (metres: number) => `flex: ${metres} 1 0`;
  const walk = (metres: number) => h('i', { class: 'own-kerb', style: wide(metres) });
  const cells = strips.map((s, i) => {
    const before = strips[i - 1];
    const lane = s.kind <= StripKind.Bike;
    const parted = lane && before && before.kind <= StripKind.Bike;
    const line = !parted ? '' : before.back !== s.back ? ' middle' : ' line';
    const way = s.kind === StripKind.Car || s.kind === StripKind.Bus ? ' go' : '';
    const back = way && s.back ? ' back' : '';
    return h('i', {
      class: `${KINDS[s.kind]}${line}${way}${back}`,
      style: wide(s.width),
    });
  });
  return h(
    'span',
    { class: 'lanes own', 'aria-hidden': 'true' },
    walk(walks[0]),
    ...cells,
    walk(walks[1]),
  );
}

const lookLanes = ({ strips, half, leftEdge, rightEdge }: Look) =>
  designLanes(
    strips.map((s) => ({ ...s, width: s.left - s.right })),
    [leftEdge - half, rightEdge - half],
  );

/** The same for a layout with sidewalks of its own that no road is built to. */
export function layoutLanes({ strips }: Layout): HTMLElement {
  const inner = strips.filter((s) => s.kind !== StripKind.Sidewalk);
  return designLanes(inner, [strips[0].width, strips[strips.length - 1].width]);
}

export function roadLanes(roadClass: RoadClass, dirt = false): HTMLElement {
  const design = lookOf(roadClass);
  if (design) return lookLanes(design);
  const alley = roadClass === RoadClass.Alley ? ' alley' : '';
  return h(
    'span',
    { class: `lanes${alley}${dirt ? ' dirt' : ''}`, 'aria-hidden': 'true' },
    ...LANES[roadClass as Preset].map((strip) => h('i', { class: strip })),
  );
}
