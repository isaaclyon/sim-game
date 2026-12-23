// A road drawn as its lanes, seen from above, for the roads board and the upgrade sign. Each
// class is one entry here; a new road type adds its own strips.
import { RoadClass } from '../protocol';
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
const LANES: Record<RoadClass, Strip[]> = {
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

export function roadLanes(roadClass: RoadClass, dirt = false): HTMLElement {
  const alley = roadClass === RoadClass.Alley ? ' alley' : '';
  return h(
    'span',
    { class: `lanes${alley}${dirt ? ' dirt' : ''}`, 'aria-hidden': 'true' },
    ...LANES[roadClass].map((strip) => h('i', { class: strip })),
  );
}
