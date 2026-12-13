const key = "group-collapsed:v1";

function validIds(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((id) => typeof id === "string" && id.length > 0) && new Set(value).size === value.length;
}

export function loadCollapsedGroups(storage: Storage): string[] {
  const saved = storage.getItem(key);
  if (saved === null) return [];
  const value: unknown = JSON.parse(saved);
  if (!validIds(value)) throw new Error("Invalid group expansion state");
  return value;
}

export function saveCollapsedGroups(storage: Storage, ids: string[]): void {
  if (!validIds(ids)) throw new Error("Invalid group expansion state");
  storage.setItem(key, JSON.stringify(ids));
}
