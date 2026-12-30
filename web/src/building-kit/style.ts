// The kit's look as data. Each era supplies a `Style` (ADR 0059); the grammar in `kit.ts`
// stays the same. Colours are albedo hex values from the art-pass design.

export interface Style {
  /** Low-density homes: pitched roofs, chimneys, a front door. */
  resLow: {
    walls: number[];
    roofs: number[];
    pitch: [number, number];
    /** Timber and dark cladding on modern homes. */
    modern: number[];
    /** Mansard and other steep slate roofs. */
    slate: number;
  };
  resHigh: {
    walls: number[];
    roof: number;
    parapet: number;
    brick: number[];
    /** Planted roof terraces. */
    garden: number;
    /** Rooftop water tanks. */
    tank: number;
  };
  /** Row houses: fronts by kind, plain brick on the backs and sides. */
  townhouse: {
    brown: number[];
    brick: number[];
    cream: number[];
    rear: number[];
    roofs: number[];
    /** Hoods, sills and stoops on brick fronts. */
    stone: number;
    cornices: number[];
    pale: number[];
    doors: number[];
    iron: number;
    pot: number;
  };
  comLow: { walls: number[]; roof: number; canopy: number; chrome: number };
  comHigh: { walls: number[]; roof: number; stone: number[]; copper: number };
  /** Industrial roofs are indexed by the sim's stable roof choice (0–3). */
  industry: {
    walls: number[];
    roofs: number[];
    door: number;
    stack: number;
    /** Sheet-metal sheds. */
    metal: number[];
    brick: number[];
    /** Silos, tanks and storage domes. */
    silo: number[];
    /** Roller doors on small business units. */
    doors: number[];
    /** Pipework, walkways and tower frames. */
    steel: number;
  };
  /** Cold maps (ADR 0102): white render below, dark timber above, stone and shingle. */
  alpine: {
    render: number[];
    timber: number[];
    /** Charred and stained boards on newer homes. */
    dark: number[];
    stone: number[];
    roofs: number[];
    beam: number;
    /** Balcony rails and the boards along the eaves. */
    rail: number;
    shutters: number[];
    flowers: number;
    /** Painted fronts of houses in a row. */
    painted: number[];
  };
  /** Hot, arid maps (ADR 0102): earth walls, limewash, clay tile and pale shade. */
  desert: {
    adobe: number[];
    stucco: number[];
    tiles: number[];
    /** Flat roofs behind a parapet. */
    roof: number;
    beam: number;
    doors: number[];
    /** Slabs and screens of newer homes, and their weathered steel. */
    concrete: number;
    rust: number;
  };
  awnings: number[];
  shopGlass: number;
  glass: number;
  rooftop: number;
  chimney: number;
  door: number;
  /** The band along the ground and the door steps. */
  plinth: number;
  /** Window and door surrounds: light on darker walls, dark on light ones. */
  trim: { light: number; dark: number };
}

export const PRESENT_DAY: Style = {
  resLow: {
    walls: [0xf2e9d8, 0xeadcc4, 0xf4f1ea, 0xdce2d3, 0xe9d3c3],
    roofs: [0xb8684f, 0x8c5a47, 0x6d6f7b],
    pitch: [30, 38],
    modern: [0x5a524b, 0x8a6b4f, 0xf0efe9, 0x4f5a5e],
    slate: 0x5d626b,
  },
  resHigh: {
    walls: [0xe3d2bc, 0xc99a7c, 0xd9d6cf],
    roof: 0xcfc6b6,
    parapet: 0xb9ae9c,
    brick: [0xa65f4a, 0x8f5444, 0xb7765a],
    garden: 0x7f9a62,
    tank: 0x9a7b5c,
  },
  townhouse: {
    brown: [0x8a5f49, 0x7d5442, 0x966c54, 0x85604f],
    brick: [0xa65f4a, 0x9a4f3f, 0xb7765a],
    cream: [0xe0d0b2, 0xd6c4a4, 0xe8dcc4],
    rear: [0xa9775f, 0x9c6b57, 0xb58a70],
    roofs: [0x8f8a84, 0x9b958c, 0x837f7b],
    stone: 0xd9c9ae,
    cornices: [0x5a4236, 0x4a5148, 0x6b4a3a, 0x3f4448],
    pale: [0xcdbd9f, 0xb9ab92, 0x8f8672],
    doors: [0x3d2b22, 0x23453c, 0x6b2a26, 0x26344a, 0x1f1f21],
    iron: 0x33373a,
    pot: 0xb8684f,
  },
  comLow: {
    walls: [0xeee4d0, 0xd9bfa7, 0xe0d1b3, 0xc7d0b9],
    roof: 0x929a9e,
    canopy: 0xeceae4,
    chrome: 0xc4cbd0,
  },
  comHigh: {
    walls: [0xc9d3db, 0xb7c2cc, 0xdadcd8],
    roof: 0x8f9ba8,
    stone: [0xe2d6bf, 0xd4c3a6, 0xcfc9bd],
    copper: 0x6f9e8c,
  },
  industry: {
    walls: [0xd8cdb4, 0xc9c3b5, 0xb8bfb4],
    roofs: [0x8b9398, 0x7e8b7a, 0xa08a6e, 0x6f7683],
    door: 0x6e747a,
    stack: 0xa39c92,
    metal: [0xb9c1c4, 0x8fa3a8, 0x9aa58f, 0xc7c0ae],
    brick: [0x9c5a45, 0x8a5040],
    silo: [0xd5d7d2, 0xbfc3bd, 0xa9aea8],
    doors: [0x3f6d8c, 0xb08a3e, 0x6f7f4a, 0x9b4a3c],
    steel: 0x6c7279,
  },
  alpine: {
    render: [0xf4f0e8, 0xefe6d4, 0xe6ddcb],
    timber: [0xa26e48, 0x8c5a3a, 0xb48255, 0x785440],
    dark: [0x4a4541, 0x6a5347, 0x56606b],
    stone: [0xa8a49c, 0xb3a999, 0x96928c],
    roofs: [0x5b4a40, 0x6a6560, 0x4d5258, 0x74503f],
    beam: 0x49342a,
    rail: 0x6e4a34,
    shutters: [0x3f6b4a, 0x9b3a32, 0x3f5f7a, 0x74482e],
    flowers: 0xcf4a40,
    painted: [0xe8c98a, 0xd99a7a, 0xa9c0a8, 0xb9cbd8, 0xe6b8a0, 0xefe3c4],
  },
  desert: {
    adobe: [0xc99a6c, 0xb98357, 0xd4ac7e, 0xbf8a68],
    stucco: [0xf3ebdc, 0xeed9b4, 0xe6bd8a, 0xf6efe6],
    tiles: [0xb9603f, 0xa9553a, 0xc4734c],
    roof: 0xc7ae8c,
    beam: 0x6b4a32,
    doors: [0x2f8f96, 0x2f6f9a, 0x9b4a32, 0x5b3d2a],
    concrete: 0xe0d6c6,
    rust: 0x9a5a3a,
  },
  awnings: [0x3f7f8e, 0x8e4f66, 0x3c557a, 0x6f8f6a],
  shopGlass: 0x55697b,
  glass: 0x62768a,
  rooftop: 0xc9ced2,
  chimney: 0x8e7f73,
  door: 0x7a5f4e,
  plinth: 0x8c877f,
  trim: { light: 0xf7f4ee, dark: 0x4d4a47 },
};

/** Village buildings (ADR 0059): limewash and fieldstone under thatch, old tile and slate,
 * with dark timber doors and no chrome. */
export const VILLAGE: Style = {
  ...PRESENT_DAY,
  resLow: {
    walls: [0xf1ead9, 0xe6d9bd, 0xd8cdb8, 0xc9b79a, 0xeee2c8],
    roofs: [0xa8935f, 0x8f7a4e, 0x9b5f45],
    pitch: [42, 50],
    modern: [0x6b5a48, 0x8a6b4f, 0xe9e1cf, 0x5d5348],
    slate: 0x5a5d63,
  },
  comLow: {
    walls: [0xe9dcc2, 0xd2b893, 0xc9b79a, 0xb8a58a],
    roof: 0x7c6b55,
    canopy: 0xd9cdb4,
    chrome: 0x6b5a48,
  },
  industry: {
    ...PRESENT_DAY.industry,
    walls: [0xc9b79a, 0xb8a58a, 0xa89b86],
    roofs: [0x7c6b55, 0x8f7a4e, 0x9b5f45, 0x5a5d63],
    door: 0x5b4636,
    metal: [0x8a7d6a, 0x7c6b55, 0x9a8b72, 0xa89b86],
    doors: [0x5b4636, 0x6b5a48, 0x4f5a3e, 0x7a4a36],
  },
  alpine: {
    ...PRESENT_DAY.alpine,
    render: [0xeae1ce, 0xdfd3bb, 0xd3c7b0],
    timber: [0x8a6648, 0x775439, 0x9a7a5a, 0x84735f],
    roofs: [0x6f6253, 0x7d705f, 0x5a5d63, 0x63503f],
    shutters: [0x4c6347, 0x84453a, 0x4a5f6e, 0x64452f],
  },
  desert: {
    ...PRESENT_DAY.desert,
    adobe: [0xbf9066, 0xad7a52, 0xc9a075, 0xa97d5c],
    stucco: [0xeadfc9, 0xdfc79f, 0xd6b084, 0xefe6d6],
    doors: [0x3f7f83, 0x3f667f, 0x84452f, 0x5b4636],
  },
  awnings: [0x7a5a3c, 0x5d6b4a, 0x8a4f3c, 0x6b5a48],
  shopGlass: 0x4d5a63,
  glass: 0x56636d,
  chimney: 0x8a7d70,
  door: 0x5b4636,
  plinth: 0x8d8475,
  trim: { light: 0xefe7d6, dark: 0x3f3a35 },
};
