import assert from "node:assert/strict";
import { test } from "node:test";
import { loadPaths, savePaths } from "../src/path-storage.ts";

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

test("paths survive a reload, and clearing stays cleared", () => {
  const storage = memoryStorage();
  const paths = ["C:\\Users\\test\\file.txt", "D:\\folder"];
  savePaths(storage, paths);
  assert.deepEqual(loadPaths(storage), paths);
  savePaths(storage, []);
  assert.deepEqual(loadPaths(storage), []);
});

test("invalid persisted paths are rejected", () => {
  const storage = memoryStorage();
  storage.setItem("drop-paths:v1", JSON.stringify(["valid", 1]));
  assert.throws(() => loadPaths(storage));
  storage.setItem("drop-paths:v1", "{");
  assert.throws(() => loadPaths(storage));
});
