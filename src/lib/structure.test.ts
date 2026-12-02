import { test } from "node:test";
import assert from "node:assert/strict";
import { buildTree, type TreeNode } from "./tree.ts";
import { mergePlan, mergedBody, splitPlacement, type PaneBlock } from "./structure.ts";

// R
//   A
//     A1
//     A2
//   B
//     B1
//       B1x
const rows = [
  ["R", null], ["A", "R"], ["A1", "A"], ["A2", "A"], ["B", "R"], ["B1", "B"], ["B1x", "B1"],
].map(([id, parent], i) => ({ id: id!, parent, pos: String.fromCharCode(65 + i), title: id!, kind: "topic" }));

function pane(rootId: string) {
  const tree = buildTree(rows);
  const byId = new Map<string, TreeNode>();
  const walk = (l: TreeNode[]) => l.forEach((n) => (byId.set(n.id, n), walk(n.children)));
  walk(tree);
  const blocks: PaneBlock[] = [];
  const dfs = (n: TreeNode, level: number) => {
    blocks.push({ node: n, level });
    n.children.forEach((c) => dfs(c, level + 1));
  };
  dfs(byId.get(rootId)!, 1);
  return { blocks, byId, at: (id: string) => blocks.findIndex((b) => b.node.id === id) };
}

test("split: one level deeper → first sub-topic of the block", () => {
  const { blocks, byId, at } = pane("R");
  assert.deepEqual(splitPlacement(blocks, at("A"), 3, byId), { level: 3, parent: "A", after: null });
  // Typed too deep (######) → clamped to first sub-topic
  assert.deepEqual(splitPlacement(blocks, at("A"), 6, byId), { level: 3, parent: "A", after: null });
});

test("split: same level → sibling right after the block", () => {
  const { blocks, byId, at } = pane("R");
  assert.deepEqual(splitPlacement(blocks, at("A"), 2, byId), { level: 2, parent: "R", after: "A" });
});

test("split: higher level → sibling of the ancestor at that level", () => {
  const { blocks, byId, at } = pane("R");
  // In B1x (level 4) typing "##" → sibling of B after B
  assert.deepEqual(splitPlacement(blocks, at("B1x"), 2, byId), { level: 2, parent: "R", after: "B" });
  // "#" at pane-root level → sibling of the root (top level here)
  assert.deepEqual(splitPlacement(blocks, at("A1"), 1, byId), { level: 1, parent: null, after: "R" });
});

test("split levels are relative to the pane root", () => {
  const { blocks, byId, at } = pane("B");
  // Pane rooted at B: B=1, B1=2, B1x=3. "##" in B1x → sibling of B1.
  assert.deepEqual(splitPlacement(blocks, at("B1x"), 2, byId), { level: 2, parent: "B", after: "B1" });
});

test("merge: first child merges into its parent; its children stay in place", () => {
  const { blocks, at } = pane("R");
  // Backspace on A1's title: block above is A (its parent).
  assert.deepEqual(mergePlan(blocks, at("A1")), { into: "A", childrenParent: "A", childrenAfter: null });
});

test("merge: children go to the previous sibling, after its own children", () => {
  const { blocks, at } = pane("R");
  // Backspace on B's title: block above is A2; B's children (B1) join A after A2.
  assert.deepEqual(mergePlan(blocks, at("B")), { into: "A2", childrenParent: "A", childrenAfter: "A2" });
});

test("merge: root can't merge", () => {
  const { blocks } = pane("R");
  assert.equal(mergePlan(blocks, 0), null);
});

test("merged text", () => {
  assert.deepEqual(mergedBody("Intro.\n\n", "Heading", "Body\n"), { text: "Intro.\n\nHeading\n\nBody\n", cursor: 8 });
  assert.deepEqual(mergedBody("", "", ""), { text: "", cursor: 0 });
  assert.deepEqual(mergedBody("Intro.", "", "More"), { text: "Intro.\n\nMore\n", cursor: 8 });
});
