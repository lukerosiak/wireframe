<script lang="ts">
  // Export a topic and its sub-topics as one document. Headings are rebuilt
  // from depth, which is the inverse of the `#` gesture that made them
  // separate topics. See ARCHITECTURE.md → "Export".
  import {
    exportFormats,
    exportTopic,
    pickSaveFile,
    revealExport,
    type ExportFormat,
    type RefMode,
  } from "$lib/api";
  import { tree } from "$lib/outline.svelte";

  let { id, onclose }: { id: string; onclose: () => void } = $props();

  const REFS: { key: RefMode; label: string; about: string }[] = [
    { key: "inline", label: "Inline", about: "quote the referenced topic where it's referenced" },
    { key: "list", label: "Name them", about: "a “See: …” line" },
    { key: "omit", label: "Leave out", about: "no trace of references" },
  ];

  const node = $derived(tree.byId.get(id));
  /** The topic plus everything under it, which is what gets exported. */
  const count = $derived.by(() => {
    let n = 0;
    const walk = (nodeId: string) => {
      n++;
      for (const kid of tree.byId.get(nodeId)?.children ?? []) walk(kid.id);
    };
    walk(id);
    return n;
  });

  let formats = $state<ExportFormat[]>([]);
  let format = $state("md");
  let refs = $state<RefMode>("list");
  let busy = $state(false);
  let error = $state("");
  let done = $state<string | null>(null);

  $effect(() => {
    exportFormats()
      .then((f) => (formats = f))
      .catch((e) => (error = String(e)));
  });

  const chosen = $derived(formats.find((f) => f.key === format));

  /** A file name from the topic's title: "Shell company filings.docx". */
  function suggestedName(extension: string) {
    const base = (node?.title || "Untitled").replace(/[\\/:*?"<>|]/g, "-").slice(0, 80);
    return `${base}.${extension}`;
  }

  async function run() {
    if (!chosen) return;
    error = "";
    busy = true;
    try {
      // Asking where to put it can fail too (a missing permission, a
      // portal that isn't running), and silence would look like nothing
      // happened at all.
      const dest = await pickSaveFile(suggestedName(chosen.extension), chosen.extension);
      if (dest) done = await exportTopic(id, format, refs, dest);
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<div class="backdrop" role="presentation" onclick={onclose}>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-label="Export"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.key === "Escape" && onclose()}
  >
    <div class="head">
      <span class="what">Export</span>
      <span class="topic">{node?.title || "Untitled"} · {count} topic{count > 1 ? "s" : ""}</span>
    </div>

    <div class="field">
      <span class="label">Format</span>
      <div class="chips">
        {#each formats as f (f.key)}
          <button
            class:current={format === f.key}
            disabled={!f.available}
            title={f.available ? "" : `Needs ${f.needs}`}
            onclick={() => (format = f.key)}>{f.label}</button
          >
        {/each}
      </div>
    </div>
    {#if chosen && !chosen.available}
      <p class="note">{chosen.label} needs {chosen.needs}.</p>
    {/if}

    <div class="field">
      <span class="label">References</span>
      <div class="chips">
        {#each REFS as r (r.key)}
          <button class:current={refs === r.key} title={r.about} onclick={() => (refs = r.key)}>{r.label}</button>
        {/each}
      </div>
    </div>
    <p class="note">{REFS.find((r) => r.key === refs)?.about}. Footnotes and images come through either way.</p>

    {#if error}<p class="error">{error}</p>{/if}
    {#if done}
      <p class="done">
        Written to {done}
        <button class="link" onclick={() => revealExport(done!).catch((e) => (error = String(e)))}>Show it</button>
      </p>
    {/if}

    <div class="buttons">
      <button onclick={onclose}>Close</button>
      <button class="primary" disabled={busy || !chosen?.available} onclick={run}>
        {busy ? "Exporting…" : "Export…"}
      </button>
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
    width: 40rem;
    max-width: 92vw;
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
    min-width: 0;
  }
  .what { font-weight: 600; }
  .topic {
    color: var(--fg-muted);
    font-size: 0.85em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .field {
    display: flex;
    align-items: center;
    gap: 1ch;
  }
  .label {
    width: 7rem;
    flex-shrink: 0;
    color: var(--fg-muted);
    font-size: 0.85em;
  }
  .chips {
    display: flex;
    gap: 0.4ch;
    flex-wrap: wrap;
  }
  .chips button {
    font: inherit;
    font-size: 0.85em;
    border: 1px solid var(--border);
    border-radius: 3px;
    background: var(--bg-alt);
    color: var(--fg-muted);
    cursor: pointer;
    padding: 0.1rem 0.7rem;
  }
  .chips button.current {
    border-color: var(--accent);
    color: var(--accent);
  }
  .chips button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .note {
    margin: 0;
    font-size: 0.75em;
    color: var(--fg-muted);
  }
  .error { color: #c0392b; margin: 0; font-size: 0.85em; }
  .done {
    margin: 0;
    font-size: 0.8em;
    word-break: break-all;
  }
  .link {
    font: inherit;
    border: none;
    background: none;
    color: var(--accent);
    cursor: pointer;
    padding: 0 0.4ch;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 0.8ch;
    margin-top: 0.2rem;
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
