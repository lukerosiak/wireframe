<script lang="ts" module>
  // Cache data: URLs by path so the same image isn't re-read from disk every
  // time its card mounts (e.g. the same topic open in both panes).
  const cache = new Map<string, Promise<string>>();
  function load(path: string): Promise<string> {
    let p = cache.get(path);
    if (!p) cache.set(path, (p = readImage(path).catch((e) => (cache.delete(path), Promise.reject(e)))));
    return p;
  }
</script>

<script lang="ts">
  // A pasted/dropped image, shown in place of its Markdown image line: a
  // thumbnail with title/source, click-to-enlarge, and Open / Reveal actions.
  import { isMac, openImage, revealImage, readImage } from "$lib/api";
  import { openUrl } from "@tauri-apps/plugin-opener";

  let { title, path, source, onremove }: { title: string; path: string; source: string; onremove?: () => void } =
    $props();

  /**
   * A source that is just a URL makes the caption a link to it, rather than
   * printing the title and the URL side by side.
   */
  const sourceUrl = $derived.by(() => {
    const t = source.trim();
    if (/^https?:\/\/\S+$/i.test(t)) return t;
    if (/^www\.\S+\.\S+$/i.test(t)) return `https://${t}`;
    return null;
  });

  function hostOf(url: string) {
    try {
      return new URL(url).hostname;
    } catch {
      return url;
    }
  }

  function openSource(e: MouseEvent) {
    e.preventDefault();
    if (sourceUrl) openUrl(sourceUrl).catch((err) => console.error("wireframe: open source", err));
  }

  let src = $state<string | null>(null);
  let failed = $state(false);
  let expanded = $state(false);

  $effect(() => {
    src = null;
    failed = false;
    load(path)
      .then((d) => (src = d))
      .catch(() => (failed = true));
  });
</script>

<figure class="image">
  <div class="thumb" class:failed>
    {#if src}
      <button class="open" onclick={() => (expanded = true)} aria-label="Enlarge {title || 'image'}">
        <img {src} alt={title} />
      </button>
    {:else if failed}
      <span class="missing">Image not found</span>
    {:else}
      <span class="loading">Loading…</span>
    {/if}
  </div>
  <figcaption>
    {#if sourceUrl}
      <a class="title link" href={sourceUrl} title="Source: {sourceUrl}" onclick={openSource}
        >{title || hostOf(sourceUrl)}</a
      >
    {:else}
      <span class="title">{title || "Untitled image"}</span>
      {#if source}<span class="source">{source}</span>{/if}
    {/if}
    <span class="actions">
      <button onclick={() => openImage(path)}>Open</button>
      <button onclick={() => revealImage(path)}>Reveal in {isMac ? "Finder" : "Files"}</button>
      {#if onremove}<button class="remove" onclick={onremove}>Remove</button>{/if}
    </span>
  </figcaption>
</figure>

{#if expanded && src}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <div class="lightbox" role="dialog" aria-modal="true" tabindex="-1" onclick={() => (expanded = false)}>
    <img {src} alt={title} />
  </div>
{/if}

<svelte:window
  onkeydown={(e) => {
    if (expanded && e.key === "Escape") expanded = false;
  }}
/>

<style>
  .image {
    margin: 0.3rem 0;
    font-family: var(--font-mono);
  }
  .thumb {
    display: inline-block;
    max-width: min(28rem, 100%);
  }
  .thumb.failed { color: var(--fg-muted); font-style: italic; }
  .open {
    display: block;
    padding: 0;
    border: 1px solid var(--border);
    background: var(--bg-alt);
    cursor: zoom-in;
    line-height: 0;
  }
  img { max-width: 100%; max-height: 16rem; display: block; }
  .loading, .missing { font-size: 0.9em; color: var(--fg-muted); }
  figcaption {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.6ch;
    margin-top: 0.25rem;
    font-size: 0.85em;
  }
  .title { font-weight: 600; }
  .link {
    color: var(--fg);
    text-decoration: underline;
    text-decoration-color: color-mix(in srgb, var(--accent) 45%, transparent);
    text-underline-offset: 3px;
    cursor: pointer;
  }
  .link:hover { color: var(--accent); }
  .source { color: var(--fg-muted); }
  .actions {
    display: flex;
    gap: 0.8ch;
    margin-left: auto;
    visibility: hidden;
  }
  .image:hover .actions { visibility: visible; }
  .actions button {
    font: inherit;
    font-size: 0.95em;
    border: none;
    background: none;
    padding: 0;
    color: var(--accent);
    cursor: pointer;
    text-decoration: underline;
    text-decoration-color: color-mix(in srgb, var(--accent) 45%, transparent);
  }
  .actions .remove { color: var(--fg-muted); }
  .lightbox {
    position: fixed;
    inset: 0;
    background: color-mix(in srgb, black 70%, transparent);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: zoom-out;
    z-index: 100;
  }
  .lightbox img { max-width: 92vw; max-height: 92vh; }
</style>
