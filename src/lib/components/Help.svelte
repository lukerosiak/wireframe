<script lang="ts">
  // Every keyboard shortcut and mouse gesture, from the Help button at the
  // bottom of the outline. Keep this in step with the handlers: Shell
  // (global keys), Editor and editor/formatting.ts (in a body), Block
  // (titles), Search, FindBar and Outline (dragging).
  import { isMac } from "$lib/api";

  let { onclose }: { onclose: () => void } = $props();

  const mod = isMac ? "⌘" : "Ctrl";
  const alt = isMac ? "⌥" : "Alt";
  const k = (...keys: string[]) => keys.join(isMac ? "" : "+");
  /** On a Mac the Ctrl versions of some shortcuts work too. */
  const orCtrl = (key: string) => (isMac ? ` or Ctrl${key}` : "");

  const sections: { title: string; rows: [string, string][] }[] = [
    {
      title: "Anywhere",
      rows: [
        [k(mod, "G") + orCtrl("G") + ", or / outside a text field", "Search everything"],
        [k(mod, "F") + orCtrl("F"), "Find in the current pane"],
        [`${k(mod, "\\")}, or Shift→ outside a text field`, "Show or hide the outline"],
        [k(mod, "S"), "Save now (saving is automatic)"],
        [k(mod, "T"), "Open the tutorial"],
        ["Escape", "Close a dialog, or cancel a drag"],
      ],
    },
    {
      title: "Writing",
      rows: [
        [k(mod, "B") + orCtrl("B"), "Bold on or off (selection, or the word at the cursor)"],
        [k(mod, "I") + orCtrl("I"), "Italic on or off"],
        [k(mod, "K") + orCtrl("K"), "Make the selection a link (in a link: edit or remove it)"],
        ["Enter in the middle of a title", "End the title there; the rest goes to the text"],
        ["# then Space, at the start of a line", "Split here: the rest becomes a new topic (## a sub-topic…)"],
        ["[ ]  (typed as [ then ])", "Add a footnote"],
        [`${k(mod, "Z")} / ${isMac ? "⌘⇧Z" : "Ctrl+Y"}`, "Undo / redo"],
        [`${k(alt, "↑")} / ${k(alt, "↓")}`, "Move the current line up or down"],
        [`${k(mod, "click")} a link`, "Open it in the browser"],
      ],
    },
    {
      title: "Moving around",
      rows: [
        ["↑ / ↓ at the first or last line", "Go to the block above or below"],
        [`${k(mod, "↑")} / ${k(mod, "↓")}  (or ${k(mod, "Home")} / ${k(mod, "End")})`, "Top or bottom of the pane"],
        ["Enter or ↓ in a title", "Go to the body"],
        ["Backspace at the start of a title", "Merge the topic into the one above"],
      ],
    },
    {
      title: "Search and find",
      rows: [
        ["Enter / Shift-Enter in search", "Open the result on the left / right"],
        ["↑ ↓  (or Ctrl-P / Ctrl-N) in search", "Choose a result"],
        ["Tab / Shift-Tab in search", "Change the filter"],
        ["Enter / Shift-Enter in find", "Next / previous match"],
        ["Escape in find", "Close, leaving the cursor on the match"],
      ],
    },
    {
      title: "Mouse",
      rows: [
        ["Click / Shift-click a topic in the outline", "Open it on the left / right"],
        ["Drag a topic in the outline", "Move or reorder it"],
        [`${alt}-drag a topic onto another`, "Reference it from that topic"],
        ["Drag a topic from the outline into a page", "Reference it at that line"],
        ["Drag a card's ⠿ grip", "Move a reference, document or image"],
        [`Click a reference / ${k(mod, "click")}`, "Open it on the right / left"],
        ["Right-click a topic in the outline", "Pin, history, export, rename a file, delete…"],
        ["Drop an image file on a page", "Add it to that topic"],
        ["Click beside a card, or arrow onto it", "Put the cursor after it; typing starts a new line"],
        ["Type in Filter topics (bottom of the outline)", "Show only matching topics; Enter opens the first"],
      ],
    },
  ];
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") onclose();
  }}
/>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<div class="backdrop" role="presentation" onclick={onclose}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label="Keyboard shortcuts" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <header>
      <h2>Keyboard shortcuts</h2>
      <button class="close" aria-label="Close" onclick={onclose}>×</button>
    </header>
    <div class="body">
      {#each sections as s (s.title)}
        <section>
          <h3>{s.title}</h3>
          <dl>
            {#each s.rows as [keys, what] (keys)}
              <dt>{keys}</dt>
              <dd>{what}</dd>
            {/each}
          </dl>
        </section>
      {/each}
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
    z-index: 200;
  }
  .dialog {
    width: 46rem;
    max-width: 92vw;
    max-height: 86vh;
    display: flex;
    flex-direction: column;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 8px 30px color-mix(in srgb, black 25%, transparent);
    font-family: var(--font-mono);
  }
  header {
    display: flex;
    align-items: center;
    padding: 0.8rem 1.1rem;
    border-bottom: 1px solid var(--border);
  }
  h2 { margin: 0; font-size: 1em; flex: 1; }
  .close { border: none; font-size: 1.2em; padding: 0 0.3em; color: var(--fg-muted); }
  .close:hover { color: var(--fg); background: none; }
  .body {
    overflow-y: auto;
    padding: 0.4rem 1.1rem 1rem;
    user-select: text;
  }
  h3 {
    margin: 0.9rem 0 0.4rem;
    font-size: 0.8em;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--fg-muted);
  }
  dl {
    display: grid;
    grid-template-columns: minmax(12rem, 22rem) 1fr;
    gap: 0.3rem 1.5rem;
    margin: 0;
    font-size: 0.85em;
  }
  dt { color: var(--accent); white-space: pre-wrap; }
  dd { margin: 0; }
  @media (max-width: 40rem) {
    dl { grid-template-columns: 1fr; }
    dd { margin-bottom: 0.4rem; }
  }
</style>
