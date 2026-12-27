// Protocol messages for parking supply, garages, requirements and data overlay (ADR 0097).

export const GarageKind = {
  SurfaceLot: 0,
  Garage: 1,
} as const;
export type GarageKind = (typeof GarageKind)[keyof typeof GarageKind];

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
export const CURB_STRIDE = 10;

export type ParkingCommand =
  | { type: 'placeGarage'; kind: GarageKind; x: number; y: number }
  | { type: 'previewGarage'; kind: GarageKind; x: number; y: number; revision: number }
  | { type: 'setParkingPolicy'; policy: ParkingPolicy };

export type ParkingMessage =
  | {
      type: 'parking';
      garages: Float32Array;
      curbs: Float32Array;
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
