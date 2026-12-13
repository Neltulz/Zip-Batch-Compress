/** Membership follows exact paths as items move between the Files and Queue panels. */
export interface ItemGroup {
  id: string;
  name: string;
  paths: string[];
}

const key = "item-groups:v1";
const groupKeys = ["id", "name", "paths"];

function isNonblankString(value: unknown): value is string {
  return typeof value === "string" && value.trim().length > 0;
}

function isItemGroup(value: unknown): value is ItemGroup {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false;
  const record = value as Record<string, unknown>;
  if (Object.keys(record).length !== groupKeys.length ||
      !groupKeys.every((name) => Object.prototype.hasOwnProperty.call(record, name)) ||
      !isNonblankString(record.id) || !isNonblankString(record.name) || !Array.isArray(record.paths)) return false;
  for (const path of record.paths) {
    if (!isNonblankString(path)) return false;
  }
  return true;
}

function validGroups(value: unknown): value is ItemGroup[] {
  if (!Array.isArray(value)) return false;
  const ids = new Set<string>();
  const paths = new Set<string>();
  for (const group of value) {
    if (!isItemGroup(group) || ids.has(group.id)) return false;
    ids.add(group.id);
    for (const path of group.paths) {
      if (paths.has(path)) return false;
      paths.add(path);
    }
  }
  return true;
}

/** Older installations have no group record and keep their existing ungrouped items. */
export function loadGroups(storage: Storage): ItemGroup[] {
  const saved = storage.getItem(key);
  if (saved === null) return [];
  const value: unknown = JSON.parse(saved);
  if (!validGroups(value)) throw new Error("Invalid saved groups");
  return value;
}

export function saveGroups(storage: Storage, groups: ItemGroup[]): void {
  if (!validGroups(groups)) throw new Error("Invalid groups");
  storage.setItem(key, JSON.stringify(groups));
}
