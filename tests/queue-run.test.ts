import assert from "node:assert/strict";
import { test } from "node:test";
import { cleanupCounts, elapsedRun, newerRun, queueMatchesRun, queueRunStatus, runCounts, runIsBusy, runOutcomeNotice, type RunSnapshot } from "../src/lib/queue-run.ts";

function snapshot(overrides: Partial<RunSnapshot> = {}): RunSnapshot {
  return { runId: "native-run", runSequence: 2, revision: 3, state: "running", items: [], logs: [], startedAt: "2026-12-13T15:00:00Z", parallel: 2, cleanupAvailable: false, cleanupCount: 0, ...overrides };
}
test("native revisions reject an older snapshot racing with an event", () => {
  const current = snapshot();
  assert.equal(newerRun(current, snapshot({ revision: 2 })), false);
  assert.equal(newerRun(current, snapshot({ revision: 4 })), true);
  assert.equal(newerRun(current, snapshot({ runId: "old", runSequence: 1, startedAt: "2026-12-13T14:00:00Z", revision: 999 })), false);
  assert.equal(newerRun(current, snapshot({ runId: "new", runSequence: 3, startedAt: "2026-12-13T15:00:01Z", revision: 1 })), true);
});
test("run ordering survives same-second starts, stale events, and wall-clock rollback", () => {
  const current = snapshot({ state: "completed", revision: 100 });
  const next = snapshot({ runId: "next", runSequence: 3, revision: 0 });
  assert.equal(newerRun(current, next), true);
  assert.equal(newerRun(next, current), false);
  assert.equal(newerRun(current, { ...next, startedAt: "2026-12-13T14:00:00Z" }), true);
  assert.equal(newerRun(current, snapshot({ runId: "unknown", runSequence: 1, startedAt: "2026-12-13T16:00:00Z" })), false);
});
test("cancellation and cleanup keep the workspace locked until native completion", () => {
  for (const state of ["running", "cancelling", "cleaning"] as const) assert.equal(runIsBusy(snapshot({ state })), true);
  for (const state of ["completed", "failed", "cancelled"] as const) assert.equal(runIsBusy(snapshot({ state })), false);
  assert.equal(runIsBusy(null), false);
});
test("status keeps the last native batch separate from a cleared or replaced queue", () => {
  const run = snapshot({ state: "completed", items: [
    { id: "one", path: "a", state: "kept", progress: 100, message: "verified" },
    { id: "two", path: "b", state: "kept", progress: 100, message: "verified" },
  ] });
  assert.deepEqual(queueRunStatus(null, 3), { state: "Ready", previousRun: false, total: 3, runTotal: 0 });
  for (const total of [0, 1, 5]) {
    assert.deepEqual(queueRunStatus(run, total), { state: "Finished", previousRun: true, total, runTotal: 2 });
  }
  for (const [state, label] of [["running", "Compressing"], ["cancelling", "Cancelling"], ["cleaning", "Cleaning"], ["failed", "Failed"], ["cancelled", "Cancelled"]] as const) {
    assert.deepEqual(queueRunStatus({ ...run, state }, 2), {
      state: label, previousRun: state === "failed" || state === "cancelled", total: 2, runTotal: 2,
    });
  }
});
test("progress distinguishes active work and verification failures", () => {
  const run = snapshot({ items: [
    { id: "1", path: "a", state: "verified", progress: null, message: "verified" },
    { id: "2", path: "b", state: "verifying", progress: 50, message: "checking" },
    { id: "3", path: "c", state: "failed", progress: null, message: "mismatch" },
    { id: "4", path: "d", state: "pending", progress: null, message: "waiting" },
  ] });
  assert.deepEqual(runCounts(run), { completed: 1, created: 0, reused: 0, failed: 1, active: 1, progress: 62 });
  assert.deepEqual(runCounts(null), { completed: 0, created: 0, reused: 0, failed: 0, active: 0, progress: 0 });
});
test("archive outcomes use verified native results and survive original cleanup failures", () => {
  const run = snapshot({ items: [
    { id: "new", path: "a", state: "kept", progress: 100, message: "kept", archiveReused: false },
    { id: "reuse", path: "b", state: "cleanup-failed", progress: 100, message: "move failed", archiveReused: true },
    { id: "unknown", path: "c", state: "verified", progress: 100, message: "verified" },
    { id: "skip", path: "d", state: "skipped", progress: null, message: "exists" },
  ] });
  assert.equal(runCounts(run).created, 1);
  assert.equal(runCounts(run).reused, 1);
});
test("terminal cleanup failures request outcome review without claiming every original was retained", () => {
  const partialCleanup = snapshot({ state: "failed", items: [
    { id: "moved", path: "a", state: "completed", progress: 100, message: "Moved original to subfolder", archiveReused: false },
    { id: "interrupted", path: "b", state: "cleanup-failed", progress: null, message: "Original location uncertain", archiveReused: false },
  ] });
  for (const state of ["failed", "completed"] as const) {
    const notice = runOutcomeNotice({ ...partialCleanup, state });
    assert.match(notice, /each original-file outcome.*log/);
    assert.doesNotMatch(notice, /retained/i);
  }
  assert.match(runOutcomeNotice(snapshot({ state: "cancelled" })), /log/);
  assert.equal(runOutcomeNotice(snapshot({ state: "cleaning", items: partialCleanup.items })), "");
  assert.equal(runOutcomeNotice(snapshot({ state: "completed" })), "");
  assert.equal(runOutcomeNotice(null), "");
});
test("elapsed time freezes at native completion and tolerates invalid dates", () => {
  const now = Date.parse("2026-12-13T15:05:00Z");
  assert.equal(elapsedRun(snapshot({ finishedAt: "2026-12-13T15:01:03Z" }), now), "1:03");
  assert.equal(elapsedRun(snapshot(), now), "5:00");
  assert.equal(elapsedRun(snapshot({ startedAt: "invalid" }), now), "");
});
test("cleanup scope must contain every native batch item with the same identity and full path", () => {
  const items = [
    { id: "1", path: "C:\\fixtures\\a.txt", state: "kept" as const, progress: 100, message: "verified" },
    { id: "2", path: "C:\\fixtures\\b.txt", state: "kept" as const, progress: 100, message: "verified" },
  ];
  const run = snapshot({ state: "completed", items, cleanupAvailable: true, cleanupCount: 2 });
  assert.equal(queueMatchesRun(run, items), true);
  assert.equal(queueMatchesRun(run, [...items].reverse()), true);
  assert.equal(queueMatchesRun(run, items.slice(0, 1)), false);
  assert.equal(queueMatchesRun(run, [items[0], { ...items[1], id: "restored-id" }]), false);
  assert.equal(queueMatchesRun(run, [items[0], { ...items[1], path: "C:\\other\\b.txt" }]), false);
  assert.equal(queueMatchesRun(run, [items[0], items[0]]), false);
  assert.equal(queueMatchesRun(null, items), false);
  assert.equal(queueMatchesRun(snapshot(), []), false);
});

test("partial file cleanup reports native outcomes without relabeling archive success", () => {
  const run = snapshot({ state: "failed", items: [{
    id: "folder", path: "C:\\fixture", state: "cleanup-failed", progress: 100, message: "Some originals retained", archiveReused: false,
    cleanupOutcomes: [
      { path: "C:\\fixture\\a", state: "recycled", message: "Recycled" },
      { path: "C:\\fixture\\b", state: "retained", message: "Changed" },
      { path: "C:\\fixture\\c", state: "failed", message: "Capture failed" },
      { path: "C:\\fixture\\d", state: "recovery-needed", message: "Inspect staging", recoveryId: "record" },
    ],
  }] });
  assert.deepEqual(cleanupCounts(run), { recycled: 1, retained: 1, cleanupFailed: 1, recoveryNeeded: 1 });
  assert.equal(queueRunStatus(run, 1).state, "Partial cleanup");
  assert.equal(queueRunStatus({ ...run, state: "cleaning" }, 1).state, "Cleaning");
  assert.equal(runCounts(run).created, 1);
  assert.equal(runCounts(run).completed, 0);
  assert.deepEqual(cleanupCounts(null), { recycled: 0, retained: 0, cleanupFailed: 0, recoveryNeeded: 0 });
});

test("a completed batch with no successful cleanup does not claim Finished", () => {
  for (const outcome of ["retained", "failed", "recovery-needed"] as const) {
    const run = snapshot({ state: "completed", items: [{
      id: "one", path: "C:\\fixture\\one", state: "cleanup-failed", progress: 100, message: "Cleanup needs review", archiveReused: false,
      cleanupOutcomes: [{ path: "C:\\fixture\\one", state: outcome, message: "Review this file" }],
    }] });
    assert.equal(queueRunStatus(run, 1).state, "Cleanup incomplete");
    assert.equal(queueRunStatus({ ...run, state: "cleaning" }, 1).state, "Cleaning");
    assert.equal(queueRunStatus({ ...run, state: "failed" }, 1).state, "Failed");
    assert.equal(runCounts(run).created, 1);
    assert.match(runOutcomeNotice(run), /each original-file outcome/);
  }
});

test("mixed move outcomes label partial cleanup even without recycle counters", () => {
  const run = snapshot({ state: "completed", items: [
    { id: "moved", path: "C:\\fixture\\a", state: "completed", progress: 100, message: "Moved original" },
    { id: "retained", path: "C:\\fixture\\b", state: "cleanup-failed", progress: 100, message: "Move failed" },
  ] });
  assert.equal(queueRunStatus(run, 2).state, "Partial cleanup");
  assert.equal(queueRunStatus({ ...run, state: "failed" }, 2).state, "Partial cleanup");
  assert.equal(queueRunStatus({ ...run, items: run.items.slice(1) }, 1).state, "Cleanup incomplete");
});
