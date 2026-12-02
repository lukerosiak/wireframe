<script lang="ts">
  // Syncthing conflict copies waiting to be resolved. One appears when both
  // machines changed the same topic before syncing; Syncthing keeps the
  // loser beside the file and leaves the choice to us.
  import { listConflicts, readConflict, resolveConflict, type Conflict, type Topic } from "$lib/api";
  import { ensureLoaded, getDoc } from "$lib/docs.svelte";
  import { changedCount } from "$lib/diff";
  import Compare from "./Compare.svelte";

  let { onclose, onresolved }: { onclose: () => void; onresolved: () => void } = $props();

  let conflicts = $state<Conflict[]>([]);
  let comparing = $state<{ conflict: Conflict; theirs: Topic } | null>(null);
  let error = $state("");
  let busy = $state("");

  async function load() {
    try {
      conflicts = await listConflicts();
      await ensureLoaded(conflicts.filter((c) => c.live).map((c) => c.id));
      error = "";
    } catch (e) {
      error = String(e);
    }
  }

  $effect(() => {
    load();
  });

  /** Syncthing's `20261126-054500` as something readable. */
  function when(stamp: string) {
    const m = /^(\d{4})(\d{2})(\d{2})-(\d{2})(\d{2})(\d{2})$/.exec(stamp);
    return m ? `${m[1]}-${m[2]}-${m[3]} ${m[4]}:${m[5]}` : stamp;
  }

  function summary(c: Conflict) {
    if (!c.live) return "the topic itself is gone here";
    const mine = getDoc(c.id);
    if (!mine.loaded) return "";
    const n = comparedLines.get(c.file);
    return n === undefined ? "" : n === 0 ? "identical to this machine's copy" : `${n} line${n > 1 ? "s" : ""} differ`;
  }

  // Line counts need the other copy's text, so they fill in as it loads.
  let comparedLines = $state(new Map<string, number>());
  $effect(() => {
    for (const c of conflicts) {
      if (!c.live || comparedLines.has(c.file)) continue;
      readConflict(c.file)
        .then((t) => {
          comparedLines = new Map(comparedLines).set(c.file, changedCount(getDoc(c.id).body, t.body));
        })
        .catch(() => {});
    }
  });

  async function resolve(c: Conflict, takeTheirs: boolean) {
    busy = c.file;
    try {
      await resolveConflict(c.file, takeTheirs);
      comparing = null;
      await load();
      onresolved();
    } catch (e) {
      error = String(e);
    }
    busy = "";
  }

  async function compare(c: Conflict) {
    try {
      comparing = { conflict: c, theirs: await readConflict(c.file) };
    } catch (e) {
      error = String(e);
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<div class="backdrop" role="presentation" onclick={onclose}>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-label="Sync conflicts"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.key === "Escape" && onclose()}
  >
    <div class="head">
      <span class="what">Sync conflicts</span>
      <span class="sub">Both machines changed these topics before syncing.</span>
    </div>

    {#if error}<p class="error">{error}</p>{/if}

    <ul class="list">
      {#each conflicts as c (c.file)}
        <li>
          <div class="about">
            <span class="title">{c.title || "Untitled"}</span>
            <span class="meta">{when(c.stamp)}{summary(c) ? ` · ${summary(c)}` : ""}</span>
          </div>
          <div class="actions">
            {#if c.live}
              <button disabled={busy === c.file} onclick={() => compare(c)}>Compare…</button>
              <button disabled={busy === c.file} onclick={() => resolve(c, false)}>Keep mine</button>
            {/if}
            <button disabled={busy === c.file} onclick={() => resolve(c, true)}>
              {c.live ? "Take theirs" : "Restore it"}
            </button>
          </div>
        </li>
      {:else}
        <li class="none">Nothing to resolve.</li>
      {/each}
    </ul>

    <div class="buttons">
      <p class="hint">Whichever version you drop is kept in the topic's history.</p>
      <button onclick={onclose}>Close</button>
    </div>
  </div>
</div>

{#if comparing}
  {@const c = comparing.conflict}
  <Compare
    label="Conflict copy"
    mine={{ title: getDoc(c.id).title, body: getDoc(c.id).body }}
    theirs={{ title: comparing.theirs.title, body: comparing.theirs.body }}
    onkeepmine={() => resolve(c, false)}
    onkeeptheirs={() => resolve(c, true)}
    onclose={() => (comparing = null)}
  />
{/if}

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
    width: 52rem;
    max-width: 92vw;
    max-height: 70vh;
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
    flex-wrap: wrap;
  }
  .what { font-weight: 600; }
  .sub { color: var(--fg-muted); font-size: 0.8em; }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: 4px;
  }
  .list li {
    display: flex;
    align-items: center;
    gap: 1ch;
    padding: 0.5rem 0.7rem;
    border-bottom: 1px solid var(--border);
  }
  .list li:last-child { border-bottom: none; }
  .about {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
  }
  .title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta { color: var(--fg-muted); font-size: 0.75em; }
  .actions {
    display: flex;
    gap: 0.4ch;
    flex-shrink: 0;
  }
  button {
    font: inherit;
    font-size: 0.85em;
    border: 1px solid var(--border);
    background: var(--bg-alt);
    color: var(--fg);
    border-radius: 3px;
    padding: 0.15rem 0.7rem;
    cursor: pointer;
  }
  button:hover:not(:disabled) { border-color: var(--accent); }
  button:disabled { opacity: 0.5; cursor: default; }
  .none {
    color: var(--fg-muted);
    font-size: 0.85em;
    justify-content: center;
  }
  .error { color: #c0392b; margin: 0; font-size: 0.85em; }
  .buttons {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 0.8ch;
  }
  .hint {
    margin: 0 auto 0 0;
    font-size: 0.75em;
    color: var(--fg-muted);
  }
</style>
