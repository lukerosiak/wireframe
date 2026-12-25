<script lang="ts">
  // A reference to another topic, shown in place of an `@ref(id)` line:
  // collapsed like a sub-topic, with a link icon. Click the title to open it
  // in the right pane (⌘/Ctrl-click: left). ▸ expands one level — its text
  // and sub-topic titles; references inside it stay collapsed until expanded
  // themselves, so reference loops can't run away.
  import { ensureLoaded, getDoc } from "$lib/docs.svelte";
  import { isMac } from "$lib/api";
  import { nav, tree } from "$lib/outline.svelte";
  import RefCard from "./RefCard.svelte";

  let { id, onremove }: { id: string; onremove?: () => void } = $props();

  const node = $derived(tree.byId.get(id));
  let expanded = $state(false);
  const doc = $derived(expanded ? getDoc(id) : null);

  $effect(() => {
    if (expanded && node) ensureLoaded([id]);
  });

  /** Body split into text runs and nested reference lines. */
  const parts = $derived.by(() => {
    if (!doc?.loaded) return [];
    const out: ({ text: string } | { ref: string })[] = [];
    let buf: string[] = [];
    for (const line of doc.body.split("\n")) {
      const m = /^\s*@ref\(([A-Za-z0-9_-]+)\)\s*$/.exec(line);
      if (m) {
        if (buf.length) out.push({ text: buf.join("\n") });
        buf = [];
        out.push({ ref: m[1] });
      } else buf.push(line);
    }
    const rest = buf.join("\n").replace(/\s+$/, "");
    if (rest) out.push({ text: rest });
    return out;
  });

  function openIt(e: MouseEvent, target = id) {
    e.preventDefault();
    if (isMac ? e.metaKey : e.ctrlKey) nav.open(target);
    else nav.openRight(target);
  }
</script>

<div class="ref" class:missing={!node}>
  <div class="row">
    {#if node}
      <button class="disclosure" aria-label={expanded ? "Collapse" : "Expand"} onclick={() => (expanded = !expanded)}
        >{expanded ? "▾" : "▸"}</button
      >
      <span class="icon" aria-hidden="true">↗</span>
      <button
        class="title"
        title="Open on the right ({isMac ? '⌘' : 'Ctrl'}-click: on the left)"
        onclick={(e) => openIt(e)}>{node.title || "Untitled"}</button
      >
    {:else}
      <span class="disclosure"></span>
      <span class="icon" aria-hidden="true">↗</span>
      <span class="title gone" title={id}>deleted topic</span>
    {/if}
    {#if onremove}
      <button class="remove" title="Remove reference" aria-label="Remove reference" onclick={onremove}>×</button>
    {/if}
  </div>
  {#if expanded && node}
    <div class="inner">
      {#each parts as p, i (i)}
        {#if "ref" in p}
          <RefCard id={p.ref} />
        {:else}
          <p class="text">{p.text}</p>
        {/if}
      {/each}
      {#each node.children as c (c.id)}
        <div class="child">
          <span class="hashes">#</span>
          <button class="title" onclick={(e) => openIt(e, c.id)}>{c.title || "Untitled"}</button>
        </div>
      {/each}
      {#if !parts.length && !node.children.length}<p class="text empty">Empty</p>{/if}
    </div>
  {/if}
</div>

<style>
  .ref {
    font-family: var(--font-mono);
    user-select: none;
    cursor: default;
    margin: 0.1rem 0;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 0.5ch;
  }
  button {
    font: inherit;
    border: none;
    background: none;
    padding: 0;
    color: inherit;
    cursor: pointer;
  }
  .disclosure {
    width: 1.2ch;
    color: var(--fg-muted);
    font-size: 0.8em;
  }
  .icon { color: var(--accent); }
  .title {
    font-weight: 600;
    color: var(--fg);
    text-align: left;
    /* A flex item of the row: without these a long title overflows the pane
       in a narrow window instead of wrapping. */
    min-width: 0;
    overflow-wrap: anywhere;
    text-decoration: underline;
    text-decoration-color: color-mix(in srgb, var(--accent) 45%, transparent);
    text-underline-offset: 3px;
  }
  .title:hover { color: var(--accent); }
  .gone {
    font-weight: 400;
    font-style: italic;
    color: var(--fg-muted);
    text-decoration: line-through;
    cursor: help;
  }
  .remove {
    margin-left: 0.5ch;
    color: var(--fg-muted);
    visibility: hidden;
  }
  .row:hover .remove { visibility: visible; }
  .remove:hover { color: var(--fg); }
  .inner {
    margin: 0.2rem 0 0.4rem 0.6ch;
    padding-left: 1.4ch;
    border-left: 1px solid var(--border);
  }
  .text {
    margin: 0.2rem 0;
    white-space: pre-wrap;
    color: var(--fg-muted);
  }
  .empty { font-style: italic; }
  .child {
    display: flex;
    gap: 0.6ch;
  }
  .child .title { font-weight: 400; }
  .hashes { color: var(--fg-muted); opacity: 0.6; }
</style>
