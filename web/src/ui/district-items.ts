// The district tools (ADR 0099). They start from the council board, where districts get their rules;
// the build menu gives them a strip and lets / find them.
import type { Category } from './catalog';

export const DISTRICTS: Category = {
  id: 'districts',
  label: 'Council',
  tip: 'Parts of town with rules of their own',
  icon: { kind: 'icon', name: 'district' },
  home: 'council',
  items: [
    {
      id: 'district',
      group: 'Districts',
      label: 'Draw a district',
      tip: 'A part of town the council can make rules for, such as calm streets.\nDrag over blocks to make one, or from inside one to add to it.',
      picture: { kind: 'icon', name: 'district' },
      tool: { kind: 'district', mode: 'add' },
    },
    {
      id: 'district-erase',
      group: 'Districts',
      label: 'Take blocks out',
      tip: 'Takes blocks out of their district. One without blocks is gone.',
      picture: { kind: 'icon', name: 'district-erase' },
      tool: { kind: 'district', mode: 'erase' },
    },
  ],
};
