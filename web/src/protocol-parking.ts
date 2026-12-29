// Protocol messages for parking supply, garages, requirements and data overlay (ADR 0097).

export const GarageKind = {
  SurfaceLot: 0,
  Garage: 1,
} as const;
export type GarageKind = (typeof GarageKind)[keyof typeof GarageKind];

/** What the council has decided (ADR 0098): stalls per ten homes or jobs, and dollars to park. */
export interface ParkingPolicy {
  res: number;
  com: number;
  off: number;
  ind: number;
  curbFee: number;
  garageFee: number;
}

export interface ParkingStats {
  curbStalls: number;
  curbUsed: number;
  offStalls: number;
  offUsed: number;
  garageStalls: number;
  garageUsed: number;
  cruising: number;
  feeIncome: number;
}

export const GARAGE_STRIDE = 8;
export const CURB_STRIDE = 6;
export const LOT_HEADER = 9;
export const CURB_CAR_STRIDE = 4;

/** Layout appears on reset and when changed. An absent section keeps the previous one;
 * an empty array clears it. Occupancy is indexed by stable IDs, not packed record order. */
export interface ParkingSnapshot {
  /** [kind, x, y, half, frontX, frontY, stalls, garageId] per public site. */
  garages?: Float32Array;
  /** [ax, ay, bx, by, laneId, stalls] per piece of kerb, already at the parking strip. */
  curbs?: Float32Array;
  /** [stalls, buildingId, zone, frontX, frontY, normalX, normalY, width, n, x0, y0, …]. */
  lots?: Float32Array;
  /** Cars at the kerb: [x, y, heading, paintSeed] per model, once even on curves. */
  curbCars: Float32Array;
  garageUse: Uint16Array;
  lotUse: Uint16Array;
  /** By lane (two per road); cruising pressure is by road. */
  curbUse: Uint16Array;
  pressure: Float32Array;
}

export type ParkingCommand =
  | { type: 'placeGarage'; kind: GarageKind; x: number; y: number }
  | { type: 'previewGarage'; kind: GarageKind; x: number; y: number; revision: number };

export type ParkingMessage =
  | (ParkingSnapshot & {
      type: 'parking';
      policy: ParkingPolicy;
      stats: ParkingStats;
    })
  | {
      type: 'garagePreview';
      kind: GarageKind;
      points: Float32Array;
      ok: boolean;
      affordable: boolean;
      revision: number;
    };
