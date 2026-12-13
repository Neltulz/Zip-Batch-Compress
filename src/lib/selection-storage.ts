export interface SelectionSnapshot {
  files: string[];
  selectedFiles: string[];
  queueIds: string[];
  selectedQueueIds: string[];
  queueSelectionMode: boolean;
}

const key = "panel-selections:v1";

function isStringList(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((item) => typeof item === "string");
}

export function loadSelections(storage: Storage): SelectionSnapshot | null {
  const saved = storage.getItem(key);
  if (saved === null) return null;
  const value: unknown = JSON.parse(saved);
  if (typeof value !== "object" || value === null || Array.isArray(value)) throw new Error("Invalid selections");
  const record = value as Record<string, unknown>;
  const allowedKeys = ["files", "selectedFiles", "queueIds", "selectedQueueIds", "queueSelectionMode"];
  if (Object.keys(record).some((name) => !allowedKeys.includes(name)) || !isStringList(record.files) ||
      !isStringList(record.selectedFiles) || !isStringList(record.queueIds) ||
      !isStringList(record.selectedQueueIds) ||
      (record.queueSelectionMode !== undefined && typeof record.queueSelectionMode !== "boolean")) throw new Error("Invalid selections");
  return {
    files: record.files,
    selectedFiles: record.selectedFiles,
    queueIds: record.queueIds,
    selectedQueueIds: record.selectedQueueIds,
    queueSelectionMode: record.queueSelectionMode === true,
  };
}

export function saveSelections(storage: Storage, snapshot: SelectionSnapshot): void {
  storage.setItem(key, JSON.stringify(snapshot));
}
