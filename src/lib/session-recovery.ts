import { loadPaths } from "../path-storage";
import { loadQueue } from "../queue-storage";
import { loadGroups } from "./group-storage";
import { loadSelections } from "./selection-storage";
import { loadCollapsedGroups } from "./group-expansion-storage";

export const SESSION_RECOVERY_KEY = "session-recovery:v1";
export const SESSION_RECOVERY_ARCHIVE_KEY = "session-recovery-archive:v1";
export const SESSION_CURRENT_KEY = "session-current:v1";
export const SESSION_RAW_BACKUPS_KEY = "session-raw-backups:v1";
const EMERGENCY_RECOVERY_KEY = "session-recovery-emergency:v1";
/** Application preferences and temporary dialogs are not part of a workspace. */
export const SESSION_STORAGE_KEYS = Object.freeze([
  "drop-paths:v1",
  "compression-queue:v1",
  "item-groups:v1",
  "panel-selections:v1",
  "group-collapsed:v1",
] as const);

type SessionStorageKey = typeof SESSION_STORAGE_KEYS[number];
type SessionValues = Readonly<Record<SessionStorageKey, string | null>>;

interface RawSessionBackup {
  readonly capturedAt: string;
  readonly values: SessionValues;
  readonly journal: string | null;
}

export interface SessionSnapshot {
  readonly version: 1;
  readonly capturedAt: string;
  /** Exact stored JSON retains optional fields and avoids loader normalization. */
  readonly values: SessionValues;
}

export type RecoveryPreservation = "keep-existing" | "replace-existing";

export class SessionRecoveryError extends Error {
  /** A failed rollback means the workspace must not be assumed to be restored. */
  readonly rollbackFailed: boolean;

  constructor(message: string, rollbackFailed = false) {
    super(message);
    this.name = "SessionRecoveryError";
    this.rollbackFailed = rollbackFailed;
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : "Storage is unavailable.";
}

function readValues(storage: Storage): SessionValues {
  return Object.freeze(Object.fromEntries(
    SESSION_STORAGE_KEYS.map((key) => [key, storage.getItem(key)]),
  ) as Record<SessionStorageKey, string | null>);
}

/** Run the existing owners' validation without writing or normalizing their data. */
function snapshotStorage(values: SessionValues): Storage {
  const readOnly = () => { throw new SessionRecoveryError("A session snapshot cannot be changed."); };
  return {
    get length() { return SESSION_STORAGE_KEYS.filter((key) => values[key] !== null).length; },
    getItem(key) {
      return SESSION_STORAGE_KEYS.includes(key as SessionStorageKey) ? values[key as SessionStorageKey] : null;
    },
    key(index) { return SESSION_STORAGE_KEYS.filter((key) => values[key] !== null)[index] ?? null; },
    setItem: readOnly,
    removeItem: readOnly,
    clear: readOnly,
  };
}

function validateValues(values: SessionValues): void {
  const storage = snapshotStorage(values);
  loadPaths(storage);
  loadQueue(storage);
  loadGroups(storage);
  loadSelections(storage);
  loadCollapsedGroups(storage);
}

function validateSnapshot(value: unknown): SessionSnapshot {
  if (!isRecord(value) || value.version !== 1 || typeof value.capturedAt !== "string" ||
      !Number.isFinite(Date.parse(value.capturedAt)) || !isRecord(value.values)) {
    throw new SessionRecoveryError("The saved session has an invalid or unsupported format. It has been kept unchanged.");
  }
  const values = value.values;
  // Refuse unsupported fields instead of silently dropping future data.
  if (Object.keys(value).some((key) => !["version", "capturedAt", "values"].includes(key)) ||
      Object.keys(values).length !== SESSION_STORAGE_KEYS.length ||
      !SESSION_STORAGE_KEYS.every((key) => Object.prototype.hasOwnProperty.call(values, key) &&
        (values[key] === null || typeof values[key] === "string"))) {
    throw new SessionRecoveryError("The saved session contains unsupported fields. It has been kept unchanged.");
  }
  const copiedValues = Object.freeze(Object.fromEntries(
    SESSION_STORAGE_KEYS.map((key) => [key, values[key]]),
  ) as Record<SessionStorageKey, string | null>);
  try {
    validateValues(copiedValues);
  } catch (error) {
    throw new SessionRecoveryError(`The saved session could not be validated: ${errorText(error)}`);
  }
  return Object.freeze({ version: 1, capturedAt: value.capturedAt, values: copiedValues });
}

/** Capture before clearing or mounting components that persist a fresh workspace. */
export function captureSessionSnapshot(storage: Storage): SessionSnapshot {
  try {
    return validateSnapshot({ version: 1, capturedAt: new Date().toISOString(), values: readValues(storage) });
  } catch (error) {
    throw new SessionRecoveryError(`Could not capture the previous session. ${errorText(error)}`);
  }
}

/** A storage-independent workspace that can be applied with rollback on failure. */
export function createEmptySessionSnapshot(): SessionSnapshot {
  return validateSnapshot({
    version: 1,
    capturedAt: new Date().toISOString(),
    values: Object.fromEntries(SESSION_STORAGE_KEYS.map((key) => [key, null])),
  });
}

export function hasSessionItems(snapshot: SessionSnapshot): boolean {
  const checked = validateSnapshot(snapshot);
  const storage = snapshotStorage(checked.values);
  return loadPaths(storage).length > 0 || loadQueue(storage).length > 0;
}

function loadSnapshot(storage: Storage, key: string, description: string): SessionSnapshot | null {
  let saved: string | null;
  try {
    saved = storage.getItem(key);
  } catch (error) {
    throw new SessionRecoveryError(`Could not read ${description}. ${errorText(error)}`);
  }
  if (saved === null) return null;
  let value: unknown;
  try {
    value = JSON.parse(saved);
  } catch {
    throw new SessionRecoveryError("The saved session is not valid JSON. It has been kept unchanged.");
  }
  return validateSnapshot(value);
}

/** Reading never consumes, repairs, or removes the saved recovery record. */
export function loadSessionRecovery(storage: Storage): SessionSnapshot | null {
  return loadSnapshot(storage, SESSION_RECOVERY_KEY, "the previous session");
}

/** The journal may contain an empty workspace; it never changes recovery copies. */
export function saveCurrentSession(storage: Storage, snapshot: SessionSnapshot): void {
  const checked = validateSnapshot(snapshot);
  try {
    storage.setItem(SESSION_CURRENT_KEY, JSON.stringify(checked));
  } catch (error) {
    throw new SessionRecoveryError(`Could not save the current session. ${errorText(error)}`);
  }
}

export function loadCurrentSession(storage: Storage): SessionSnapshot | null {
  return loadSnapshot(storage, SESSION_CURRENT_KEY, "the current session");
}

function loadSessionArchive(storage: Storage): readonly SessionSnapshot[] {
  let saved: string | null;
  try {
    saved = storage.getItem(SESSION_RECOVERY_ARCHIVE_KEY);
  } catch (error) {
    throw new SessionRecoveryError(`Could not read saved sessions. ${errorText(error)}`);
  }
  if (saved === null) return Object.freeze([]);
  let value: unknown;
  try {
    value = JSON.parse(saved);
  } catch {
    throw new SessionRecoveryError("The saved session archive is not valid JSON. It has been kept unchanged.");
  }
  if (!isRecord(value) || value.version !== 1 || !Array.isArray(value.snapshots) ||
      Object.keys(value).length !== 2 || !Object.prototype.hasOwnProperty.call(value, "snapshots")) {
    throw new SessionRecoveryError("The saved session archive has an invalid or unsupported format. It has been kept unchanged.");
  }
  return Object.freeze(value.snapshots.map((snapshot: unknown) => validateSnapshot(snapshot)));
}

function workspaceFingerprint(snapshot: SessionSnapshot): string {
  return JSON.stringify(SESSION_STORAGE_KEYS.map((key) => snapshot.values[key]));
}

/** Non-cryptographic identity for temporary dialog state, never archive verification. */
function sessionChoiceFingerprint(snapshot: SessionSnapshot): string {
  const text = workspaceFingerprint(validateSnapshot(snapshot));
  let a = 1779033703, b = 3144134277, c = 1013904242, d = 2773480762;
  for (let index = 0; index < text.length; index++) {
    const value = text.charCodeAt(index);
    a = b ^ Math.imul(a ^ value, 597399067);
    b = c ^ Math.imul(b ^ value, 2869860233);
    c = d ^ Math.imul(c ^ value, 951274213);
    d = a ^ Math.imul(d ^ value, 2716044179);
  }
  a = Math.imul(c ^ (a >>> 18), 597399067);
  b = Math.imul(d ^ (b >>> 22), 2869860233);
  c = Math.imul(a ^ (c >>> 17), 951274213);
  d = Math.imul(b ^ (d >>> 19), 2716044179);
  return [a ^ b ^ c ^ d, b ^ a, c ^ a, d ^ a]
    .map((part) => (part >>> 0).toString(16).padStart(8, "0")).join("");
}

/** Store only an identity, rather than duplicating an arbitrarily large workspace. */
export function encodeSessionDialogChoice(snapshot: SessionSnapshot): string {
  return JSON.stringify({ version: 1, fingerprint: sessionChoiceFingerprint(snapshot) });
}

/** Stale or malformed choices never fall back to a different workspace's index. */
export function findSessionDialogChoice(snapshots: readonly SessionSnapshot[], saved: string): number | null {
  let value: unknown;
  try { value = JSON.parse(saved); } catch { return null; }
  if (!isRecord(value) || value.version !== 1 || Object.keys(value).length !== 2 ||
      typeof value.fingerprint !== "string" || !/^[0-9a-f]{32}$/.test(value.fingerprint)) return null;
  const matching = snapshots.map((snapshot, index) => ({ index, fingerprint: sessionChoiceFingerprint(snapshot) }))
    .filter((item) => item.fingerprint === value.fingerprint);
  return matching.length === 1 ? matching[0].index : null;
}

function newestDistinctSnapshots(snapshots: readonly SessionSnapshot[]): readonly SessionSnapshot[] {
  const newestFirst = [...snapshots].sort((a, b) => Date.parse(b.capturedAt) - Date.parse(a.capturedAt));
  const seen = new Set<string>();
  return Object.freeze(newestFirst.filter((snapshot) => {
    const fingerprint = workspaceFingerprint(snapshot);
    if (seen.has(fingerprint)) return false;
    seen.add(fingerprint);
    return true;
  }));
}

/** Includes the original recovery slot. Reading never changes either record. */
export function listSessionRecoveries(storage: Storage): readonly SessionSnapshot[] {
  const archive = loadSessionArchive(storage);
  const original = loadSessionRecovery(storage);
  return newestDistinctSnapshots(original === null ? archive : [...archive, original]);
}

function loadEmergencyRecoveries(storage: Storage): SessionSnapshot[] {
  const saved = storage.getItem(EMERGENCY_RECOVERY_KEY);
  if (saved === null) return [];
  const value: unknown = JSON.parse(saved);
  if (!isRecord(value) || value.version !== 1 || Object.keys(value).length !== 2 || !Array.isArray(value.snapshots)) {
    throw new SessionRecoveryError("The emergency session archive has an invalid format and was retained.");
  }
  return value.snapshots.map((snapshot: unknown) => validateSnapshot(snapshot));
}

/** Include the last-used workspace journal, newest first, without changing saved data. */
export function listUsableSessionRecoveries(storage: Storage): { snapshots: readonly SessionSnapshot[]; warning: boolean } {
  const snapshots: SessionSnapshot[] = [];
  let warning = false;
  // One damaged or newer-format member must not hide valid siblings. Keep the
  // collection untouched; writes still use the strict loaders below.
  const collectArchive = (key: string) => {
    try {
      const saved = storage.getItem(key);
      if (saved === null) return;
      const value: unknown = JSON.parse(saved);
      if (!isRecord(value) || value.version !== 1 || Object.keys(value).length !== 2 || !Array.isArray(value.snapshots)) {
        warning = true;
        return;
      }
      for (const candidate of value.snapshots) {
        try { snapshots.push(validateSnapshot(candidate)); }
        catch { warning = true; }
      }
    } catch { warning = true; }
  };
  collectArchive(SESSION_RECOVERY_ARCHIVE_KEY);
  try { const original = loadSessionRecovery(storage); if (original) snapshots.push(original); } catch { warning = true; }
  collectArchive(EMERGENCY_RECOVERY_KEY);
  try { const current = loadCurrentSession(storage); if (current) snapshots.push(current); } catch { warning = true; }
  return { snapshots: newestDistinctSnapshots(snapshots).filter(hasSessionItems), warning };
}

/** Active hot reloads resume directly only while the workspace and journal remain readable. */
export function inspectStartupSession(storage: Storage, resumeActive = false): { snapshots: readonly SessionSnapshot[]; problems: string[]; requiresChoice: boolean } {
  const candidates: SessionSnapshot[] = [];
  const problems: string[] = [];
  try { candidates.push(captureSessionSnapshot(storage)); } catch { problems.push("current workspace"); }
  try { const journal = loadCurrentSession(storage); if (journal) candidates.push(journal); } catch { problems.push("session journal"); }
  try {
    const available = listUsableSessionRecoveries(storage);
    candidates.push(...available.snapshots);
    if (available.warning) problems.push("some saved sessions");
  } catch { problems.push("saved sessions"); }
  const snapshots = newestDistinctSnapshots(candidates).filter(hasSessionItems);
  return { snapshots, problems, requiresChoice: (!resumeActive && snapshots.length > 0) || problems.includes("current workspace") || problems.includes("session journal") };
}

/** Preserve a session even if an older recovery collection is damaged. */
export function appendUsableSessionRecovery(storage: Storage, snapshot: SessionSnapshot): boolean {
  const checked = validateSnapshot(snapshot);
  if (!hasSessionItems(checked)) return false;
  try { appendSessionRecovery(storage, checked); return false; }
  catch {
    const emergency = loadEmergencyRecoveries(storage);
    const fingerprint = workspaceFingerprint(checked);
    if (!emergency.some((item) => workspaceFingerprint(item) === fingerprint &&
        Date.parse(item.capturedAt) >= Date.parse(checked.capturedAt))) {
      storage.setItem(EMERGENCY_RECOVERY_KEY, JSON.stringify({ version: 1, snapshots: [...emergency, checked] }));
    }
    return true;
  }
}

/**
 * Keep all existing archive entries and the original slot before adding a new or
 * more recently used nonempty workspace. One atomic write appends it or fails;
 * there is no eviction or fallback that drops an older recovery to make room.
 */
export function appendSessionRecovery(storage: Storage, snapshot: SessionSnapshot): readonly SessionSnapshot[] {
  const checked = validateSnapshot(snapshot);
  const archive = loadSessionArchive(storage);
  const original = loadSessionRecovery(storage);
  const next = [...archive];
  const known = new Map<string, number>();
  for (const item of next) {
    const fingerprint = workspaceFingerprint(item);
    known.set(fingerprint, Math.max(known.get(fingerprint) ?? -Infinity, Date.parse(item.capturedAt)));
  }
  for (const candidate of original === null ? [checked] : [original, checked]) {
    const fingerprint = workspaceFingerprint(candidate);
    const capturedAt = Date.parse(candidate.capturedAt);
    if ((known.get(fingerprint) ?? -Infinity) >= capturedAt || !hasSessionItems(candidate)) continue;
    known.set(fingerprint, capturedAt);
    next.push(candidate);
  }
  if (next.length !== archive.length) {
    try {
      storage.setItem(SESSION_RECOVERY_ARCHIVE_KEY, JSON.stringify({ version: 1, snapshots: next }));
    } catch (error) {
      throw new SessionRecoveryError(`Could not preserve this session. Existing saved sessions were kept. ${errorText(error)}`);
    }
  }
  return newestDistinctSnapshots(original === null ? next : [...next, original]);
}

/**
 * Keeping an existing record is the explicit decision when restore is declined.
 * Replacing it requires an explicit decision; empty workspaces never replace it.
 */
export function preserveSessionRecovery(
  storage: Storage,
  snapshot: SessionSnapshot,
  decision: RecoveryPreservation,
): SessionSnapshot | null {
  if (decision !== "keep-existing" && decision !== "replace-existing") {
    throw new SessionRecoveryError("Choose whether to keep or replace the previous session.");
  }
  if (decision === "keep-existing") {
    const existing = loadSessionRecovery(storage);
    if (existing !== null) return existing;
  }
  const checked = validateSnapshot(snapshot);
  if (!hasSessionItems(checked)) return loadSessionRecovery(storage);
  // Preserve the old slot before an explicit replacement; archive failure aborts it.
  if (decision === "replace-existing") appendSessionRecovery(storage, checked);
  try {
    storage.setItem(SESSION_RECOVERY_KEY, JSON.stringify(checked));
  } catch (error) {
    throw new SessionRecoveryError(`Could not preserve the previous session. ${errorText(error)}`);
  }
  return checked;
}

function writeValue(storage: Storage, key: SessionStorageKey | typeof SESSION_CURRENT_KEY, value: string | null): void {
  if (value === null) storage.removeItem(key);
  else storage.setItem(key, value);
}

/** Restore workspace keys only. The recovery record remains available on failure. */
export function restoreSessionRecovery(storage: Storage, snapshot: SessionSnapshot): void {
  const checked = validateSnapshot(snapshot);
  let previous: SessionValues;
  try {
    previous = readValues(storage);
  } catch (error) {
    throw new SessionRecoveryError(`Could not prepare session restoration. ${errorText(error)}`);
  }
  const attempted: SessionStorageKey[] = [];
  try {
    for (const key of SESSION_STORAGE_KEYS) {
      if (previous[key] === checked.values[key]) continue;
      attempted.push(key);
      writeValue(storage, key, checked.values[key]);
    }
  } catch (error) {
    let rollbackFailed = false;
    for (const key of attempted.reverse()) {
      try { writeValue(storage, key, previous[key]); }
      catch { rollbackFailed = true; }
    }
    throw new SessionRecoveryError(
      rollbackFailed
        ? "Session restoration failed and some workspace changes could not be rolled back. The recovery copy is still available."
        : `Session restoration failed; the workspace was rolled back. ${errorText(error)}`,
      rollbackFailed,
    );
  }
}

/** Validate the backup container without interpreting the raw workspace payloads. */
function validateRawSessionBackup(value: unknown): RawSessionBackup {
  if (!isRecord(value) || Object.keys(value).length !== 3 ||
      typeof value.capturedAt !== "string" || !Number.isFinite(Date.parse(value.capturedAt)) ||
      !isRecord(value.values) || !(value.journal === null || typeof value.journal === "string")) {
    throw new SessionRecoveryError("The raw session backup has an invalid format. It has been kept unchanged.");
  }
  const values = value.values;
  if (Object.keys(values).length !== SESSION_STORAGE_KEYS.length ||
      !SESSION_STORAGE_KEYS.every((key) => Object.prototype.hasOwnProperty.call(values, key) &&
        (values[key] === null || typeof values[key] === "string"))) {
    throw new SessionRecoveryError("The raw session backup contains unsupported fields. It has been kept unchanged.");
  }
  return Object.freeze({
    capturedAt: value.capturedAt,
    values: Object.freeze(Object.fromEntries(
      SESSION_STORAGE_KEYS.map((key) => [key, values[key]]),
    ) as Record<SessionStorageKey, string | null>),
    journal: value.journal,
  });
}

/**
 * Preserve exact stored text, including malformed JSON, before recovery replaces it.
 * Existing backup payloads are never normalized, repaired, evicted, or overwritten.
 */
export function preserveRawSessionBackup(storage: Storage): void {
  try {
    const backup: RawSessionBackup = {
      capturedAt: new Date().toISOString(),
      values: readValues(storage),
      journal: storage.getItem(SESSION_CURRENT_KEY),
    };
    const saved = storage.getItem(SESSION_RAW_BACKUPS_KEY);
    let backups: RawSessionBackup[] = [];
    if (saved !== null) {
      const parsed: unknown = JSON.parse(saved);
      if (!isRecord(parsed) || parsed.version !== 1 || Object.keys(parsed).length !== 2 ||
          !Array.isArray(parsed.backups)) {
        throw new SessionRecoveryError("The raw session backup collection has an invalid format. It has been kept unchanged.");
      }
      backups = parsed.backups.map((item: unknown) => validateRawSessionBackup(item));
    }
    const fingerprint = (item: RawSessionBackup) => JSON.stringify([
      ...SESSION_STORAGE_KEYS.map((key) => item.values[key]), item.journal,
    ]);
    const currentFingerprint = fingerprint(backup);
    if (backups.some((item) => fingerprint(item) === currentFingerprint)) return;
    storage.setItem(SESSION_RAW_BACKUPS_KEY, JSON.stringify({ version: 1, backups: [...backups, backup] }));
  } catch (error) {
    throw new SessionRecoveryError(`Could not preserve the raw session data. Existing data was kept unchanged. ${errorText(error)}`);
  }
}

/** Apply a validated workspace and journal together, restoring exact raw text on failure. */
export function applySessionSafely(storage: Storage, target: SessionSnapshot): void {
  const checked = validateSnapshot(target);
  const targetJournal = JSON.stringify(checked);
  type TransactionKey = SessionStorageKey | typeof SESSION_CURRENT_KEY;
  let previous: Readonly<Record<TransactionKey, string | null>>;
  try {
    previous = { ...readValues(storage), [SESSION_CURRENT_KEY]: storage.getItem(SESSION_CURRENT_KEY) };
  } catch (error) {
    throw new SessionRecoveryError(`Could not prepare session restoration. ${errorText(error)}`);
  }
  const attempted: TransactionKey[] = [];
  const keys: TransactionKey[] = [...SESSION_STORAGE_KEYS, SESSION_CURRENT_KEY];
  try {
    for (const key of keys) {
      const next = key === SESSION_CURRENT_KEY ? targetJournal : checked.values[key];
      if (previous[key] === next) continue;
      attempted.push(key);
      writeValue(storage, key, next);
    }
  } catch (error) {
    let rollbackFailed = false;
    for (const key of attempted.reverse()) {
      try { writeValue(storage, key, previous[key]); }
      catch { rollbackFailed = true; }
    }
    throw new SessionRecoveryError(
      rollbackFailed
        ? "Session restoration failed and some workspace or journal changes could not be rolled back. Saved backups were kept."
        : `Session restoration failed; the workspace and journal were rolled back. ${errorText(error)}`,
      rollbackFailed,
    );
  }
}
