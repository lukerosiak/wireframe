<script lang="ts">
  // Reverse references: the topics whose body has an `@ref(id)` (or, for a
  // document, `@doc(id)`) line pointing at this one. Shown under the topic's
  // body with an arrow pointing back (↙, the opposite of a reference's ↗).
  // Click opens the referencing topic on the right (⌘/Ctrl-click: on the
  // left), like a reference card.
  import { isMac } from "$lib/api";
  import { nav, tree } from "$lib/outline.svelte";
  import type { TreeNode } from "$lib/tree";

  let { id }: { id: string } = $props();

  const from = $derived.by(() => {
    const seen = new Set<string>();
    const out: TreeNode[] = [];
    for (const r of tree.refs) {
      if (r.to !== id || r.from === id || seen.has(r.from)) continue;
      seen.add(r.from);
      const n = tree.byId.get(r.from);
      if (n) out.push(n);
    }
    return out;
  });

  function openIt(e: MouseEvent, target: string) {
    e.preventDefault();
    if (isMac ? e.metaKey : e.ctrlKey) nav.open(target);
    else nav.openRight(target);
  }
</script>

{#if from.length}
  <div class="backlinks" aria-label="Referenced by">
    {#each from as n (n.id)}
      <div class="row">
        <span class="icon" aria-hidden="true">↙</span>
        <button
          class="title"
          title="Referenced by this topic. Open it on the right ({isMac ? '⌘' : 'Ctrl'}-click: on the left)"
          onclick={(e) => openIt(e, n.id)}>{n.title || "Untitled"}</button
        >
      </div>
    {/each}
  </div>
{/if}

<style>
  .backlinks {
    margin: 0.3rem 0 0;
    font-family: var(--font-mono);
    user-select: none;
  }
  .row {
    display: flex;
    align-items: baseline;
    gap: 0.5ch;
    margin: 0.1rem 0;
    /* Line up with a reference card's arrow, past its grip and disclosure. */
    padding-left: 3.3ch;
  }
  .icon { color: var(--accent); }
  button {
    font: inherit;
    border: none;
    background: none;
    padding: 0;
    cursor: pointer;
    text-align: left;
  }
  .title {
    color: var(--fg-muted);
    text-decoration: underline;
    /* A flex item of the row: without these a long title overflows the pane
       in a narrow window instead of wrapping. */
    min-width: 0;
    overflow-wrap: anywhere;
    text-decoration-color: color-mix(in srgb, var(--accent) 35%, transparent);
    text-underline-offset: 3px;
  }
  .title:hover { color: var(--accent); background: none; }
</style>
