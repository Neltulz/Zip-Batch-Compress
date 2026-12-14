/** Runtime results come only from the native engine, never from saved queue data. */
export type RunState = "running" | "cancelling" | "cleaning" | "completed" | "failed" | "cancelled";
export type ItemRunState = "pending" | "hashing" | "compressing" | "verifying" | "publishing" | "verified" | "cleaning" | "completed" | "kept" | "failed" | "cancelled" | "skipped" | "cleanup-failed";
export interface CleanupOutcome {
  path: string;
  state: "recycled" | "retained" | "failed" | "recovery-needed";
  message: string;
  recoveryId?: string;
}
export interface ItemRunResult {
  id: string;
  path: string;
  state: ItemRunState;
  progress: number | null;
  message: string;
  archivePath?: string;
  originalBytes?: number;
  archiveBytes?: number;
  /** Set only after native verification/publication succeeds. */
  archiveReused?: boolean;
  /** Native per-file results; directory shells are never counted as files. */
  cleanupOutcomes?: CleanupOutcome[];
}
export interface RunSnapshot {
  runId: string;
  /** Process-local ordering; wall-clock timestamps can repeat or move backwards. */
  runSequence: number;
  revision: number;
  state: RunState;
  items: ItemRunResult[];
  logs: string[];
  startedAt: string;
  finishedAt?: string;
  parallel: number;
  cleanupAvailable: boolean;
  cleanupCount: number;
}
export interface QueueRunScope { id: string; path: string }

/** Cleanup belongs to this entire native batch, not whichever rows remain visible. */
export function queueMatchesRun(run: RunSnapshot | null, queue: readonly QueueRunScope[]): boolean {
  if (!run || queue.length !== run.items.length || queue.length === 0) return false;
  const paths = new Map(queue.map((item) => [item.id, item.path]));
  return paths.size === queue.length && new Set(run.items.map((item) => item.id)).size === run.items.length && run.items.every((item) => paths.get(item.id) === item.path);
}
export function runIsBusy(run: RunSnapshot | null): boolean {
  return run !== null && ["running", "cancelling", "cleaning"].includes(run.state);
}
export type QueueStatusState = "Ready" | "Compressing" | "Cancelling" | "Cleaning" | "Failed" | "Partial cleanup" | "Cleanup incomplete" | "Cancelled" | "Finished";

/** Saved queue edits must not relabel the scope of the native run's results. */
export function queueRunStatus(run: RunSnapshot | null, queuedCount: number) {
  const labels: Record<RunState, QueueStatusState> = {
    running: "Compressing", cancelling: "Cancelling", cleaning: "Cleaning",
    failed: "Failed", cancelled: "Cancelled", completed: "Finished",
  };
  const cleanup = cleanupCounts(run);
  const cleanupIssues = cleanup.retained + cleanup.cleanupFailed + cleanup.recoveryNeeded > 0 || run?.items.some((item) => item.state === "cleanup-failed") === true;
  const cleanupSucceeded = cleanup.recycled > 0 || run?.items.some((item) => item.state === "completed") === true;
  const partial = !runIsBusy(run) && cleanupIssues && cleanupSucceeded;
  const incomplete = run?.state === "completed" && cleanupIssues;
  const state: QueueStatusState = partial ? "Partial cleanup" : incomplete ? "Cleanup incomplete" : run ? labels[run.state] : "Ready";
  return {
    state,
    previousRun: run !== null && !runIsBusy(run),
    total: queuedCount,
    runTotal: run?.items.length ?? 0,
  };
}

/** A worker can fail after cleanup has already moved earlier originals. */
export function runOutcomeNotice(run: RunSnapshot | null): string {
  if (!run || runIsBusy(run)) return "";
  if (run.state === "failed" || run.state === "cancelled" || run.items.some((item) => item.state === "cleanup-failed")) {
    return "Review each original-file outcome and the log before starting again.";
  }
  return "";
}
export function newerRun(current: RunSnapshot | null, incoming: RunSnapshot): boolean {
  if (!current) return true;
  return current.runId === incoming.runId ? incoming.revision >= current.revision : incoming.runSequence > current.runSequence;
}
export function runCounts(run: RunSnapshot | null) {
  const items = run?.items ?? [];
  const successful = new Set<ItemRunState>(["completed", "kept", "verified"]);
  const terminal = new Set<ItemRunState>([...successful, "failed", "cancelled", "skipped", "cleanup-failed"]);
  return {
    completed: items.filter((item) => successful.has(item.state)).length,
    created: items.filter((item) => item.archiveReused === false).length,
    reused: items.filter((item) => item.archiveReused === true).length,
    failed: items.filter((item) => item.state === "failed" || item.state === "cleanup-failed").length,
    active: items.filter((item) => !terminal.has(item.state) && item.state !== "pending").length,
    progress: items.length ? Math.floor(items.reduce((sum, item) => sum + (terminal.has(item.state) ? 100 : item.progress ?? 0), 0) / items.length) : 0,
  };
}
export function cleanupCounts(run: RunSnapshot | null) {
  const outcomes = run?.items.flatMap((item) => item.cleanupOutcomes ?? []) ?? [];
  return {
    recycled: outcomes.filter((outcome) => outcome.state === "recycled").length,
    retained: outcomes.filter((outcome) => outcome.state === "retained").length,
    cleanupFailed: outcomes.filter((outcome) => outcome.state === "failed").length,
    recoveryNeeded: outcomes.filter((outcome) => outcome.state === "recovery-needed").length,
  };
}
export function elapsedRun(run: RunSnapshot | null, now: number): string {
  if (!run) return "";
  const end = run.finishedAt ? Date.parse(run.finishedAt) : now;
  const seconds = Math.max(0, Math.floor((end - Date.parse(run.startedAt)) / 1000));
  if (!Number.isFinite(seconds)) return "";
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}
