import assert from "node:assert/strict";
import { test } from "node:test";
import { handleExternalDrop } from "../src/external-drop.ts";

test("native drops retain all full paths and reset hover feedback", () => {
  let hovering = false;
  let received: string[] = [];
  const position = { x: 5, y: 10 };
  const setHover = (value: boolean) => { hovering = value; };
  const setPaths = (value: string[]) => { received = value; };
  handleExternalDrop({ type: "enter", paths: [], position }, setHover, setPaths);
  assert.equal(hovering, true);
  const paths = ["C:\\Users\\Test\\file.txt", "D:\\A folder", "\\\\server\\share\\é.txt"];
  handleExternalDrop({ type: "drop", paths, position }, setHover, setPaths);
  assert.deepEqual(received, paths);
  assert.equal(hovering, false);
  handleExternalDrop({ type: "over", position }, setHover, setPaths);
  assert.equal(hovering, true);
  handleExternalDrop({ type: "leave" }, setHover, setPaths);
  assert.equal(hovering, false);
});
