const key = "drop-paths:v1";

export function loadPaths(storage: Storage): string[] {
  const saved = storage.getItem(key);
  if (saved === null) return [];
  const value: unknown = JSON.parse(saved);
  if (!Array.isArray(value) || !value.every((item) => typeof item === "string")) {
    throw new Error("Saved paths are invalid.");
  }
  return value;
}

export function savePaths(storage: Storage, paths: string[]): void {
  storage.setItem(key, JSON.stringify(paths));
}
