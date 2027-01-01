/** Persistence metadata only. A commit acknowledges the captured revision, not later edits. */
export interface CityStatus {
  type: 'cityStatus';
  ready: boolean;
  busy: boolean;
  dirty: boolean;
  savedAt: number | null;
  error: string | null;
  /** `exportCity` gives the file of the saved town, which this version cannot open. */
  refusedFile: boolean;
}

/** What the town wants built, in people (ADR 0025). */
export interface Demand {
  residential: number;
  commercial: number;
  industrial: number;
  /** 0 in a village, which has no offices (ADR 0075). */
  offices: number;
  /** The part of `residential` only houses answer (ADR 0109). */
  houses: number;
}
