<script lang="ts">
  // A document: a file the user dropped into `wireframe/docs/`. Shown as an
  // icon plus its file name, with the extracted text available underneath.
  // Used both for a `@doc(id)` line and for a document's own block.
  import { documentText, isMac, ocrDocument, openDocument, revealDocument } from "$lib/api";
  import { tree } from "$lib/outline.svelte";

  let { id, onremove, expandable = true }: { id: string; onremove?: () => void; expandable?: boolean } = $props();

  const node = $derived(tree.byId.get(id));
  let expanded = $state(false);
  let text = $state<string | null>(null);
  let loading = $state(false);
  let error = $state("");

  async function load() {
    loading = true;
    try {
      text = await documentText(id);
      error = "";
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }

  $effect(() => {
    if (expanded && text === null && !loading) load();
  });

  async function ocr() {
    loading = true;
    try {
      await ocrDocument(id);
      text = await documentText(id);
      error = text ? "" : "Nothing could be read from this file.";
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }

  function act(f: (id: string) => Promise<unknown>) {
    f(id).catch((e) => (error = String(e)));
  }
</script>

<div class="doc" class:missing={!node}>
  <div class="row">
    {#if expandable && node}
      <button class="disclosure" aria-label={expanded ? "Collapse" : "Expand"} onclick={() => (expanded = !expanded)}
        >{expanded ? "▾" : "▸"}</button
      >
    {:else}
      <span class="disclosure"></span>
    {/if}
    <span class="icon" aria-hidden="true">▤</span>
    {#if node}
      <button class="name" title="Open in the default app" onclick={() => act(openDocument)}>{node.title}</button>
      <span class="actions">
        <button onclick={() => act(revealDocument)}>Reveal in {isMac ? "Finder" : "Files"}</button>
        {#if onremove}<button onclick={onremove}>Remove</button>{/if}
      </span>
    {:else}
      <span class="name gone" title={id}>missing document</span>
    {/if}
  </div>
  {#if error}<p class="error">{error}</p>{/if}
  {#if expanded && node}
    <div class="inner">
      {#if loading}
        <p class="note">Reading…</p>
      {:else if text?.trim()}
        <pre class="text">{text}</pre>
      {:else}
        <p class="note">
          No text has been extracted from this file.
          <button class="link" onclick={ocr}>Run OCR</button>
        </p>
      {/if}
    </div>
  {/if}
</div>

<style>
  .doc {
    font-family: var(--font-mono);
    margin: 0.15rem 0;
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
    flex-shrink: 0;
    color: var(--fg-muted);
    font-size: 0.8em;
  }
  .icon { color: var(--accent); flex-shrink: 0; }
  .name {
    font-weight: 600;
    text-align: left;
    text-decoration: underline;
    text-decoration-color: color-mix(in srgb, var(--accent) 45%, transparent);
    text-underline-offset: 3px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .name:hover { color: var(--accent); }
  .gone {
    font-weight: 400;
    font-style: italic;
    color: var(--fg-muted);
    text-decoration: line-through;
    cursor: help;
  }
  .actions {
    display: flex;
    gap: 0.8ch;
    margin-left: auto;
    font-size: 0.85em;
    visibility: hidden;
  }
  .actions button { color: var(--fg-muted); }
  .actions button:hover { color: var(--fg); }
  .row:hover .actions { visibility: visible; }
  .inner {
    margin: 0.2rem 0 0.4rem 0.6ch;
    padding-left: 1.4ch;
    border-left: 1px solid var(--border);
  }
  .text {
    margin: 0.2rem 0;
    max-height: 22rem;
    overflow: auto;
    white-space: pre-wrap;
    font: inherit;
    font-size: 0.9em;
    color: var(--fg-muted);
  }
  .note { margin: 0.2rem 0; color: var(--fg-muted); font-style: italic; font-size: 0.9em; }
  .link { color: var(--accent); text-decoration: underline; }
  .error { color: #c0392b; font-size: 0.85em; margin: 0.2rem 0; }
</style>
