<script lang="ts">
  // Full-text search over topics and the extracted text of documents.
  // Opened with Cmd/Ctrl-G or `/`; the list is driven entirely from the
  // keyboard, since that's how it's used while writing.
  import { tick } from "svelte";
  import { search, type Hit, type SearchScope } from "$lib/api";
  import { excerptParts } from "$lib/search";
  import { tree } from "$lib/outline.svelte";

  let {
    current,
    onopen,
    onclose,
  }: {
    /** The topic open on the left, for the "Under current topic" filter. */
    current: string | null;
    /** `right` is Shift-Enter / Shift-click. */
    onopen: (id: string, right: boolean, query: string) => void;
    onclose: () => void;
  } = $props();

  const SCOPES: { key: SearchScope; label: string }[] = [
    { key: "all", label: "All" },
    { key: "topics", label: "Topics" },
    { key: "documents", label: "Documents" },
    { key: "under", label: "Under current topic" },
  ];

  let query = $state("");
  let scope = $state<SearchScope>("all");
  let hits = $state<Hit[]>([]);
  let active = $state(0);
  let error = $state("");
  let box = $state<HTMLInputElement>();
  let list = $state<HTMLUListElement>();
  /** Bumped per keystroke so a slow search can't overwrite a newer one. */
  let seq = 0;

  $effect(() => {
    box?.focus();
  });

  // Search as you type. A short debounce keeps a fast typist from queueing a
  // query per keystroke; the vault is local, so it can stay short.
  $effect(() => {
    const [q, s] = [query, scope];
    const mine = ++seq;
    if (!q.trim()) {
      hits = [];
      error = "";
      return;
    }
    const t = setTimeout(async () => {
      try {
        const found = await search(q, s, current);
        if (mine !== seq) return; // a newer keystroke won
        hits = found;
        active = 0;
        error = "";
      } catch (e) {
        if (mine === seq) error = String(e);
      }
    }, 80);
    return () => clearTimeout(t);
  });

  /** Where a hit sits in the tree, e.g. "Documents / Court filings". */
  function where(id: string): string {
    const parts: string[] = [];
    let node = tree.byId.get(id)?.parent;
    while (node) {
      const n = tree.byId.get(node);
      if (!n) break;
      parts.unshift(n.title || "Untitled");
      node = n.parent;
    }
    return parts.join(" / ");
  }

  async function move(by: number) {
    if (!hits.length) return;
    active = (active + by + hits.length) % hits.length;
    await tick();
    list?.querySelector<HTMLElement>(".hit.active")?.scrollIntoView({ block: "nearest" });
  }

  function choose(i: number, right: boolean) {
    const hit = hits[i];
    if (hit) onopen(hit.id, right, query);
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      onclose();
    } else if (e.key === "ArrowDown" || (e.key === "n" && e.ctrlKey)) {
      e.preventDefault();
      move(1);
    } else if (e.key === "ArrowUp" || (e.key === "p" && e.ctrlKey)) {
      e.preventDefault();
      move(-1);
    } else if (e.key === "Tab") {
      // Tab cycles the filters, so the hands stay on the keyboard.
      e.preventDefault();
      const i = SCOPES.findIndex((s) => s.key === scope);
      scope = SCOPES[(i + (e.shiftKey ? -1 : 1) + SCOPES.length) % SCOPES.length].key;
    } else if (e.key === "Enter") {
      e.preventDefault();
      choose(active, e.shiftKey);
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<div class="backdrop" role="presentation" onclick={onclose}>
  <div
    class="panel"
    role="dialog"
    aria-modal="true"
    aria-label="Search"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
  >
    <input
      bind:this={box}
      bind:value={query}
      type="text"
      placeholder="Search topics and documents"
      spellcheck="false"
      autocomplete="off"
      onkeydown={keydown}
    />
    <div class="scopes">
      {#each SCOPES as s (s.key)}
        <button
          class:current={scope === s.key}
          disabled={s.key === "under" && !current}
          title={s.key === "under" && !current ? "Open a topic first" : ""}
          onclick={() => {
            scope = s.key;
            box?.focus();
          }}>{s.label}</button
        >
      {/each}
    </div>

    {#if error}
      <p class="note error">{error}</p>
    {:else if !query.trim()}
      <p class="note">Type to search titles, bodies and document text.</p>
    {:else if !hits.length}
      <p class="note">No matches.</p>
    {:else}
      <ul bind:this={list} class="hits">
        {#each hits as hit, i (hit.id)}
          <li>
            <button
              class="hit"
              class:active={i === active}
              onmousemove={() => (active = i)}
              onclick={(e) => choose(i, e.shiftKey)}
            >
              <span class="line">
                {#if hit.kind === "document"}<span class="icon" aria-hidden="true">▤</span>{/if}
                <span class="title">{hit.title || "Untitled"}</span>
                <span class="where">{where(hit.id)}</span>
              </span>
              <span class="excerpt">
                {#each excerptParts(hit.excerpt) as part}{#if part.hit}<mark>{part.text}</mark
                    >{:else}{part.text}{/if}{/each}
              </span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    <p class="hint">↑↓ move · Tab filter · Enter opens left · Shift-Enter opens right · Esc closes</p>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: color-mix(in srgb, black 35%, transparent);
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding-top: 12vh;
    z-index: 300;
  }
  .panel {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    width: 56rem;
    max-width: 92vw;
    padding: 1rem 1.2rem;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 8px 30px color-mix(in srgb, black 25%, transparent);
    font-family: var(--font-mono);
  }
  input {
    font: inherit;
    font-size: 1.1em;
    color: var(--fg);
    background: var(--bg-alt);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 0.5rem 0.7rem;
  }
  input:focus { outline: 1px solid var(--accent); }
  .scopes {
    display: flex;
    gap: 0.4ch;
    flex-wrap: wrap;
  }
  .scopes button {
    font: inherit;
    font-size: 0.8em;
    border: 1px solid var(--border);
    border-radius: 3px;
    background: var(--bg-alt);
    color: var(--fg-muted);
    cursor: pointer;
    padding: 0.1rem 0.6rem;
  }
  .scopes button.current {
    border-color: var(--accent);
    color: var(--accent);
  }
  .scopes button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .hits {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 52vh;
    overflow-y: auto;
  }
  .hit {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    width: 100%;
    text-align: left;
    font: inherit;
    background: none;
    border: none;
    border-radius: 4px;
    color: var(--fg);
    cursor: pointer;
    padding: 0.35rem 0.5rem;
  }
  .hit.active { background: var(--bg-alt); }
  .line {
    display: flex;
    align-items: baseline;
    gap: 0.8ch;
    overflow: hidden;
  }
  .icon { color: var(--fg-muted); }
  .title {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .where {
    color: var(--fg-muted);
    font-size: 0.75em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .excerpt {
    color: var(--fg-muted);
    font-size: 0.85em;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    white-space: pre-wrap;
  }
  mark {
    background: color-mix(in srgb, var(--accent) 30%, transparent);
    color: var(--fg);
    border-radius: 2px;
  }
  .note {
    margin: 0.2rem 0;
    color: var(--fg-muted);
    font-size: 0.85em;
  }
  .note.error { color: #c0392b; }
  .hint {
    margin: 0;
    font-size: 0.75em;
    color: var(--fg-muted);
    text-align: right;
  }
</style>
