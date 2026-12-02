<script lang="ts">
  // Prompt shown before saving a pasted/dropped image: title (→ alt text) and
  // source (→ link title, as "Source: …"). See ARCHITECTURE.md → "Images".
  import { onMount, untrack } from "svelte";

  let {
    title = "",
    onsubmit,
    oncancel,
  }: {
    title?: string;
    onsubmit: (v: { title: string; source: string }) => void;
    oncancel: () => void;
  } = $props();

  let titleValue = $state(untrack(() => title));
  let sourceValue = $state("");
  let titleInput = $state<HTMLInputElement>();

  onMount(() => titleInput?.select());

  function submit() {
    onsubmit({ title: titleValue.trim(), source: sourceValue.trim() });
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<div class="backdrop" role="presentation" onclick={oncancel}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label="Image details" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <form onsubmit={(e) => (e.preventDefault(), submit())}>
      <label>
        Title
        <input bind:this={titleInput} bind:value={titleValue} placeholder="Untitled image" />
      </label>
      <label>
        Source
        <input bind:value={sourceValue} placeholder="e.g. SEC filing 10-K, p. 4" />
      </label>
      <div class="buttons">
        <button type="button" onclick={oncancel}>Cancel</button>
        <button type="submit" class="primary">Save</button>
      </div>
    </form>
  </div>
</div>

<svelte:window onkeydown={(e) => e.key === "Escape" && oncancel()} />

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
    gap: 0.8rem;
    width: 24rem;
    max-width: 90vw;
    padding: 1.1rem;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 8px 30px color-mix(in srgb, black 25%, transparent);
    font-family: var(--font-mono);
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    font-size: 0.85em;
    color: var(--fg-muted);
  }
  input {
    font: inherit;
    font-size: 1rem;
    color: var(--fg);
    background: var(--bg-alt);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 0.4rem 0.5rem;
  }
  input:focus { outline: 1px solid var(--accent); }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 0.8ch;
    margin-top: 0.3rem;
  }
  button {
    font: inherit;
    border: 1px solid var(--border);
    background: var(--bg-alt);
    color: var(--fg);
    border-radius: 4px;
    padding: 0.3rem 0.9rem;
    cursor: pointer;
  }
  button.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--bg);
  }
</style>
