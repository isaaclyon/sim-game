// Scene colours from the low-poly art pass (issue #27). Albedo hex values; the light does the rest.
// Building colours live in `building-kit/style.ts`.

export const SKY = 0xd9e4e6;
/** The sky above the horizon colour; triples are day, twilight and night. */
export const SKY_LOOK = {
  dusk: 0xefbd98,
  zenith: [0x5f9fd0, 0x6f7fb0, 0x050a18],
  cloudLit: [0xffffff, 0xffd3ac, 0x2c3a58],
  cloudShade: [0xb9cbd8, 0xa78796, 0x141d34],
  sun: 0xfff6dc,
  glow: 0xff9a52,
  moon: 0xe9eef5,
} satisfies Record<string, number | [number, number, number]>;
export const LIGHT = {
  sky: 0xdce8ee,
  groundBounce: 0xa39878,
  hemisphere: 1.35,
  sun: 0xfff3de,
  sunIntensity: 2.1,
  /** Toward the sun in scene-local (sim x, height, sim y): high afternoon light. */
  sunFrom: [-0.38, 0.74, 0.55] as const,
};

export const GROUND = {
  grass: 0xa9bc86,
  grassLight: 0xb7c792,
  grassDark: 0x98af7b,
  meadow: 0xc3c48a,
  dirt: 0xc8ae84,
  woodsFloor: 0x8fa674,
  fieldWheat: 0xd9c37e,
  fieldCrop: 0xa8be72,
  fieldPlough: 0xb89d80,
};

export const WATER = {
  deep: 0x5e97b8,
  mid: 0x71a8c4,
  shallow: 0x8cbdcf,
  surf: 0xd5e8ea,
  shore: 0xe0d3a8,
  bank: 0xb8ae8c,
};

/** Where a stream goes into a culvert. */
export const STONE = { wall: 0xb4ada0, pipe: 0x3f4a4d };

/** Bridges: timber in a village, stone and steel in a town (ADR 0059, 0074). */
export const BRIDGES = {
  village: { deck: 0x8a7050, beam: 0x6f573c, pier: 0x7d6446, rail: 0x9a7d58, pillar: 0x7d6446 },
  town: { deck: 0xa8a69f, beam: 0x7f868c, pier: 0xb9b2a3, rail: 0x5f7f86, pillar: 0xc9c1b0 },
};

export const TREES = {
  canopy: [0x6f9b58, 0x81a862, 0x5c8752],
  conifer: 0x4e7a58,
  street: 0x7aa25c,
  trunk: 0x7b5d45,
  /** Crowns in gardens and in public spaces. The seasons tell them by these, so nothing else has them. */
  garden: [0x6b9054, 0x7e9b5e, 0x527c51, 0x74a05a],
  /** Pointed ones in gardens, green all year. */
  evergreen: [0x5e8549, 0x6f8c52, 0x467047],
  park: [0x467f4a, 0x93bd51, 0x63a260, 0x478b70],
};

/** Indexed by `RoadClass`: street, main road, alley, tree-lined street, one-way street,
 * the same turned round, pedestrian street, street with bike lanes and road with bus lanes. */
export const ROADS = [
  0x8c8f95, 0x73777e, 0xaba597, 0x8c8f95, 0x8c8f95, 0x8c8f95, 0xc9ab8d, 0x8c8f95, 0x73777e,
  0x73777e,
];
export const SIDEWALK = 0xdad5ca;
/** A village's roads (ADR 0059), indexed like `ROADS`: packed earth, and trodden grass verges
 * where a town has sidewalks. */
export const DIRT_ROADS = [
  0xa08766, 0x947b5b, 0xb39f80, 0xa08766, 0xa08766, 0xa08766, 0xa08766, 0xa08766, 0x947b5b,
  // The road from outside was there first, and is paved (ADR 0104).
  0x73777e,
];
export const VERGE = 0xb7ad84;
/** Lane paint: centre lines and road edge lines, slightly weathered; and the pale
 * stone set into a pedestrian street; and the surfaces of bike and bus lanes. */
export const MARKINGS = {
  centre: 0xe2b443,
  edge: 0xebe8df,
  paving: 0xe4d8c3,
  bike: 0x5f9e86,
  bus: 0xa8685a,
  /** What stands between lanes: a planted bed, and the concrete of a median. */
  bed: 0x7f9a5b,
  island: 0xc9c5ba,
  platform: 0xd9c79a,
};

/** Car tint by speed ratio: stuck → slow → free. */
export const TRAFFIC = { stuck: 0xe5383b, slow: 0xf2c14e, free: 0x38b26b };

/**
 * Zone overlay colours by `Zone` value, translucent over the ground; low density light,
 * high density dark.
 */
export const ZONE_OVERLAY = [
  null,
  0x7be08f,
  0x2fae4b,
  0x7fb0ff,
  0x2f6ae0,
  0xf6c35a,
  0xe08a1e,
  // Placed schools, never painted.
  null,
  null,
  // Flats over shops: between homes' green and shops' blue.
  0x22b8b0,
  // Offices: a dark purple, the hue farthest from the others for colour-blind players too.
  0x8e44ad,
  // Townhouses: the middle green between houses and apartments.
  0x58b84a,
  // Placed public spaces, never painted.
  null,
  // Homes as dense as the place asks for (ADR 0109).
  0x36a853,
  // Two to four homes in one, and small apartments: buildings only.
  null,
  null,
  // Shops and industry of any size (ADR 0110), between their small and large kinds.
  0x4a86ee,
  0xeb9f3a,
  // The same homes and shops where both may share a building (ADR 0111): each leans to the other.
  0x12b3a0,
  0x22a4cf,
];
/** What homes a place carries (ADR 0109): houses, two to four homes, rows and walk-ups, apartments. */
export const DENSITY = [0xf1e9c9, 0xf3b35c, 0xd9632f, 0x8c2450];
/** How busy a place is (ADR 0112). */
export const BUSTLE = { quiet: 0xe9eddc, some: 0x58b3c4, busy: 0x1d3c8f };
export const ZONE_OVERLAY_ALPHA = 0.38;

/**
 * Pollution views (ADR 0037): each kind ramps from clear to its colour; land value ramps from
 * low (red) through clean land with nothing nearby (yellow) to high (green). Haze and stain tint the plain view, faintly, where it is dirty.
 */
export const POLLUTION = {
  air: 0x7b4fc0,
  ground: 0x7a4718,
  noise: 0xe0407a,
  landLow: 0xd9483b,
  landMid: 0xe3c04f,
  landHigh: 0x3fae5a,
  haze: 0x9a9488,
  stain: 0x5e4a30,
  /** Happiness view (ADR 0058): miserable to happy. */
  moodLow: 0xc0392b,
  moodHigh: 0x2e9fd0,
};
export const POLLUTION_ALPHA = 0.75;

/** Services view (ADR 0057): lots with every service, one missing, or more missing. */
export const SERVICES = { served: 0x3fae5a, short: 0xf2a541, without: 0xd9483b };

/** The tax map (ADR 0060): least to most per adult or job, and buildings nobody pays in. */
export const TAXES = { low: 0xd9483b, mid: 0xe3c04f, high: 0x3fae5a, none: 0x8d9299 };

/** The schools view (ADR 0055): roads inside a school's area. Lots reuse `SERVICES`. */
export const SCHOOL_VIEW = { road: 0x4f8fe0 };

/** Chimney smoke: pale grey puffs, slightly see-through. */
export const SMOKE = { puff: 0xeceae4, glow: 0x5a5854, opacity: 0.55 };
