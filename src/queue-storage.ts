import { compressionLevels, isArchiveFormat, methodsByFormat, validCompressionOptions, type ArchiveFormat, type CompressionOptions } from "./lib/compression-options";

export interface QueueSettings {
  compression: string;
  archiveFormat?: ArchiveFormat;
  parallel: number;
  originalAction: string;
  conflictAction: string;
  relatedFiles: boolean;
  compressionOptions?: CompressionOptions;
  originalsSubfolder?: string;
  archiveDestination?: ArchiveDestination;
}

export type ArchiveDestination =
  | { mode: "source" }
  | { mode: "subfolder"; path: string }
  | { mode: "custom"; path: string };

export interface QueueItem {
  id: string;
  path: string;
  settings: QueueSettings;
}

/** Keep the first entry and its settings for each exact path. */
export function uniqueQueueByPath(queue: QueueItem[]): QueueItem[] {
  const seen = new Set<string>();
  return queue.filter((item) => {
    if (seen.has(item.path)) return false;
    seen.add(item.path);
    return true;
  });
}

const key = "compression-queue:v1";
const originalOptions = ["Recycle Bin", "Move to _UNCOMPRESSED", "Move to subfolder", "Keep originals"];
const conflictOptions = ["Rename new", "Skip", "Verify and reuse existing"];

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
export function validSubfolderName(value: string): boolean {
  return value.length > 0 && value.length <= 255 && value !== "." && value !== ".." &&
    !/[<>:"/\\|?*\x00-\x1f]/.test(value) && !/[. ]$/.test(value) &&
    !/^(con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\.|$)/i.test(value);
}
export function validAbsoluteFolder(value: string): boolean {
  return !/[\x00-\x1f]/.test(value) &&
    (/^[a-zA-Z]:[\\/]/.test(value) || /^\\\\[^\\/]+[\\/][^\\/]+(?:[\\/]|$)/.test(value) || /^\//.test(value));
}
function validArchiveDestination(value: unknown): value is ArchiveDestination {
  if (!isRecord(value)) return false;
  if (value.mode === "source") return Object.keys(value).length === 1;
  if (Object.keys(value).length !== 2 || typeof value.path !== "string") return false;
  return value.mode === "subfolder" ? validSubfolderName(value.path) :
    value.mode === "custom" && validAbsoluteFolder(value.path);
}
function isQueueItem(value: unknown): value is QueueItem {
  if (!isRecord(value) || !isRecord(value.settings)) return false;
  const s = value.settings;
  const settingKeys = ["compression", "archiveFormat", "parallel", "originalAction", "conflictAction", "relatedFiles", "compressionOptions", "originalsSubfolder", "archiveDestination"];
  return Object.keys(value).length === 3 && Object.keys(s).every((key) => settingKeys.includes(key)) &&
    typeof value.id === "string" && value.id.length > 0 &&
    typeof value.path === "string" && value.path.length > 0 &&
    typeof s.compression === "string" && (compressionLevels as readonly string[]).includes(s.compression) &&
    typeof s.parallel === "number" && Number.isInteger(s.parallel) && s.parallel >= 1 && s.parallel <= 6 &&
    typeof s.originalAction === "string" && originalOptions.includes(s.originalAction) &&
    typeof s.conflictAction === "string" && conflictOptions.includes(s.conflictAction) &&
    typeof s.relatedFiles === "boolean" &&
    (s.compressionOptions === undefined || validCompressionOptions(s.compressionOptions)) &&
    (s.archiveFormat === undefined || (isArchiveFormat(s.archiveFormat) && (s.compressionOptions === undefined || (validCompressionOptions(s.compressionOptions) && methodsByFormat[s.archiveFormat].includes(s.compressionOptions.method))))) &&
    (s.originalsSubfolder === undefined || (typeof s.originalsSubfolder === "string" && validSubfolderName(s.originalsSubfolder))) &&
    (s.originalAction !== "Move to subfolder" || typeof s.originalsSubfolder === "string") &&
    (s.archiveDestination === undefined || validArchiveDestination(s.archiveDestination));
}
export function loadQueue(storage: Storage): QueueItem[] {
  const saved = storage.getItem(key);
  if (saved === null) return [];
  const value: unknown = JSON.parse(saved);
  if (!Array.isArray(value) || !value.every(isQueueItem) || new Set(value.map((item) => item.id)).size !== value.length) {
    throw new Error("Invalid saved queue");
  }
  return value;
}
export function saveQueue(storage: Storage, queue: QueueItem[]): void {
  if (!queue.every(isQueueItem) || new Set(queue.map((item) => item.id)).size !== queue.length || uniqueQueueByPath(queue).length !== queue.length) throw new Error("Invalid queue");
  storage.setItem(key, JSON.stringify(queue));
}
