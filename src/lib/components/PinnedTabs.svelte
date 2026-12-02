<script lang="ts">
  // Bottom bar: topics pinned there on purpose, so the handful you keep
  // coming back to in an investigation stay one click away. Unlike the
  // recent tabs beside them, these only change when you say so.
  import type { TreeNode } from "$lib/tree";

  let {
    ids,
    byId,
    active,
    onopen,
    onunpin,
  }: {
    ids: string[];
    byId: Map<string, TreeNode>;
    /** Topic currently in the left pane. */
    active: string | null;
    onopen: (id: string, e: MouseEvent) => void;
    onunpin: (id: string) => void;
  } = $props();
</script>

{#if ids.length}
  <div class="pinned">
    {#each ids as id (id)}
      {@const n = byId.get(id)}
      {#if n}
        <span class="tab" class:active={id === active}>
          <button
            class="open"
            title="{n.title || 'Untitled'} — click: open on left · Shift-click: open on right"
            onclick={(e) => onopen(id, e)}
          >
            <span class="icon" aria-hidden="true">◆</span>{n.title || "Untitled"}
          </button>
          <button class="unpin" title="Unpin" aria-label="Unpin {n.title || 'Untitled'}" onclick={() => onunpin(id)}
            >×</button
          >
        </span>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .pinned {
    display: flex;
    align-items: stretch;
    gap: 1px;
    min-width: 0;
    flex-shrink: 0;
    max-width: 50%;
    border-right: 1px solid var(--border);
    margin-right: 1px;
  }
  .tab {
    display: flex;
    align-items: stretch;
    border-top: 2px solid transparent;
  }
  .tab.active {
    border-top-color: var(--accent);
    background: var(--bg-alt);
  }
  button {
    border: none;
    padding: 0 0.3rem 0 0.6rem;
    color: var(--fg-muted);
    white-space: nowrap;
  }
  .open {
    max-width: 12rem;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .icon {
    font-size: 0.7em;
    margin-right: 0.6ch;
    color: var(--accent);
  }
  .unpin {
    padding: 0 0.5rem 0 0.2rem;
    opacity: 0;
  }
  .tab:hover .unpin { opacity: 1; }
  button:hover { color: var(--fg); }
  .tab.active .open { color: var(--fg); }
</style>
