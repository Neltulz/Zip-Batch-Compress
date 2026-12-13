import { compressionLevels, isArchiveFormat, validCompressionOptions, type ArchiveFormat, type CompressionOptions } from "./compression-options";

export interface SettingsSnapshot {
  compression: string;
  archiveFormat?: ArchiveFormat;
  compressionOptions: CompressionOptions;
  parallel: number | null;
  originalAction: string;
  originalsSubfolder: string;
  archiveDestinationMode: string;
  archiveSubfolder: string;
  customArchiveFolder: string;
  conflictAction: string;
  relatedEnabled: boolean;
  settingsTab: string;
  confirmMoves?: boolean;
  folderDropPreference?: "ask" | "folder" | "contents" | "recursive";
}

const key = "application-settings:v1";
const keys = ["compression", "archiveFormat", "compressionOptions", "parallel", "originalAction", "originalsSubfolder", "archiveDestinationMode", "archiveSubfolder", "customArchiveFolder", "conflictAction", "relatedEnabled", "settingsTab", "confirmMoves", "folderDropPreference"];

function validSettings(value: unknown): value is SettingsSnapshot {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false;
  const record = value as Record<string, unknown>;
  const oneOf = (field: string, options: readonly string[]) => typeof record[field] === "string" && options.includes(record[field] as string);
  return Object.keys(record).every((name) => keys.includes(name)) && keys.filter((name) => name !== "archiveFormat" && name !== "confirmMoves" && name !== "folderDropPreference").every((name) => Object.prototype.hasOwnProperty.call(record, name)) &&
    (record.archiveFormat === undefined || isArchiveFormat(record.archiveFormat)) &&
    (record.confirmMoves === undefined || typeof record.confirmMoves === "boolean") &&
    (record.folderDropPreference === undefined || oneOf("folderDropPreference", ["ask", "folder", "contents", "recursive"])) &&
    oneOf("compression", compressionLevels) && validCompressionOptions(record.compressionOptions) &&
    (record.parallel === null || (typeof record.parallel === "number" && Number.isFinite(record.parallel))) &&
    oneOf("originalAction", ["Recycle Bin", "Move to subfolder", "Keep originals"]) &&
    oneOf("archiveDestinationMode", ["source", "subfolder", "custom"]) &&
    oneOf("conflictAction", ["Rename new", "Skip", "Verify and reuse existing"]) &&
    oneOf("settingsTab", ["settings", "related"]) && typeof record.relatedEnabled === "boolean" &&
    ["originalsSubfolder", "archiveSubfolder", "customArchiveFolder"].every((name) => typeof record[name] === "string");
}

export function loadSettings(storage: Storage): SettingsSnapshot | null {
  const saved = storage.getItem(key);
  if (saved === null) return null;
  const value: unknown = JSON.parse(saved);
  if (!validSettings(value)) throw new Error("Invalid settings");
  return value;
}

export function saveSettings(storage: Storage, snapshot: SettingsSnapshot): void {
  if (!validSettings(snapshot)) throw new Error("Invalid settings");
  storage.setItem(key, JSON.stringify(snapshot));
}
