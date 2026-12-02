<script lang="ts">
  // Two versions of one topic, side by side: the one in the editor and the
  // one that arrived from the other machine. Used both for a topic changed
  // under us while editing and for a Syncthing conflict copy.
  //
  // Changed lines are marked rather than diffed character by character —
  // enough to see what the other machine did without a diff library.
  import { lineStatus } from "$lib/diff";

  let {
    label,
    mine,
    theirs,
    onkeepmine,
    onkeeptheirs,
    onclose,
  }: {
    /** What the right-hand version is, e.g. "From the other machine". */
    label: string;
    mine: { title: string; body: string };
    theirs: { title: string; body: string };
    onkeepmine: () => void;
    onkeeptheirs: () => void;
    onclose: () => void;
  } = $props();

  const left = $derived(lineStatus(mine.body, theirs.body));
  const right = $derived(lineStatus(theirs.body, mine.body));
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<div class="backdrop" role="presentation" onclick={onclose}>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-label="Compare versions"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.key === "Escape" && onclose()}
  >
    <div class="head"><span class="what">Two versions of this topic</span></div>
    <div class="columns">
      <section>
        <header>
          <span class="side">Here</span>
          <span class="title">{mine.title || "Untitled"}</span>
        </header>
        <div class="text">
          {#each left as line, i (i)}
            <div class="line" class:changed={line.changed}>{line.text || " "}</div>
          {/each}
        </div>
        <button onclick={onkeepmine}>Keep this version</button>
      </section>
      <section>
        <header>
          <span class="side">{label}</span>
          <span class="title">{theirs.title || "Untitled"}</span>
        </header>
        <div class="text">
          {#each right as line, i (i)}
            <div class="line" class:changed={line.changed}>{line.text || " "}</div>
          {/each}
        </div>
        <button onclick={onkeeptheirs}>Keep this version</button>
      </section>
    </div>
    <div class="buttons">
      <p class="hint">Whichever you drop is kept in the topic's history.</p>
      <button onclick={onclose}>Decide later</button>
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
    z-index: 260;
  }
  .dialog {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    width: 72rem;
    max-width: 94vw;
    height: 76vh;
    padding: 1.2rem;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 8px 30px color-mix(in srgb, black 25%, transparent);
    font-family: var(--font-mono);
  }
  .what { font-weight: 600; }
  .columns {
    display: flex;
    gap: 1rem;
    flex: 1;
    min-height: 0;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    flex: 1;
    min-width: 0;
  }
  header {
    display: flex;
    align-items: baseline;
    gap: 0.8ch;
    min-width: 0;
  }
  .side {
    font-size: 0.75em;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--fg-muted);
  }
  header .title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .text {
    flex: 1;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: var(--bg-alt);
    padding: 0.5rem 0;
    font-size: 0.9em;
  }
  .line {
    padding: 0 0.7rem;
    white-space: pre-wrap;
    word-break: break-word;
    color: var(--fg-muted);
  }
  .line.changed {
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--fg);
  }
  section > button,
  .buttons button {
    font: inherit;
    border: 1px solid var(--border);
    background: var(--bg-alt);
    color: var(--fg);
    border-radius: 4px;
    padding: 0.3rem 0.9rem;
    cursor: pointer;
  }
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
