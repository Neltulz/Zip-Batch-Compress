import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import type { SessionSnapshot } from "../src/lib/session-recovery.ts";

// Frontend modules use bundler resolution. Resolve their relative TypeScript
// imports for Node's existing strip-types test runner, without changing app code.
const sourceRoot = new URL("../src/", import.meta.url).href;
const hooks = registerHooks({
  resolve(specifier, context, nextResolve) {
    if (context.parentURL?.startsWith(sourceRoot) && specifier.startsWith(".") && !/\.[a-z]+$/i.test(specifier)) {
      return nextResolve(`${specifier}.ts`, context);
    }
    return nextResolve(specifier, context);
  },
});
const {
  SESSION_CURRENT_KEY, SESSION_RECOVERY_KEY, SESSION_RECOVERY_ARCHIVE_KEY, SESSION_RAW_BACKUPS_KEY,
  appendSessionRecovery, appendUsableSessionRecovery, applySessionSafely,
  captureSessionSnapshot, createEmptySessionSnapshot, encodeSessionDialogChoice, findSessionDialogChoice, inspectStartupSession, listSessionRecoveries,
  listUsableSessionRecoveries, preserveRawSessionBackup, saveCurrentSession, SessionRecoveryError,
} = await import("../src/lib/session-recovery.ts");
hooks.deregister();

function memoryStorage(): Storage {
  const values = new Map<string, string>();
  return {
    get length() { return values.size; },
    clear() { values.clear(); },
    getItem(key) { return values.get(key) ?? null; },
    key(index) { return [...values.keys()][index] ?? null; },
    removeItem(key) { values.delete(key); },
    setItem(key, value) { values.set(key, value); },
  };
}

function snapshot(path: string, capturedAt: string): SessionSnapshot {
  const storage = memoryStorage();
  storage.setItem("drop-paths:v1", JSON.stringify([path]));
  return { ...captureSessionSnapshot(storage), capturedAt };
}

test("dialog selection follows workspace identity when journal recency reorders recovery choices", () => {
  const storage = memoryStorage();
  const archived = snapshot("C:\\fixtures\\archived.txt", "2026-12-12T12:00:00Z");
  const active = snapshot("C:\\fixtures\\active é.txt", "2026-12-11T12:00:00Z");
  appendSessionRecovery(storage, archived);
  saveCurrentSession(storage, active);
  const before = listUsableSessionRecoveries(storage).snapshots;
  assert.deepEqual(before, [archived, active]);
  const chosenArchive = encodeSessionDialogChoice(before[0]);
  const chosenActive = encodeSessionDialogChoice(before[1]);

  // CompressorView's HMR teardown refreshes the active journal timestamp.
  saveCurrentSession(storage, { ...active, capturedAt: "2026-12-13T12:00:00Z" });
  const after = listUsableSessionRecoveries(storage).snapshots;
  assert.equal(findSessionDialogChoice(after, chosenArchive), 1);
  assert.equal(findSessionDialogChoice(after, chosenActive), 0);
  applySessionSafely(storage, after[findSessionDialogChoice(after, chosenArchive)!]);
  assert.equal(storage.getItem("drop-paths:v1"), archived.values["drop-paths:v1"]);
});

test("stale, malformed, legacy index and ambiguous dialog choices require a new selection", () => {
  const first = snapshot("C:\\fixtures\\first.txt", "2026-12-12T12:00:00Z");
  const second = snapshot("C:\\fixtures\\second.txt", "2026-12-13T12:00:00Z");
  const saved = encodeSessionDialogChoice(first);
  assert.equal(findSessionDialogChoice([second], saved), null);
  assert.equal(findSessionDialogChoice([first, first], saved), null);
  for (const malformed of ["{", "null", '"0"', "0", "[]", '{"version":2,"fingerprint":"' + "0".repeat(32) + '"}',
    JSON.stringify({ ...JSON.parse(saved), extra: true }), JSON.stringify({ version: 1, fingerprint: "invalid" })]) {
    assert.equal(findSessionDialogChoice([first, second], malformed), null);
  }
});

test("dialog identities include every workspace field and remain compact for large sessions", () => {
  const storage = memoryStorage();
  storage.setItem("drop-paths:v1", JSON.stringify(Array.from({ length: 5000 }, (_, index) => `C:\\fixtures\\é-${index}.txt`)));
  const large = captureSessionSnapshot(storage);
  const encoded = encodeSessionDialogChoice(large);
  assert.ok(encoded.length < 100);
  assert.equal(findSessionDialogChoice([large], encoded), 0);
  storage.setItem("group-collapsed:v1", JSON.stringify(["collapsed-group"]));
  assert.equal(findSessionDialogChoice([captureSessionSnapshot(storage)], encoded), null);
});

test("restore defaults to the just-used journal before older archived sessions", () => {
  const storage = memoryStorage();
  const old = snapshot("C:\\fixtures\\older.txt", "2026-12-10T12:00:00Z");
  const latest = snapshot("\\\\server\\share\\latest é.txt", "2026-12-13T12:00:00Z");
  appendSessionRecovery(storage, old);
  saveCurrentSession(storage, latest);
  const archiveBefore = storage.getItem(SESSION_RECOVERY_ARCHIVE_KEY);

  const available = listUsableSessionRecoveries(storage);
  assert.equal(available.warning, false);
  assert.deepEqual(available.snapshots, [latest, old]);
  applySessionSafely(storage, available.snapshots[0]);
  assert.equal(storage.getItem("drop-paths:v1"), latest.values["drop-paths:v1"]);
  assert.equal(storage.getItem(SESSION_RECOVERY_ARCHIVE_KEY), archiveBefore);
});

test("using a previously archived workspace again updates its ordering without deleting history", () => {
  const storage = memoryStorage();
  const first = snapshot("C:\\fixtures\\first.txt", "2026-12-10T12:00:00Z");
  const second = snapshot("C:\\fixtures\\second.txt", "2026-12-11T12:00:00Z");
  const usedAgain = { ...first, capturedAt: "2026-12-13T12:00:00Z" };
  appendSessionRecovery(storage, first);
  appendSessionRecovery(storage, second);
  appendSessionRecovery(storage, usedAgain);
  appendSessionRecovery(storage, first); // A stale journal must not undo recency.
  appendSessionRecovery(storage, usedAgain); // An identical save adds no record.

  assert.deepEqual(listSessionRecoveries(storage), [usedAgain, second]);
  const archive = JSON.parse(storage.getItem(SESSION_RECOVERY_ARCHIVE_KEY)!);
  assert.deepEqual(archive.snapshots, [first, second, usedAgain]);
});

test("a newer duplicate journal supplies the label timestamp and leaves one choice", () => {
  const storage = memoryStorage();
  const old = snapshot("C:\\fixtures\\same.txt", "2026-12-10T12:00:00Z");
  const latest = { ...old, capturedAt: "2026-12-13T12:00:00Z" };
  storage.setItem(SESSION_RECOVERY_KEY, JSON.stringify(old));
  appendSessionRecovery(storage, old);
  saveCurrentSession(storage, latest);
  assert.deepEqual(listUsableSessionRecoveries(storage).snapshots, [latest]);
});

test("an empty current workspace does not hide the last nonempty saved session", () => {
  const storage = memoryStorage();
  const latest = snapshot("C:\\fixtures\\previous.txt", "2026-12-13T12:00:00Z");
  appendSessionRecovery(storage, latest);
  saveCurrentSession(storage, createEmptySessionSnapshot());
  assert.deepEqual(listUsableSessionRecoveries(storage), { snapshots: [latest], warning: false });
});

test("damaged journal data is retained while valid saved sessions remain selectable", () => {
  const storage = memoryStorage();
  const latest = snapshot("C:\\fixtures\\valid.txt", "2026-12-13T12:00:00Z");
  appendSessionRecovery(storage, latest);
  storage.setItem(SESSION_CURRENT_KEY, "{ damaged journal");
  assert.deepEqual(listUsableSessionRecoveries(storage), { snapshots: [latest], warning: true });
  assert.equal(storage.getItem(SESSION_CURRENT_KEY), "{ damaged journal");
});

test("a damaged archived session does not hide usable siblings or alter stored data", () => {
  const storage = memoryStorage();
  const older = snapshot("C:\\fixtures\\older.txt", "2026-12-10T12:00:00Z");
  const latest = snapshot("C:\\fixtures\\latest.txt", "2026-12-13T12:00:00Z");
  const saved = JSON.stringify({ version: 1, snapshots: [older, { ...latest, version: 2 }, latest] });
  storage.setItem(SESSION_RECOVERY_ARCHIVE_KEY, saved);

  assert.deepEqual(listUsableSessionRecoveries(storage), { snapshots: [latest, older], warning: true });
  assert.equal(storage.getItem(SESSION_RECOVERY_ARCHIVE_KEY), saved);
  // A preservation write must not normalize away the unsupported member.
  assert.throws(() => appendSessionRecovery(storage, latest));
  assert.equal(appendUsableSessionRecovery(storage, latest), true);
  assert.equal(storage.getItem(SESSION_RECOVERY_ARCHIVE_KEY), saved);
});

test("a damaged emergency member leaves usable emergency sessions selectable", () => {
  const storage = memoryStorage();
  const latest = snapshot("C:\\fixtures\\emergency.txt", "2026-12-13T12:00:00Z");
  const key = "session-recovery-emergency:v1";
  const saved = JSON.stringify({ version: 1, snapshots: [null, latest] });
  storage.setItem(key, saved);

  assert.deepEqual(listUsableSessionRecoveries(storage), { snapshots: [latest], warning: true });
  assert.equal(storage.getItem(key), saved);
});

test("an unsupported recovery container is retained without interpreting its members", () => {
  const storage = memoryStorage();
  const latest = snapshot("C:\\fixtures\\future.txt", "2026-12-13T12:00:00Z");
  const saved = JSON.stringify({ version: 2, snapshots: [latest] });
  storage.setItem(SESSION_RECOVERY_ARCHIVE_KEY, saved);

  assert.deepEqual(listUsableSessionRecoveries(storage), { snapshots: [], warning: true });
  assert.equal(storage.getItem(SESSION_RECOVERY_ARCHIVE_KEY), saved);
});

test("emergency recovery also refreshes recency while preserving a damaged archive", () => {
  const storage = memoryStorage();
  storage.setItem(SESSION_RECOVERY_ARCHIVE_KEY, "{ damaged archive");
  const first = snapshot("C:\\fixtures\\first.txt", "2026-12-10T12:00:00Z");
  const second = snapshot("C:\\fixtures\\second.txt", "2026-12-11T12:00:00Z");
  const usedAgain = { ...first, capturedAt: "2026-12-13T12:00:00Z" };
  for (const item of [first, second, usedAgain, first]) assert.equal(appendUsableSessionRecovery(storage, item), true);
  assert.deepEqual(listUsableSessionRecoveries(storage), { snapshots: [usedAgain, second], warning: true });
  assert.equal(storage.getItem(SESSION_RECOVERY_ARCHIVE_KEY), "{ damaged archive");
});

test("choosing an older session restores its exact files and queue rather than the default", () => {
  const storage = memoryStorage();
  const queue = JSON.stringify([{ id: "old-job", path: "C:\\fixtures\\queued.txt", settings: {
    compression: "Normal", parallel: 1, originalAction: "Keep originals", conflictAction: "Rename new", relatedFiles: false,
  } }]);
  storage.setItem("compression-queue:v1", queue);
  const older = { ...captureSessionSnapshot(storage), capturedAt: "2026-12-10T12:00:00Z" };
  appendSessionRecovery(storage, older);
  const latest = snapshot("C:\\fixtures\\newest.txt", "2026-12-13T12:00:00Z");
  saveCurrentSession(storage, latest);

  const choices = listUsableSessionRecoveries(storage).snapshots;
  assert.deepEqual(choices, [latest, older]);
  applySessionSafely(storage, choices[1]);
  assert.equal(storage.getItem("compression-queue:v1"), queue);
  assert.equal(storage.getItem("drop-paths:v1"), null);
  assert.deepEqual(JSON.parse(storage.getItem(SESSION_CURRENT_KEY)!), older);
});

test("unreadable workspace or journal offers recovery even without a usable saved session", () => {
  for (const key of ["compression-queue:v1", "drop-paths:v1", SESSION_CURRENT_KEY]) {
    const storage = memoryStorage();
    storage.setItem(key, "{ unreadable saved data \u00e9");
    const before = storage.getItem(key);
    // Reinspection after hot reload must leave the same recovery prompt available.
    for (let reload = 0; reload < 2; reload++) {
      const inspected = inspectStartupSession(storage);
      assert.equal(inspected.requiresChoice, true);
      assert.equal(inspected.snapshots.length, 0);
      assert.equal(storage.getItem(key), before);
    }
  }
  assert.equal(inspectStartupSession(memoryStorage()).requiresChoice, false);
});

test("start fresh can recover unreadable queue data while preserving its exact raw text", () => {
  const storage = memoryStorage();
  const malformed = "  { broken queue\r\n\u00e9 \ud83d\udce6";
  const journal = "{ broken journal";
  storage.setItem("compression-queue:v1", malformed);
  storage.setItem(SESSION_CURRENT_KEY, journal);
  preserveRawSessionBackup(storage);
  applySessionSafely(storage, createEmptySessionSnapshot());
  assert.equal(storage.getItem("compression-queue:v1"), null);
  const backup = JSON.parse(storage.getItem(SESSION_RAW_BACKUPS_KEY)!);
  assert.equal(backup.backups[0].values["compression-queue:v1"], malformed);
  assert.equal(backup.backups[0].journal, journal);
  assert.equal(inspectStartupSession(storage).requiresChoice, false);
});

test("an active hot reload resumes a readable workspace but still gates damaged workspace or journal data", () => {
  const storage = memoryStorage();
  const current = snapshot("C:\\fixtures\\active.txt", "2026-12-13T12:00:00Z");
  applySessionSafely(storage, current);
  assert.equal(inspectStartupSession(storage, true).requiresChoice, false);
  assert.equal(inspectStartupSession(storage).requiresChoice, true);
  for (const key of ["compression-queue:v1", SESSION_CURRENT_KEY]) {
    const before = storage.getItem(key);
    storage.setItem(key, "{ damaged during active session");
    assert.equal(inspectStartupSession(storage, true).requiresChoice, true);
    assert.equal(storage.getItem(key), "{ damaged during active session");
    if (before === null) storage.removeItem(key); else storage.setItem(key, before);
  }
});

test("workspace storage read failures keep recovery required even for active hot reloads", () => {
  const storage = memoryStorage();
  storage.setItem("compression-queue:v1", "{ unreadable payload");
  const unreadable: Storage = { ...storage, getItem(key) {
    if (key === "compression-queue:v1") throw new Error("storage unavailable");
    return storage.getItem(key);
  } };
  const inspected = inspectStartupSession(unreadable, true);
  assert.equal(inspected.requiresChoice, true);
  assert.ok(inspected.problems.includes("current workspace"));
  assert.equal(storage.getItem("compression-queue:v1"), "{ unreadable payload");
});

test("failed raw backup preserves unreadable data and leaves recovery available", () => {
  const storage = memoryStorage();
  storage.setItem("compression-queue:v1", "{ broken queue");
  const denied: Storage = { ...storage, setItem(key, value) {
    if (key === SESSION_RAW_BACKUPS_KEY) throw new Error("quota exceeded");
    storage.setItem(key, value);
  } };
  assert.throws(() => {
    preserveRawSessionBackup(denied);
    applySessionSafely(denied, createEmptySessionSnapshot());
  }, /Could not preserve the raw session data/);
  assert.equal(storage.getItem("compression-queue:v1"), "{ broken queue");
  assert.equal(storage.getItem(SESSION_CURRENT_KEY), null);
  assert.equal(inspectStartupSession(storage).requiresChoice, true);
});

test("failed fresh session write rolls back exact unreadable queue and journal text", () => {
  const storage = memoryStorage();
  storage.setItem("compression-queue:v1", "{ broken queue");
  storage.setItem(SESSION_CURRENT_KEY, "{ broken journal");
  preserveRawSessionBackup(storage);
  let rejectJournal = true;
  const unreliable: Storage = { ...storage, setItem(key, value) {
    if (key === SESSION_CURRENT_KEY && rejectJournal) { rejectJournal = false; throw new Error("write failed"); }
    storage.setItem(key, value);
  } };
  assert.throws(() => applySessionSafely(unreliable, createEmptySessionSnapshot()), /rolled back/);
  assert.equal(storage.getItem("compression-queue:v1"), "{ broken queue");
  assert.equal(storage.getItem(SESSION_CURRENT_KEY), "{ broken journal");
  assert.ok(storage.getItem(SESSION_RAW_BACKUPS_KEY));
  assert.equal(inspectStartupSession(storage).requiresChoice, true);
});

test("partial rollback reports uncertainty even when the remaining mixed records validate", () => {
  const storage = memoryStorage();
  const previous = snapshot("C:\\fixtures\\previous.txt", "2026-12-12T12:00:00Z");
  const target = snapshot("C:\\fixtures\\target.txt", "2026-12-13T12:00:00Z");
  applySessionSafely(storage, previous);
  preserveRawSessionBackup(storage);
  let rejectedJournal = false;
  const unreliable: Storage = { ...storage, setItem(key, value) {
    if (key === SESSION_CURRENT_KEY && !rejectedJournal) { rejectedJournal = true; throw new Error("journal write failed"); }
    if (key === "drop-paths:v1" && rejectedJournal) throw new Error("rollback write failed");
    storage.setItem(key, value);
  } };
  assert.throws(() => applySessionSafely(unreliable, target), (error) => error instanceof SessionRecoveryError && error.rollbackFailed);
  assert.equal(storage.getItem("drop-paths:v1"), target.values["drop-paths:v1"]);
  assert.equal(storage.getItem(SESSION_CURRENT_KEY), JSON.stringify(previous));
  // Clearing the active marker is necessary: individually valid mixed records
  // would otherwise resume automatically. The preserved original stays intact.
  assert.equal(inspectStartupSession(storage, true).requiresChoice, false);
  assert.equal(inspectStartupSession(storage, false).requiresChoice, true);
  const backup = JSON.parse(storage.getItem(SESSION_RAW_BACKUPS_KEY)!);
  assert.equal(backup.backups[0].values["drop-paths:v1"], previous.values["drop-paths:v1"]);
});
