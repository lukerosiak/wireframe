// Placement rules for splitting and merging blocks in a pane. Pure functions
// over the pane's block list so they can be tested on their own.

import type { TreeNode } from "./tree";

export interface PaneBlock {
  node: TreeNode;
  /** 1 = pane root, 2 = its children, … */
  level: number;
}

/**
 * Where the topic created by typing a level-`typed` heading inside block `i`
 * goes. Deeper than one below the block → clamped to its first sub-topic.
 * Same level or higher → sibling of the block (or of its ancestor at that
 * level), right after it. The block keeps its own sub-topics.
 */
export function splitPlacement(
  blocks: PaneBlock[],
  i: number,
  typed: number,
  byId: Map<string, TreeNode>,
): { level: number; parent: string | null; after: string | null } {
  const { node, level: d } = blocks[i];
  const level = Math.max(1, Math.min(typed, d + 1));
  if (level === d + 1) return { level, parent: node.id, after: null };
  let a = node;
  for (let k = d; k > level; k--) a = byId.get(a.parent!)!;
  return { level, parent: a.parent, after: a.id };
}

/**
 * Merging block `i` into the block above (Backspace at the start of its
 * title). Its sub-topics go to the nearest block above at the same or a
 * higher level, after that block's sub-topics that come before it — as if
 * the heading line had been deleted from one long Markdown document.
 */
export function mergePlan(
  blocks: PaneBlock[],
  i: number,
): { into: string; childrenParent: string; childrenAfter: string | null } | null {
  if (i <= 0) return null;
  const { node, level: d } = blocks[i];
  let target = blocks[0].node;
  for (let j = i - 1; j >= 0; j--)
    if (blocks[j].level <= d) {
      target = blocks[j].node;
      break;
    }
  const order = new Map(blocks.map((b, k) => [b.node.id, k]));
  const before = target.children.filter((c) => c.id !== node.id && (order.get(c.id) ?? 0) < i);
  return {
    into: blocks[i - 1].node.id,
    childrenParent: target.id,
    childrenAfter: before.length ? before[before.length - 1].id : null,
  };
}

/** Text of the block above after merging (title becomes a paragraph). */
export function mergedBody(prevBody: string, title: string, body: string) {
  const head = prevBody.replace(/\s+$/, "");
  const tail = [title.trim(), body.replace(/^\s*\n/, "").replace(/\s+$/, "")]
    .filter(Boolean)
    .join("\n\n");
  const text = [head, tail].filter(Boolean).join("\n\n") + (head || tail ? "\n" : "");
  return { text, cursor: head ? head.length + 2 : 0 };
}
