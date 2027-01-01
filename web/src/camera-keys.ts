/** [right, forward, turn left] per key; speeds and easing live in `KeyCamera`. */
export const CAMERA_KEYS: Record<string, [number, number, number]> = {
  w: [0, 1, 0],
  a: [-1, 0, 0],
  s: [0, -1, 0],
  d: [1, 0, 0],
  q: [0, 0, 1],
  e: [0, 0, -1],
};
