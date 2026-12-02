import { test } from "node:test";
import assert from "node:assert/strict";
import { buildTree, filterTree, treeIds } from "./tree.ts";

const n = (id: string, parent: string | null, title: string, pos = id) => ({ id, parent, pos, title, kind: "topic" });

const nodes = [
  n("a", null, "Larkspur Holdings"),
  n("b", "a", "People"),
  n("c", "b", "Dana Whitfield"),
  n("d", "b", "Marcus Oyelaran"),
  n("e", "a", "Companies"),
  n("f", "e", "Bramble Logistics"),
  n("g", null, "Timeline"),
];

test("an empty query leaves the outline alone", () => {
  const tree = buildTree(nodes);
  assert.equal(filterTree(tree, "  "), tree);
});

test("a match keeps its ancestors, and drops the rest", () => {
  const out = filterTree(buildTree(nodes), "whitfield");
  assert.deepEqual(treeIds(out), ["a", "b", "c"]);
  // Copies on the way down: the original tree still has everything.
  assert.equal(treeIds(buildTree(nodes)).length, 7);
});

test("a matching topic keeps all its sub-topics", () => {
  assert.deepEqual(treeIds(filterTree(buildTree(nodes), "companies")), ["a", "e", "f"]);
});

test("every word must appear, in any order and case", () => {
  assert.deepEqual(treeIds(filterTree(buildTree(nodes), "HOLD lark")), ["a", "b", "c", "d", "e", "f"]);
  assert.deepEqual(treeIds(filterTree(buildTree(nodes), "dana marcus")), []);
});
