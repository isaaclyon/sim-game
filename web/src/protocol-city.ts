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
