// Small line icons for the signs, cards and buttons, drawn in the text colour (24 × 24 view box).
// Constant markup only; text never goes through here.

const PATHS = {
  home: '<path d="M4 11.5 12 5l8 6.5M6.5 10v9h11v-9M10 19v-5h4v5"/>',
  work: '<rect x="3.5" y="7.5" width="17" height="11.5" rx="2"/><path d="M9 7.5V5.5h6v2M3.5 12.5h17"/>',
  shop: '<path d="M5.5 8h13l-1 11.5h-11zM9 8V6.5a3 3 0 0 1 6 0V8"/>',
  hill: '<path d="M3 18.5 9.5 7l4 7 2-3 5.500 7.500z"/>',
  tree: '<path d="M12 20v-7M12 15.5l3-2.5"/><circle cx="12" cy="8.5" r="5"/>',
  river:
    '<path d="M3 8c3-2.500 6 2.500 9 0s6-2.500 9 0M3 13c3-2.500 6 2.500 9 0s6-2.500 9 0M3 18c3-2.500 6 2.500 9 0s6-2.500 9 0"/>',
  bike: '<circle cx="6" cy="16" r="3.8"/><circle cx="18" cy="16" r="3.8"/><path d="m6 16 3.5-7h6L18 16M9.5 9l3 7H6M12.5 16l3-7M8 9h3M15.5 9l-.7-2.5H17"/>',
  walk: '<circle cx="13" cy="4.5" r="1.8"/><path d="m9 21 2.5-6.5 3 3V21M8 11l3-3.5 3 1 2 3 2.5 1M11.5 14.5 12 8"/>',
  car: '<path d="M4 16.5V12l2-5h12l2 5v4.5zM4 12h16"/><circle cx="7.5" cy="16.5" r="1.8"/><circle cx="16.5" cy="16.5" r="1.8"/>',
  truck:
    '<path d="M3 16.500V6.500h11v10zM14 10h3.500l3.500 3.500v3h-7"/><circle cx="7.500" cy="17" r="1.800"/><circle cx="17" cy="17" r="1.800"/>',
  bus: '<rect x="3.5" y="5.500" width="17" height="11.5" rx="2"/><path d="M3.500 11.500h17M9.2 5.500v6M14.8 5.500v6"/><circle cx="8" cy="17.500" r="1.700"/><circle cx="16" cy="17.500" r="1.700"/>',
  calm: '<circle cx="12" cy="12" r="9"/><text x="12" y="15.8" text-anchor="middle" font-size="10" font-weight="800" fill="currentColor" stroke="none">30</text>',
  parking: '<path d="M8.500 20V4.500h5a4.700 4.700 0 0 1 0 9.400h-5"/>',
  clock: '<circle cx="12" cy="12" r="8"/><path d="M12 7.5V12l3 2"/>',
  leave: '<path d="M14 4.5H6v15h8M10 12h10M17 9l3 3-3 3"/>',
  building: '<path d="M5 20V5.5h9V20M14 9.5h5V20M3.5 20h17M8 9h3M8 12.5h3M8 16h3"/>',
  layers: '<path d="m12 4.5 8 4-8 4-8-4zM4 12.5l8 4 8-4M4 16.5l8 4 8-4"/>',
  people:
    '<circle cx="9" cy="8" r="3"/><path d="M3.5 19.5c0-3.2 2.5-5.5 5.5-5.5s5.5 2.3 5.5 5.5"/><circle cx="17" cy="9" r="2.3"/><path d="M16 13.8c2.4.3 4.4 2.3 4.4 5"/>',
  open: '<circle cx="12" cy="12" r="8"/><path d="M8.5 12h7"/>',
  mood: '<circle cx="12" cy="12" r="8"/><path d="M8.5 14.5a4 4 0 0 0 7 0M9.5 10v.5M14.5 10v.5"/>',
  money:
    '<circle cx="12" cy="12" r="8"/><path d="M14.5 9.3c-.5-.8-1.4-1.3-2.5-1.3-1.5 0-2.6.8-2.6 2s1 1.7 2.6 2 2.7.8 2.7 2-1.2 2-2.7 2c-1.2 0-2.2-.5-2.7-1.400M12 6.500v11"/>',
  air: '<path d="M3 9h11a3 3 0 1 0-3-3M3 13h15a3 3 0 1 1-3 3M3 17h7a2.5 2.5 0 1 1-2.5 2.5"/>',
  noise: '<path d="M4 9.500v5h4l5 4v-13l-5 4zM16.5 9a4 4 0 0 1 0 6M19 6.500a8 8 0 0 1 0 11"/>',
  ground:
    '<path d="M3 11c3-2 6 2 9 0s6-2 9 0M3 16c3-2 6 2 9 0s6-2 9 0M7 6h.01M12 5h.01M17 6h.01"/>',
  school:
    '<path d="M2.5 9.5 12 5l9.5 4.500L12 14zM6.5 11.500V17c3 2.3 8 2.3 11 0v-5.500M21.5 9.500V15"/>',
  bolt: '<path class="fill" d="M13.5 2 4.5 13.500h6.200L9.8 22l9.2-12h-6.300z"/>',
  drop: '<path class="fill" d="M12 2.500C9 7 6 10.4 6 14a6 6 0 0 0 12 0c0-3.6-3-7-6-11.500z"/>',
  flame:
    '<path class="fill" d="M12 2c.6 3.4-1.4 5.2-3.1 7.100C7.2 11 6 12.9 6 15.3 6 19 8.7 22 12 22s6-3 6-6.700c0-2.6-1.3-4.6-2.6-6-.2 1.6-.9 2.8-2 3.5.4-3.6-.4-7.6-1.4-10.800z"/>',
  checks:
    '<path d="m4 6 1.5 1.500L8 5M4 12l1.5 1.500L8 11M4 18l1.5 1.500L8 17M12 6h8M12 12h8M12 18h8"/>',
  person: '<circle cx="12" cy="8" r="3.8"/><path d="M4.5 21c0-4.2 3.3-7 7.5-7s7.5 2.8 7.5 7"/>',
  arrow: '<path d="M12 20V5M6 11l6-6 6 6"/>',
  next: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  straight: '<path d="M5 19 19 5"/>',
  curve: '<path d="M4 19C5 10 11 5 20 5"/>',
  winding: '<path d="M3 17c4 0 4-9 9-9s5 8 9 8"/>',
  parallel: '<path d="M4 16C5 9 10 5 17 5M7 20c1-5.5 5-9 11-9"/>',
  culdesac: '<path d="M12 21v-8.5"/><circle cx="12" cy="8.5" r="4"/>',
  crescent: '<path d="M3 18h18M6 18C6 9 18 9 18 18"/>',
  grid: '<path d="M4 4h16v16H4zM4 12h16M12 4v16"/>',
  block: '<rect class="fill" x="5" y="5" width="14" height="14" rx="1"/>',
  blockSide: '<path class="fill" d="M5 13h14v6H5z"/><path d="M5 13V5h14v8M9.7 5v8M14.3 5v8"/>',
  lot: '<path class="fill" d="M9.7 13h4.6v6H9.7z"/><path d="M5 5h14v14H5zM5 13h14M9.7 5v14M14.3 5v14"/>',
  area: '<path stroke-dasharray="3 2.5" d="M4 6h16v12H4z"/>',
  upgrade: '<path d="m6 12 6-6 6 6M6 19l6-6 6 6"/>',
  magnet:
    '<path d="M5.5 4.500h4.500v7.500a2 2 0 0 0 4 0V4.500h4.500V12a6.500 6.500 0 0 1-13 0zM5.500 8.500H10M14 8.500h4.500"/>',
  lock: '<rect class="fill" x="5" y="10.5" width="14" height="10" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
  close: '<path d="M6 6l12 12M18 6 6 18"/>',
  warning: '<path d="M12 4 21 19.5H3zM12 10v4.5M12 17v.5"/>',
  crane: '<path d="M8 20.5V4M5 20.5h6M3.500 7H20M8 4l9 3M17 7v6M15.500 13h3v3h-3z"/>',
  dice: '<rect x="4.5" y="4.5" width="15" height="15" rx="3"/><path class="fill" d="M8 7.5h1.5V9H8zM14.5 7.5H16V9h-1.500zM11.250 11.250h1.500v1.500h-1.500zM8 15h1.500v1.500H8zM14.500 15H16v1.500h-1.500z"/>',
  undo: '<path d="M9 5 4.5 9.5 9 14M4.5 9.5H14a5.5 5.5 0 0 1 0 11h-3"/>',
  redo: '<path d="m15 5 4.5 4.5L15 14m4.5-4.5H10a5.5 5.5 0 0 0 0 11h3"/>',
} as const;

export type IconName = keyof typeof PATHS;

/** The icon's SVG markup, hidden from screen readers: the line's text says it all. */
export function iconSvg(name: IconName): string {
  return `<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">${PATHS[name]}</svg>`;
}
