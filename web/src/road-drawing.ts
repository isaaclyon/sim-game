/** A ground position: x and z in world space, sim x and y. */
export type Ground = { x: number; z: number };
export interface Drawing {
  /** Ground metres one screen pixel spans at the point; 0 off the ground. */
  metresPerPixel(clientX: number, clientY: number): number;
  /** Shows or hides topographic contour lines on hilly ground. */
  setContours?(on: boolean): void;
  /** Height in metres above the plain on hilly maps, or null on flat maps. */
  liftAt?(x: number, y: number): number | null;
  setPreview(
    stops: Float32Array | null,
    a: Ground | null,
    b: Ground | null,
    cls?: number,
    reclass?: Float32Array,
    bridges?: Float32Array,
  ): void;
  setGuides(lines: Float32Array | null): void;
  setAngles(marks: Float32Array | null): void;
  setBulldozePreview(segment: Float32Array): void;
  setUpgradePreview(segment: Float32Array, ok: boolean, cls: number): void;
  setCutOff(cutOff?: Float32Array, clearance?: Float32Array, refused?: boolean): void;
  setGridPreview(
    roads: Float32Array,
    dropped: Float32Array,
    edge: Float32Array,
    ok: boolean,
    cls: number,
  ): void;
}
