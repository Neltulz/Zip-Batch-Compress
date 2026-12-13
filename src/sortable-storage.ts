export type SortableLists = { left: string[]; right: string[] };
const key = "sortable-lists:v1";

export function loadLists(storage: Storage): SortableLists | null {
  const saved = storage.getItem(key);
  if (saved === null) return null;
  const value: unknown = JSON.parse(saved);
  if (typeof value !== "object" || value === null || !("left" in value) || !("right" in value)) throw new Error("Invalid lists");
  const { left, right } = value;
  if (!Array.isArray(left) || !Array.isArray(right) || ![...left, ...right].every((item) => typeof item === "string") || new Set([...left, ...right]).size !== left.length + right.length) throw new Error("Invalid lists");
  return { left, right };
}

export function saveLists(storage: Storage, lists: SortableLists): void {
  storage.setItem(key, JSON.stringify(lists));
}
