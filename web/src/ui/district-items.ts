// The build menu's district tools (ADR 0099), on the zones board: both are about whole blocks.
import type { Item } from './catalog';

export const DISTRICT_ITEMS: Item[] = [
  {
    id: 'district',
    group: 'Districts',
    label: 'District',
    tip: 'A part of town the council can make rules for, such as calm streets.\nDrag over blocks to make one, or from inside one to add to it.',
    picture: { kind: 'icon', name: 'district' },
    tool: { kind: 'district', mode: 'add' },
  },
  {
    id: 'district-erase',
    group: 'Districts',
    label: 'Take out',
    tip: 'Takes blocks out of their district. One without blocks is gone.',
    picture: { kind: 'icon', name: 'eraser' },
    tool: { kind: 'district', mode: 'erase' },
  },
];
