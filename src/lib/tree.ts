import type { OutlineNode } from "./api";

/** Where a dragged outline row lands relative to the row under the pointer. */
export type DropZone = "before" | "inside" | "after";

export interface TreeNode extends OutlineNode {
  children: TreeNode[];
  depth: number;
}

/**
 * Build the outline tree from the flat index rows (already ordered by
 * parent, pos, id). Topics whose parent is missing — e.g. not yet synced from
 * the other machine — are shown at the top level rather than hidden.
 */
export function buildTree(nodes: OutlineNode[]): TreeNode[] {
  const byId = new Map<string, TreeNode>();
  for (const n of nodes) byId.set(n.id, { ...n, children: [], depth: 0 });
  const roots: TreeNode[] = [];
  for (const n of nodes) {
    const node = byId.get(n.id)!;
    const parent = n.parent ? byId.get(n.parent) : undefined;
    (parent ? parent.children : roots).push(node);
  }
  // Order the roots by pos too (orphans arrive grouped by their missing parent).
  roots.sort((a, b) => (a.pos < b.pos ? -1 : a.pos > b.pos ? 1 : a.id < b.id ? -1 : 1));
  // Assign depths; guard against parent cycles from hand-edited files.
  const seen = new Set<string>();
  const walk = (list: TreeNode[], depth: number) => {
    for (const n of list) {
      if (seen.has(n.id)) continue;
      seen.add(n.id);
      n.depth = depth;
      walk(n.children, depth + 1);
    }
  };
  walk(roots, 0);
  return roots;
}

/** Ids of `id`'s ancestors, nearest first. */
export function ancestors(nodes: OutlineNode[], id: string): string[] {
  const parentOf = new Map(nodes.map((n) => [n.id, n.parent]));
  const out: string[] = [];
  let p = parentOf.get(id);
  while (p && !out.includes(p)) {
    out.push(p);
    p = parentOf.get(p);
  }
  return out;
}

/** A title shortened for messages and labels. */
export function short(title: string, max = 60): string {
  const t = title.trim() || "Untitled";
  return t.length > max ? `${t.slice(0, max - 1).trimEnd()}…` : t;
}

/**
 * The outline filtered to topics whose title contains every word of
 * `query` (ignoring case), plus their ancestors so each match keeps its
 * place in the tree. A match keeps all of its own sub-topics too: filtering
 * for "Companies" should still show the companies. Returns copies; the
 * nodes passed in are untouched.
 */
export function filterTree(roots: TreeNode[], query: string): TreeNode[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return roots;
  const matches = (n: TreeNode) => {
    const t = n.title.toLowerCase();
    return words.every((w) => t.includes(w));
  };
  const seen = new Set<string>();
  const walk = (list: TreeNode[]): TreeNode[] => {
    const out: TreeNode[] = [];
    for (const n of list) {
      if (seen.has(n.id)) continue; // cycles in hand-edited files
      seen.add(n.id);
      if (matches(n)) out.push(n);
      else {
        const kids = walk(n.children);
        if (kids.length) out.push({ ...n, children: kids });
      }
    }
    return out;
  };
  return walk(roots);
}

/** Ids of every node in a (possibly filtered) tree, depth first. */
export function treeIds(roots: TreeNode[]): string[] {
  const out: string[] = [];
  const walk = (l: TreeNode[]) => l.forEach((n) => (out.push(n.id), walk(n.children)));
  walk(roots);
  return out;
}
