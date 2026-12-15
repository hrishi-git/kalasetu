import { test } from "node:test";
import assert from "node:assert/strict";

test("group and sort 100,000 frames across 100 folders", () => {
  const frames = Array.from({ length: 100000 }, (_, i) => ({
    path: `shot${i % 100}/frame${99999 - i}.png`,
    status: "New",
  }));
  const sorted = folderSort(frames, "*", "name", false);
  assert.equal(sorted.length, 100000);
  assert.equal(sorted[0].path, "shot0/frame99.png");
  assert.equal(sorted.at(-1).path, "shot99/frame99900.png");
});
import {
  companions,
  isPinned,
  folderSort,
  canRevert,
  bytes,
  extension,
} from "../src/files.ts";

const rows = [
  { path: "Art/frame10.PNG", status: "Modified", size: 4, modified: 7 },
  { path: "notes", status: "New", size: 9, modified: 1 },
  { path: "Art/frame2.png", status: "Deleted" },
  {
    path: "Art/frame4.png",
    status: "Modified",
    staged: true,
    size: 7,
    modified: 4,
  },
  { path: "Art/Final/sky.jpg", status: "Unchanged", size: 3, modified: 3 },
];
const order = (...args) =>
  folderSort(rows, ...args).map((f) => rows.indexOf(f));
test("folder groups stay together during natural filename sorting and filtering", () => {
  assert.deepEqual(order("*", "name", false), [1, 2, 3, 0, 4]);
  assert.deepEqual(order("png", "name", true), [0, 3, 2]);
  assert.deepEqual(order("", "name", true), [1]);
  assert.equal(extension("Art.v2/.gitignore"), "");
});
test("size and time sort numerically with missing values last", () => {
  assert.deepEqual(order("png", "size", true), [3, 0, 2]);
  assert.deepEqual(order("png", "modified", true), [0, 3, 2]);
  assert.deepEqual(order("png", "modified", false), [3, 0, 2]);
  assert.equal(bytes(0), "0 B");
  assert.equal(bytes(1024), "1 KB");
});
test("undo excludes new, staged and unchanged files", () => {
  assert.deepEqual(rows.filter(canRevert), [rows[0], rows[2]]);
});
test("favorite folders include descendants but never prefix siblings", () => {
  const pins = new Set(["Art/", "notes"]);
  assert.ok(isPinned("Art/Final/model.blend", pins));
  assert.ok(isPinned("notes", pins));
  assert.ok(!isPinned("Artwork/model.blend", pins));
  assert.ok(!isPinned("notes.txt", pins));
});
test("include only changed companions of selected assets", () => {
  const items = [
    "a.png.meta",
    "b.gd.uid",
    "other.png.meta",
    "something.uid",
  ].map((path) => ({ path, status: "Modified" }));
  assert.deepEqual(
    companions(items, new Set(["a.png", "b.gd", "other.png.meta"])),
    ["a.png.meta", "b.gd.uid"],
  );
  assert.deepEqual(companions(items, new Set(["a.png", "a.png.meta"])), []);
});
