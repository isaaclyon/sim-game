// Live grade readout for road previews on hilly maps (ADR 0100). Display only.

export type LiftFn = (x: number, y: number) => number | null;

/** Minimum peak grade (fraction) worth showing on the cursor sign. */
const SHOW_GRADE = 0.015;

/** Summarises the steepest grade along `[x, y, join]` road preview stops, e.g. `↗ 6% grade`.
 * Empty on flat maps or nearly level roads. */
export function gradeText(stops: Float32Array, lift?: LiftFn): string {
  if (!lift || stops.length < 6) return '';
  const firstH = lift(stops[0], stops[1]);
  if (firstH === null) return '';
  let maxGrade = 0;
  let totalDist = 0;
  let prevX = stops[0];
  let prevY = stops[1];
  let prevH = firstH;
  for (let i = 3; i < stops.length; i += 3) {
    const x = stops[i];
    const y = stops[i + 1];
    const d = Math.hypot(x - prevX, y - prevY);
    if (d < 0.5) continue;
    const h = lift(x, y) ?? prevH;
    const grade = Math.abs(h - prevH) / d;
    if (grade > maxGrade) maxGrade = grade;
    totalDist += d;
    prevX = x;
    prevY = y;
    prevH = h;
  }
  if (totalDist < 1 || maxGrade < SHOW_GRADE) return '';
  const pct = Math.round(maxGrade * 100);
  if (pct < 1) return '';
  const net = prevH - firstH;
  const arrow = net >= 1 ? '↗ ' : net <= -1 ? '↘ ' : '↕ ';
  return `${arrow}${pct}% grade`;
}

/** Steepest grade across `[ax, ay, a_join, bx, by, b_join]` preset segments. */
export function presetGradeText(roads: Float32Array, lift?: LiftFn): string {
  if (!lift || roads.length < 6) return '';
  const probe = lift(roads[0], roads[1]);
  if (probe === null) return '';
  let maxGrade = 0;
  for (let i = 0; i + 5 < roads.length; i += 6) {
    const d = Math.hypot(roads[i + 3] - roads[i], roads[i + 4] - roads[i + 1]);
    if (d < 0.5) continue;
    const h0 = lift(roads[i], roads[i + 1]) ?? 0;
    const h1 = lift(roads[i + 3], roads[i + 4]) ?? 0;
    const dh = Math.abs(h1 - h0);
    if (dh / d > maxGrade) maxGrade = dh / d;
  }
  const pct = Math.round(maxGrade * 100);
  return maxGrade >= SHOW_GRADE && pct >= 1 ? `max ${pct}% grade` : '';
}

/** Maps a road tool mode and click count to its help stage. */
export function stageOf(
  mode:
    | 'straight'
    | 'curve'
    | 'continuous'
    | 'parallel'
    | 'culdesac'
    | 'crescent'
    | 'grid'
    | 'upgrade'
    | 'bulldoze',
  clicks: number,
  needsControl: boolean,
) {
  if (mode === 'parallel') return 'parallel' as const;
  if (mode === 'culdesac') return clicks ? ('culdesacEnd' as const) : ('culdesacStart' as const);
  if (mode === 'crescent') return clicks ? ('crescentEnd' as const) : ('crescentStart' as const);
  if (mode === 'grid') return (['gridStart', 'edge', 'area'] as const)[clicks];
  if (!clicks) return 'start' as const;
  return needsControl && clicks === 1 ? ('control' as const) : ('end' as const);
}
