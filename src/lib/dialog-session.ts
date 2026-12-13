import type { DuplicateItem } from "./duplicate-item";
import type { DropDestination } from "./group-drop-target";

type FolderChoice = "folder" | "contents" | "recursive";
type LooseChoice = "separate" | "group";
export type PendingDrop = { paths: string[]; destination: DropDestination };
export type DialogSession =
  | { kind: "drop"; paths: string[]; destination?: DropDestination; choice: FolderChoice | null; draft?: FolderChoice; looseChoice?: LooseChoice | null; looseDraft?: LooseChoice; remember: boolean; pending: (string[] | PendingDrop)[] }
  | { kind: "clearQueue" }
  | { kind: "move"; direction: "queue" | "files"; targets: string[]; skip: boolean }
  | { kind: "groupMove"; targets: string[]; destination: DropDestination }
  | { kind: "groupCreate"; panel: "files" | "queue"; targets: string[] }
  | { kind: "queueRemoval"; targets: string[]; allGroup: boolean }
  | { kind: "inputRemoval"; targets: string[]; mode: "selected" | "all" | "group" }
  | { kind: "duplicates"; items: DuplicateItem[] };

const key = "open-dialog:hmr:v1";
const strings = (value: unknown): value is string[] => Array.isArray(value) && value.every((item) => typeof item === "string" && item.length > 0);
function validDestination(value: unknown): value is DropDestination {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false;
  const r = value as Record<string, unknown>;
  if (r.kind === "files") return Object.keys(r).length === 1;
  if (r.kind === "group") return Object.keys(r).length === 2 && typeof r.groupId === "string" && r.groupId.length > 0;
  return r.kind === "between" && Object.keys(r).length === 2 && (r.beforePath === null || (typeof r.beforePath === "string" && r.beforePath.length > 0));
}
function validPending(value: unknown): boolean {
  if (strings(value)) return true;
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false;
  const r = value as Record<string, unknown>;
  return Object.keys(r).length === 2 && strings(r.paths) && r.paths.length > 0 && validDestination(r.destination);
}
function valid(value: unknown): value is DialogSession {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false;
  const r = value as Record<string, unknown>;
  const keys = (...names: string[]) => Object.keys(r).length === names.length && names.every((name) => Object.prototype.hasOwnProperty.call(r, name));
  switch (r.kind) {
    case "drop": return Object.keys(r).every((name) => ["kind", "paths", "destination", "choice", "draft", "looseChoice", "looseDraft", "remember", "pending"].includes(name)) && ["paths", "choice", "remember", "pending"].every((name) => Object.prototype.hasOwnProperty.call(r, name)) && strings(r.paths) && r.paths.length > 0 && (r.destination === undefined || validDestination(r.destination)) && (r.choice === null || r.choice === "folder" || r.choice === "contents" || r.choice === "recursive") && (r.draft === undefined || r.draft === "folder" || r.draft === "contents" || r.draft === "recursive") && (r.looseChoice === undefined || r.looseChoice === null || r.looseChoice === "separate" || r.looseChoice === "group") && (r.looseDraft === undefined || r.looseDraft === "separate" || r.looseDraft === "group") && typeof r.remember === "boolean" && Array.isArray(r.pending) && r.pending.every(validPending);
    case "clearQueue": return keys("kind");
    case "move": return keys("kind", "direction", "targets", "skip") && (r.direction === "queue" || r.direction === "files") && strings(r.targets) && r.targets.length > 0 && typeof r.skip === "boolean";
    case "groupMove": return keys("kind", "targets", "destination") && strings(r.targets) && r.targets.length > 0 && validDestination(r.destination) && r.destination.kind === "group";
    case "groupCreate": return keys("kind", "panel", "targets") && (r.panel === "files" || r.panel === "queue") && strings(r.targets) && r.targets.length > 0;
    case "queueRemoval": return keys("kind", "targets", "allGroup") && strings(r.targets) && r.targets.length > 0 && typeof r.allGroup === "boolean";
    case "inputRemoval": return keys("kind", "targets", "mode") && strings(r.targets) && r.targets.length > 0 && (r.mode === "selected" || r.mode === "all" || r.mode === "group");
    case "duplicates": return keys("kind", "items") && Array.isArray(r.items) && r.items.length > 0 && r.items.every((item: unknown) => typeof item === "object" && item !== null && Object.keys(item).length === 2 && typeof (item as Record<string, unknown>).path === "string" && typeof (item as Record<string, unknown>).reason === "string");
    default: return false;
  }
}
export function loadDialogSession(storage: Storage): DialogSession | null {
  const saved = storage.getItem(key);
  if (saved === null) return null;
  const value: unknown = JSON.parse(saved);
  if (!valid(value)) throw new Error("Invalid open dialog state");
  return value;
}
export function saveDialogSession(storage: Storage, value: DialogSession | null): void {
  if (value === null) { storage.removeItem(key); return; }
  if (!valid(value)) throw new Error("Invalid open dialog state");
  storage.setItem(key, JSON.stringify(value));
}
