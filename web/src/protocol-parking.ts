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
/** `[ax, ay, bx, by, road, side, stalls, used, pressure]` per straight piece of kerb. */
export const CURB_STRIDE = 9;
/** `[x, y, heading, seed]` per car parked at a kerb. */
export const CURB_CAR_STRIDE = 4;

export type ParkingCommand =
  | { type: 'placeGarage'; kind: GarageKind; x: number; y: number }
  | { type: 'previewGarage'; kind: GarageKind; x: number; y: number; revision: number };

export type ParkingMessage =
  | {
      type: 'parking';
      garages: Float32Array;
      curbs: Float32Array;
      curbCars: Float32Array;
      lots: Float32Array;
      policy: ParkingPolicy;
      stats: ParkingStats;
    }
  | {
      type: 'garagePreview';
      kind: GarageKind;
      points: Float32Array;
      ok: boolean;
      affordable: boolean;
      revision: number;
    };
