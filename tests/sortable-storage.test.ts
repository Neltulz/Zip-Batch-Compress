import assert from "node:assert/strict";
import { test } from "node:test";
import { move } from "@dnd-kit/helpers";
import { loadLists, saveLists } from "../src/sortable-storage.ts";

test("sortable groups round-trip including an empty destination", () => {
  const data = new Map<string, string>();
  const storage = {
    getItem: (key: string) => data.get(key) ?? null,
    setItem: (key: string, value: string) => { data.set(key, value); },
  } as Storage;
  const groups = { left: ["a", "b"], right: [] };
  saveLists(storage, groups);
  assert.deepEqual(loadLists(storage), groups);
  data.set("sortable-lists:v1", JSON.stringify({ left: ["a"], right: ["a"] }));
  assert.throws(() => loadLists(storage));
});

test("dnd-kit moves an item between lists, including an empty list", () => {
  const groups = { left: ["a", "b"], right: [] as string[] };
  const event = {
    operation: {
      source: { id: "a", manager: { dragOperation: { position: { current: { x: 0, y: 0 } } } } },
      target: { id: "right" },
      canceled: false,
    },
    preventDefault() {},
  };
  assert.deepEqual(move(groups, event as never), { left: ["b"], right: ["a"] });
});

test("dnd-kit reorders items within a list", () => {
  const groups = { left: ["a", "b", "c"], right: ["d"] };
  const event = {
    operation: {
      source: { id: "a", manager: { dragOperation: { position: { current: { x: 0, y: 0 } } } } },
      target: { id: "c" },
      canceled: false,
    },
    preventDefault() {},
  };
  assert.deepEqual(move(groups, event as never), { left: ["b", "c", "a"], right: ["d"] });
});
