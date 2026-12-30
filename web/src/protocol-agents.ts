// Who is on the roads, in the `frame` agents snapshot. Re-exported from `protocol.ts`.

/** Floats per agent in the `frame` agents snapshot. */
export const AGENT_STRIDE = 5;
/** The `kind` field of an agent snapshot entry (ADR 0026, 0053, 0069, 0070); a child walker is drawn
 * smaller (ADR 0055), and trucks carry goods (ADR 0106). */
export const AgentKind = {
  Car: 0,
  Walker: 1,
  FireTruck: 2,
  Child: 3,
  Bus: 4,
  Cyclist: 5,
  Truck: 6,
} as const;
export type AgentKind = (typeof AgentKind)[keyof typeof AgentKind];
