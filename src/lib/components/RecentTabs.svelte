<script lang="ts">
  // Bottom bar: the last few topics opened in the right pane.
  // Click → left pane; Shift-click → right pane.
  import type { TreeNode } from "$lib/tree";

  let {
    ids,
    byId,
    active,
    onopen,
  }: {
    ids: string[];
    byId: Map<string, TreeNode>;
    /** Topic currently in the right pane. */
    active: string | null;
    onopen: (id: string, e: MouseEvent) => void;
  } = $props();
</script>

<div class="recent">
  {#each ids as id (id)}
    {@const n = byId.get(id)}
    {#if n}
      <button
        class:active={id === active}
        title="{n.title || 'Untitled'} — click: open on left · Shift-click: open on right"
        onclick={(e) => onopen(id, e)}>{n.title || "Untitled"}</button
      >
    {/if}
  {:else}
    <span class="hint">Shift-click a topic to open it on the right; it will appear here.</span>
  {/each}
</div>

<style>
  .recent {
    display: flex;
    align-items: stretch;
    gap: 1px;
    min-width: 0;
    flex: 1;
    overflow: hidden;
  }
  button {
    border: none;
    border-top: 2px solid transparent;
    padding: 0 0.8rem;
    max-width: 14rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--fg-muted);
  }
  button:hover { color: var(--fg); }
  button.active {
    color: var(--fg);
    border-top-color: var(--accent);
    background: var(--bg-alt);
  }
  .hint {
    align-self: center;
    color: var(--fg-muted);
    font-size: 0.9em;
    padding: 0 0.3rem;
  }
</style>
