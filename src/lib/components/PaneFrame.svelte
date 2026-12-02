<script lang="ts">
  // A pane's chrome: breadcrumb of ancestors (click to go up), optional close
  // button, and the scrolling block page.
  import type { PaneId } from "$lib/focus";
  import type { TreeNode } from "$lib/tree";
  import Pane from "./Pane.svelte";
  import FindBar from "./FindBar.svelte";

  let {
    pane,
    rootId,
    byId,
    onopen,
    onclose,
    onstructure,
  }: {
    pane: PaneId;
    rootId: string;
    byId: Map<string, TreeNode>;
    onopen: (id: string) => void;
    onclose?: () => void;
    onstructure: () => Promise<void>;
  } = $props();

  let scrollEl = $state<HTMLElement>();
  /** Find in page (⌘/Ctrl-F), with the text it opened with. */
  let find = $state<{ initial: string } | null>(null);
  let findBar = $state<FindBar>();

  /** Open find (or, if it's open, focus it), searching for `text` if given. */
  export function openFind(text = "") {
    if (find && findBar) findBar.refocus(text);
    else find = { initial: text };
  }

  const crumbs = $derived.by(() => {
    const out: TreeNode[] = [];
    for (let n = byId.get(rootId); n && out.length < 50; n = n.parent ? byId.get(n.parent) : undefined)
      out.unshift(n);
    return out;
  });
</script>

<section class="frame" data-pane={pane}>
  <nav class="crumbs">
    <div class="path">
      {#each crumbs as c, i (c.id)}
        {#if i > 0}<span class="sep">/</span>{/if}
        {#if i < crumbs.length - 1}
          <button onclick={() => onopen(c.id)}>{c.title || "Untitled"}</button>
        {:else}
          <span class="here">{c.title || "Untitled"}</span>
        {/if}
      {/each}
    </div>
    {#if onclose}
      <button class="close" title="Close pane" aria-label="Close pane" onclick={onclose}>×</button>
    {/if}
  </nav>
  {#if find}
    <FindBar bind:this={findBar} scope={scrollEl} {rootId} initial={find.initial} onclose={() => (find = null)} />
  {/if}
  <div class="scroll" data-autoscroll bind:this={scrollEl}>
    {#key rootId}
      <Pane {pane} {rootId} {byId} {onopen} {onstructure} />
    {/key}
  </div>
</section>

<style>
  .frame {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    height: 100%;
  }
  .crumbs {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    height: 26px;
    padding: 0 0.75rem;
    font-size: 0.78em;
    color: var(--fg-muted);
    flex-shrink: 0;
  }
  .path {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .path button {
    border: none;
    padding: 0;
    color: var(--fg-muted);
  }
  .path button:hover { color: var(--accent); background: none; }
  .sep { margin: 0 0.4ch; opacity: 0.6; }
  .here { color: var(--fg); }
  .close {
    border: none;
    padding: 0 0.3em;
    color: var(--fg-muted);
    font-size: 1.2em;
    line-height: 1;
  }
  .close:hover { color: var(--fg); }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
</style>
