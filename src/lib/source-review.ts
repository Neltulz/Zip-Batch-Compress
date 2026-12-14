/** A read-only comparison against an in-memory verified source manifest.
 * It never grants cleanup authority or guarantees that sources cannot change. */
export interface SourceChange {
  path: string;
  kind: "added" | "missing" | "changed" | "uncertain";
  detail: string;
}
export interface SourceItemReview {
  id: string;
  path: string;
  archivePath: string;
  verifiedEntries: number;
  inspectedEntries: number;
  unchangedFiles: number;
  complete: boolean;
  changes: SourceChange[];
}
export interface SourceReview {
  runId: string;
  inspectedAt: string;
  items: SourceItemReview[];
}
