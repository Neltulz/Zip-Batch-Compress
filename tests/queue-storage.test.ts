import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import type { QueueItem } from "../src/queue-storage.ts";

const sourceRoot = new URL("../src/", import.meta.url).href;
const hooks = registerHooks({
  resolve(specifier, context, nextResolve) {
    if (context.parentURL?.startsWith(sourceRoot) && specifier.startsWith(".") && !/\.[a-z]+$/i.test(specifier)) {
      return nextResolve(`${specifier}.ts`, context);
    }
    return nextResolve(specifier, context);
  },
});
const { loadQueue, saveQueue } = await import("../src/queue-storage.ts");
hooks.deregister();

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

function item(id: string, path: string): QueueItem {
  return { id, path, settings: {
    compression: "Normal", parallel: 2, originalAction: "Keep originals",
    conflictAction: "Rename new", relatedFiles: true,
  } };
}

test("duplicate queue identifiers cannot replace the recoverable saved queue", () => {
  const storage = memoryStorage();
  const saved = [item("saved", "C:\\fixtures\\saved.txt")];
  saveQueue(storage, saved);
  const before = storage.getItem("compression-queue:v1");

  assert.throws(() => saveQueue(storage, [
    item("duplicate", "C:\\fixtures\\one.txt"),
    item("duplicate", "C:\\fixtures\\two.txt"),
  ]), /Invalid queue/);
  assert.equal(storage.getItem("compression-queue:v1"), before);
  assert.deepEqual(loadQueue(storage), saved);
});

test("distinct queue identifiers and paths survive saving and reloading", () => {
  const storage = memoryStorage();
  const queue = [item("one", "C:\\fixtures\\one.txt"), item("two", "C:\\fixtures\\two.txt")];
  saveQueue(storage, queue);
  assert.deepEqual(loadQueue(storage), queue);
  saveQueue(storage, []);
  assert.deepEqual(loadQueue(storage), []);
});
