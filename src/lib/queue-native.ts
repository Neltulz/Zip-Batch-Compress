import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { QueueItem } from "../queue-storage";
import type { QueueRunScope, RunSnapshot } from "./queue-run";
import type { SourceReview } from "./source-review";

export const getQueueRun = () => invoke<RunSnapshot | null>("get_queue_run");
export const startQueue = (items: QueueItem[], parallel: number) => invoke<RunSnapshot>("start_queue", { items, parallel, cleanupConfirmed: true });
export const stopQueue = () => invoke<RunSnapshot>("stop_queue");
export const cleanupOriginals = (runId: string, action: "recycle" | "delete", scope: QueueRunScope[]) => invoke<RunSnapshot>("cleanup_originals", { runId, action, scope, confirmed: true });
export const reviewOriginals = (runId: string, scope: QueueRunScope[]) => invoke<SourceReview>("review_originals", { runId, scope });
export const invalidateQueueRun = () => invoke<void>("invalidate_queue_run");

/** Register before reading the snapshot; the consumer compares native revisions. */
export function observeQueueRun(onRun: (run: RunSnapshot | null) => void, onError: (error: unknown) => void): () => void {
  let disposed = false;
  let unlisten: (() => void) | undefined;
  let reading = false;
  const read = async () => {
    if (disposed || reading) return;
    reading = true;
    try { const run = await getQueueRun(); if (!disposed) onRun(run); }
    catch (error) { if (!disposed) onError(error); }
    finally { reading = false; }
  };
  // A snapshot poll also recovers from missed events or an interrupted listener.
  const timer = setInterval(() => { void read(); }, 2500);
  void listen<RunSnapshot>("queue-run", (event) => { if (!disposed) onRun(event.payload); })
    .then(async (dispose) => {
      if (disposed) { dispose(); return; }
      unlisten = dispose;
      await read();
    }).catch((error: unknown) => { if (!disposed) { onError(error); void read(); } });
  return () => { disposed = true; clearInterval(timer); unlisten?.(); };
}
