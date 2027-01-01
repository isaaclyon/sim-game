// The zone brushes' options and what the build strip says while zoning (ADR 0083).
import { Zone, ZonePick, type ZonePreview } from '../protocol.ts';
import type { Option } from './catalog';

const pick = (
  id: string,
  icon: Option['icon'],
  label: string,
  tip: string,
  what: ZonePick,
): Option => ({ id, icon, label, tip, key: 'K', action: { kind: 'zonePick', pick: what } });

export const ZONE_PICKS: Option[] = [
  pick('zone-block', 'block', 'Whole blocks', 'Click or drag over blocks.', ZonePick.Block),
  pick(
    'zone-side',
    'blockSide',
    'Street side',
    'The row of lots along one street, so a block can be part shops, part homes.',
    ZonePick.Side,
  ),
  pick('zone-lot', 'lot', 'Single lots', 'Click or drag over lots.', ZonePick.Lot),
  pick(
    'zone-area',
    'area',
    'Free rectangle',
    'Drag over any land, also where no streets enclose it yet.',
    ZonePick.Area,
  ),
];

const HELP: Record<ZonePick, string> = {
  [ZonePick.Block]: 'whole blocks: click one, or drag over several',
  [ZonePick.Side]: 'street sides: click beside a street, or drag along it',
  [ZonePick.Lot]: 'single lots: click one, or drag over several',
  [ZonePick.Area]: 'a rectangle: drag from corner to corner',
};

/** How to use the zone brushes. */
export function zoneHelp(zone: Zone, by: ZonePick) {
  const does = zone === Zone.None ? 'Unzones' : zone === Zone.HomesMixed ? 'Adds to' : 'Zones';
  return `${does} ${HELP[by]}. K switches, Esc drops a drag.`;
}

/** Buildings in a `[height, n, x0, y0, …]` list. */
export function countBuildings(list: Float32Array = new Float32Array()) {
  let n = 0;
  for (let i = 0; i < list.length; i += 2 + 2 * list[i + 1]) n++;
  return n;
}
const buildings = (n: number) => (n === 1 ? '1 building' : `${n} buildings`);
export const emptying = (n: number) => `${buildings(n)} will empty and close.`;

/** Why a release zoned nothing, or a drag picks up nothing more; empty if neither. */
export function zoneRefusal(demolished: number, full: boolean) {
  if (demolished)
    return `Not zoned: it would now demolish ${buildings(demolished)}. Zone it again to go ahead.`;
  return full ? 'This drag is as long as it can be. Release to zone it.' : '';
}

/** What a click or release would do beyond colouring the highlighted ground. */
export function zoneNews(preview: ZonePreview | null, zone: Zone, by: ZonePick) {
  if (!preview) return '';
  if (by !== ZonePick.Area) {
    if (!preview.outlines.length) return 'Streets must enclose the land first.';
    if (!preview.changes.length)
      return zone === Zone.None
        ? 'Nothing zoned here.'
        : zone === Zone.HomesMixed
          ? 'Nothing to change: this goes over homes or shops of any size.'
          : 'Already zoned.';
  }
  const [emptied, lost] = [countBuildings(preview.closing), countBuildings(preview.gone)];
  const news = [];
  if (preview.roads.length)
    news.push(`Cuts a way into the middle${lost ? `, demolishing ${buildings(lost)}` : ''}.`);
  if (emptied) news.push(emptying(emptied));
  return news.join(' ');
}
