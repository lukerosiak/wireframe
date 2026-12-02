<script lang="ts">
  // A topic's revisions. Snapshots are written after a save, at most one
  // every 10 minutes, and thinned out as they age (see ARCHITECTURE.md →
  // "Saving"). Restoring one keeps the current version as a revision too, so
  // nothing in here is a one-way door.
  import { historyList, historyRead, historyRestore, type Revision, type Topic } from "$lib/api";
  import { getDoc } from "$lib/docs.svelte";
  import { fullTime, timeAgo } from "$lib/time";

  let { id, onclose, onrestored }: { id: string; onclose: () => void; onrestored: () => void } = $props();

  const doc = $derived(getDoc(id));
  let revisions = $state<Revision[]>([]);
  let picked = $state<string | null>(null);
  let preview = $state<Topic | null>(null);
  let error = $state("");
  let busy = $state(false);

  $effect(() => {
    historyList(id)
      .then((r) => {
        revisions = r;
        picked ??= r[0]?.stamp ?? null;
      })
      .catch((e) => (error = String(e)));
  });

  $effect(() => {
    const stamp = picked;
    if (!stamp) return;
    historyRead(id, stamp)
      .then((t) => (preview = t))
      .catch((e) => (error = String(e)));
  });

  async function restore() {
    if (!picked) return;
    busy = true;
    try {
      const t = await historyRestore(id, picked);
      getDoc(id).apply(t);
      onrestored();
      onclose();
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<div class="backdrop" role="presentation" onclick={onclose}>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-label="History of {doc.title || 'Untitled'}"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.key === "Escape" && onclose()}
  >
    <div class="head">
      <span class="what">History</span>
      <span class="topic">{doc.title || "Untitled"}</span>
    </div>

    {#if error}
      <p class="error">{error}</p>
    {/if}

    <div class="body">
      <ul class="list">
        {#each revisions as r (r.stamp)}
          <li>
            <button class:current={r.stamp === picked} onclick={() => (picked = r.stamp)} title={fullTime(r.stamp)}>
              <span class="when">{timeAgo(r.stamp)}</span>
              <span class="size">{r.size} bytes</span>
            </button>
          </li>
        {:else}
          <li class="none">No revisions yet. One is kept every 10 minutes while a topic is edited.</li>
        {/each}
      </ul>
      <div class="preview">
        {#if preview}
          <p class="title">{preview.title || "Untitled"}</p>
          <pre>{preview.body}</pre>
        {:else if revisions.length}
          <p class="none">Loading…</p>
        {/if}
      </div>
    </div>

    <div class="buttons">
      <span class="hint">{picked ? fullTime(picked) : ""}</span>
      <button onclick={onclose}>Close</button>
      <button class="primary" disabled={!picked || busy} onclick={restore}>Restore this version</button>
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: color-mix(in srgb, black 35%, transparent);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 250;
  }
  .dialog {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    width: 62rem;
    max-width: 92vw;
    height: 70vh;
    padding: 1.2rem;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 8px 30px color-mix(in srgb, black 25%, transparent);
    font-family: var(--font-mono);
  }
  .head {
    display: flex;
    align-items: baseline;
    gap: 0.8ch;
  }
  .what { font-weight: 600; }
  .topic {
    color: var(--fg-muted);
    font-size: 0.85em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .body {
    display: flex;
    gap: 1rem;
    flex: 1;
    min-height: 0;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    width: 16rem;
    flex-shrink: 0;
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: 4px;
  }
  .list button {
    display: flex;
    flex-direction: column;
    width: 100%;
    text-align: left;
    font: inherit;
    font-size: 0.85em;
    background: none;
    border: none;
    color: var(--fg);
    cursor: pointer;
    padding: 0.4rem 0.6rem;
  }
  .list button.current { background: var(--bg-alt); }
  .list .size { color: var(--fg-muted); font-size: 0.85em; }
  .preview {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 0.6rem 0.8rem;
    background: var(--bg-alt);
  }
  .preview .title {
    margin: 0 0 0.6rem;
    font-weight: 600;
  }
  .preview pre {
    margin: 0;
    font: inherit;
    white-space: pre-wrap;
    word-break: break-word;
    color: var(--fg-muted);
  }
  .none {
    color: var(--fg-muted);
    font-size: 0.85em;
    padding: 0.6rem;
    margin: 0;
  }
  .error { color: #c0392b; margin: 0; font-size: 0.85em; }
  .buttons {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 0.8ch;
  }
  .buttons .hint {
    margin-right: auto;
    color: var(--fg-muted);
    font-size: 0.75em;
  }
  .buttons button {
    font: inherit;
    border: 1px solid var(--border);
    background: var(--bg-alt);
    color: var(--fg);
    border-radius: 4px;
    padding: 0.3rem 0.9rem;
    cursor: pointer;
  }
  .buttons .primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--bg);
  }
  .buttons .primary:disabled { opacity: 0.5; cursor: default; }
</style>
