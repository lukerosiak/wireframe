// Shared outline state: the topic tree and the references between topics.
// Read by the outline sidebar, the panes, and reference cards inside editors.

import { outline, references, type OutlineNode, type RefRow } from "./api";
import { buildTree, type TreeNode } from "./tree";

class OutlineStore {
  nodes = $state<OutlineNode[]>([]);
  refs = $state<RefRow[]>([]);

  tree = $derived(buildTree(this.nodes));

  byId = $derived.by(() => {
    const m = new Map<string, TreeNode>();
    const walk = (l: TreeNode[]) => l.forEach((n) => (m.set(n.id, n), walk(n.children)));
    walk(this.tree);
    return m;
  });

  /** Topic references (`@ref`) out of each topic, in body order. */
  refsFrom = $derived.by(() => {
    const m = new Map<string, string[]>();
    for (const r of this.refs) {
      if (r.kind !== "ref") continue;
      const l = m.get(r.from);
      if (l) l.push(r.to);
      else m.set(r.from, [r.to]);
    }
    return m;
  });

  async refresh() {
    const [nodes, refs] = await Promise.all([outline(), references()]);
    this.nodes = nodes;
    this.refs = refs;
  }

  /** Topics (outside `ids`) that reference any of `ids`. */
  backlinks(ids: string[]): TreeNode[] {
    const set = new Set(ids);
    const from = new Set(this.refs.filter((r) => set.has(r.to) && !set.has(r.from)).map((r) => r.from));
    return [...from].map((id) => this.byId.get(id)).filter((n): n is TreeNode => !!n);
  }

  /** `id` and all its descendants. */
  subtree(id: string): string[] {
    const out: string[] = [];
    const walk = (n: TreeNode | undefined) => {
      if (!n || out.includes(n.id)) return;
      out.push(n.id);
      n.children.forEach(walk);
    };
    walk(this.byId.get(id));
    return out;
  }
}

export const tree = new OutlineStore();

/**
 * Navigation hooks, set by the Shell, so deeply nested UI (e.g. a reference
 * card inside an editor) can open topics.
 */
export const nav = {
  /** Plain click → left pane; Shift-click → right pane. */
  open: (_id: string, _e?: MouseEvent) => {},
  openRight: (_id: string) => {},
};
