<script lang="ts">
  // A pane shows one topic and all its sub-topics as a continuous page of
  // blocks. Typing a heading splits a block; Backspace at the start of a
  // title merges it into the block above.
  import { createSubtopics, mergeTopic, splitTopic } from "$lib/api";
  import type { PastedSection } from "$lib/outlinePaste";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { tree } from "$lib/outline.svelte";
  import { short } from "$lib/tree";
  import { ensureLoaded, getDoc } from "$lib/docs.svelte";
  import { focusBlock, type PaneId } from "$lib/focus";
  import { mergePlan, mergedBody, splitPlacement } from "$lib/structure";
  import type { TreeNode } from "$lib/tree";
  import Block from "./Block.svelte";
  import type { SplitRequest } from "./Editor.svelte";

  let {
    pane,
    rootId,
    byId,
    onopen,
    onstructure,
  }: {
    pane: PaneId;
    rootId: string;
    byId: Map<string, TreeNode>;
    /** Show a different topic in this pane. */
    onopen: (id: string) => void;
    /** Re-read the outline after a split/merge. */
    onstructure: () => Promise<void>;
  } = $props();

  let error = $state("");

  /** The root and its descendants, depth first, with levels (root = 1). */
  const blocks = $derived.by(() => {
    const out: { node: TreeNode; level: number }[] = [];
    const root = byId.get(rootId);
    const walk = (n: TreeNode, level: number) => {
      if (out.length > 5000) return; // safety against cycles in hand-edited files
      out.push({ node: n, level });
      for (const c of n.children) walk(c, level + 1);
    };
    if (root) walk(root, 1);
    return out;
  });

  /** Topics collapsed in this pane: their body and sub-topics are hidden. */
  let collapsed = $state(new Set<string>());

  /**
   * The blocks actually shown, each carrying its index in `blocks` (which the
   * split/merge callbacks are keyed by). Everything under a collapsed topic
   * is skipped: in depth-first order its descendants are exactly the run of
   * following blocks deeper than it.
   */
  const rows = $derived.by(() => {
    const out: { node: TreeNode; level: number; i: number; hidden: number }[] = [];
    let hideBelow = Infinity;
    for (let i = 0; i < blocks.length; i++) {
      const b = blocks[i];
      if (b.level > hideBelow) {
        out[out.length - 1].hidden++;
        continue;
      }
      hideBelow = Infinity;
      out.push({ ...b, i, hidden: 0 });
      if (collapsed.has(b.node.id)) hideBelow = b.level;
    }
    return out;
  });

  function setCollapsed(id: string, value: boolean) {
    const next = new Set(collapsed);
    if (value) next.add(id);
    else next.delete(id);
    collapsed = next;
  }

  let loadError = $state("");
  $effect(() => {
    const ids = blocks.map((b) => b.node.id);
    ensureLoaded(ids).then(
      () => (loadError = ""),
      (e) => (loadError = String(e)),
    );
  });

  function fail(e: unknown) {
    error = String(e);
    setTimeout(() => (error = ""), 5000);
  }

  async function split(i: number, req: SplitRequest) {
    const { node } = blocks[i];
    const doc = getDoc(node.id);
    const { level: L, parent, after } = splitPlacement(blocks, i, req.level, byId);
    try {
      const n = await splitTopic({
        id: node.id,
        title: doc.title,
        body: req.before,
        newTitle: req.title,
        newBody: req.after,
        parent,
        after,
      });
      doc.apply({ title: doc.title, body: req.before });
      getDoc(n.id).apply(n);
      await onstructure();
      // A heading at the pane root's level makes a sibling of the root,
      // which is outside this pane: show it instead.
      if (L === 1) onopen(n.id);
      focusBlock(pane, n.id, { part: "title", at: "end" });
    } catch (e) {
      fail(e);
    }
  }

  async function merge(i: number) {
    const plan = mergePlan(blocks, i);
    if (!plan) return;
    const node = blocks[i].node;
    const docN = getDoc(node.id);
    const docP = getDoc(plan.into);
    const { text: intoBody, cursor } = mergedBody(docP.body, docN.title, docN.body);

    // Merging removes the topic, so references to it elsewhere would break.
    const refs = tree.backlinks([node.id]);
    if (refs.length) {
      const names = refs.slice(0, 8).map((r) => `• ${short(r.title)}`).join("\n");
      const ok = await ask(
        `“${short(docN.title)}” is referenced from:\n${names}\n\nMerging it into the topic above removes it, and those references will show as “deleted topic”.`,
        { title: "Merge topic", kind: "warning", okLabel: "Merge", cancelLabel: "Cancel" },
      ).catch((e) => (fail(e), false));
      if (!ok) return;
    }

    try {
      docN.discard();
      await mergeTopic({
        id: node.id,
        into: plan.into,
        intoTitle: docP.title,
        intoBody,
        childrenParent: plan.childrenParent,
        childrenAfter: plan.childrenAfter,
      });
      docP.apply({ title: docP.title, body: intoBody });
      await onstructure();
      focusBlock(pane, plan.into, { part: "body", at: cursor });
    } catch (e) {
      fail(e);
    }
  }

  /** Pasted Markdown headings become sub-topics of block `i`'s topic. */
  async function outline(i: number, sections: PastedSection[]) {
    const { node } = blocks[i];
    try {
      const kids = node.children;
      const made = await createSubtopics(node.id, kids.length ? kids[kids.length - 1].id : null, sections);
      for (const t of made) getDoc(t.id).apply(t);
      await getDoc(node.id).flush(); // the lead text pasted above them
      await onstructure();
      if (made.length) focusBlock(pane, made[0].id, { part: "title", at: "end" });
    } catch (e) {
      fail(e);
    }
  }

  // Arrow keys move between the blocks on screen, skipping collapsed ones.
  function prev(i: number) {
    const r = rows.findIndex((b) => b.i === i);
    if (r > 0) focusBlock(pane, rows[r - 1].node.id, { part: "body", at: "end" });
  }

  /** ⌘/Ctrl-↑: the start of the pane's first title. */
  function top() {
    if (rows.length) focusBlock(pane, rows[0].node.id, { part: "title", at: "start" });
  }

  /**
   * ⌘/Ctrl-↓: the end of the last thing on the page — the last block's body,
   * or its title when it has no editor (collapsed, or a document card).
   */
  function bottom() {
    const last = rows[rows.length - 1];
    if (!last) return;
    const titleOnly = collapsed.has(last.node.id) || last.node.kind === "document";
    focusBlock(pane, last.node.id, titleOnly ? { part: "title", at: "end" } : { part: "body", at: "end" });
  }

  function next(i: number) {
    const r = rows.findIndex((b) => b.i === i);
    if (r >= 0 && r < rows.length - 1) focusBlock(pane, rows[r + 1].node.id, { part: "title", at: "end" });
  }
</script>

<div class="pane-content">
  {#if error || loadError}<p class="error">{error || loadError}</p>{/if}
  {#each rows as b (b.node.id)}
    {@const doc = getDoc(b.node.id)}
    {#if doc.loaded}
      <Block
        {pane}
        {doc}
        level={b.level}
        collapsed={collapsed.has(b.node.id)}
        subCount={b.hidden}
        oncollapse={(v) => setCollapsed(b.node.id, v)}
        onsplit={(r) => split(b.i, r)}
        onmerge={() => merge(b.i)}
        onprev={() => prev(b.i)}
        onnext={() => next(b.i)}
        ontop={top}
        onbottom={bottom}
        onoutline={(s) => outline(b.i, s)}
      />
    {/if}
  {/each}
</div>

<style>
  .pane-content {
    max-width: 70.4rem;
    margin: 0 auto;
    padding: 2rem 1.5rem 40vh;
  }
  /* In a narrow window the side padding is a big share of the text column. */
  @media (max-width: 40rem) {
    .pane-content { padding: 1rem 0.6rem 40vh; }
  }
  .error {
    color: #c0392b;
    font-size: 0.85em;
    position: sticky;
    top: 0;
    background: var(--bg);
    margin: 0 0 1rem;
    padding: 0.3rem 0;
  }
</style>
