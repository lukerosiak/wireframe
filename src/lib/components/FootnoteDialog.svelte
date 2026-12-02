<script lang="ts">
  // A topic's footnote, edited in a modal so it's reachable from anywhere in
  // a long topic (the marker may be far from the definitions at the end).
  // Definitions live in the body as `[^n]: text` lines; this is the only
  // place they're edited.
  import { tick } from "svelte";
  import type { TopicDoc } from "$lib/docs.svelte";
  import { definitionText, footnoteList, removeFootnote, setDefinition } from "$lib/footnotes";

  let {
    doc,
    number,
    onpick,
    onclose,
  }: {
    doc: TopicDoc;
    number: string;
    /** Switch to another footnote of the same topic. */
    onpick: (number: string) => void;
    onclose: () => void;
  } = $props();

  const notes = $derived(footnoteList(doc.body));
  const text = $derived(definitionText(doc.body, number));
  let box = $state<HTMLTextAreaElement>();

  // Focus (and put the cursor at the end) whenever the shown footnote changes.
  $effect(() => {
    const n = number;
    tick().then(() => {
      if (!box) return;
      box.focus();
      box.setSelectionRange(box.value.length, box.value.length);
    });
    return () => void n;
  });

  function remove() {
    doc.edit({ body: removeFootnote(doc.body, number) });
    onclose();
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      onclose();
    } else if (e.key === "Enter" && !e.shiftKey) {
      // Enter closes; Shift-Enter makes a new line inside the note.
      e.preventDefault();
      onclose();
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<div class="backdrop" role="presentation" onclick={onclose}>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-label="Footnote {number}"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
  >
    <div class="head">
      <span class="what">Footnote {number}</span>
      <span class="topic">{doc.title || "Untitled"}</span>
    </div>
    <textarea
      bind:this={box}
      value={text}
      rows="12"
      placeholder="Source, citation or note"
      oninput={(e) => doc.edit({ body: setDefinition(doc.body, number, e.currentTarget.value) })}
      onkeydown={keydown}
    ></textarea>
    {#if notes.length > 1}
      <div class="others">
        {#each notes as n (n.number)}
          <button class:current={n.number === number} onclick={() => onpick(n.number)} title={n.text || "Empty"}>
            {n.number}
          </button>
        {/each}
      </div>
    {/if}
    <div class="buttons">
      <button class="remove" onclick={remove}>Remove</button>
      <button class="primary" onclick={onclose}>Done</button>
    </div>
    <p class="hint">Enter to close · Shift-Enter for a new line</p>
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
    z-index: 200;
  }
  .dialog {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    width: 52rem;
    max-width: 92vw;
    padding: 1.4rem;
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
  textarea {
    font: inherit;
    color: var(--fg);
    background: var(--bg-alt);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 0.5rem;
    resize: vertical;
  }
  textarea:focus { outline: 1px solid var(--accent); }
  .others {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4ch;
  }
  .others button {
    font: inherit;
    font-size: 0.8em;
    min-width: 2ch;
    border: 1px solid var(--border);
    border-radius: 3px;
    background: var(--bg-alt);
    color: var(--fg-muted);
    cursor: pointer;
    padding: 0.1rem 0.4rem;
  }
  .others button.current {
    border-color: var(--accent);
    color: var(--accent);
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 0.8ch;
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
  .buttons .remove { color: var(--fg-muted); margin-right: auto; }
  .buttons .remove:hover { color: #c0392b; }
  .buttons .primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--bg);
  }
  .hint {
    margin: 0;
    font-size: 0.75em;
    color: var(--fg-muted);
    text-align: right;
  }
</style>
