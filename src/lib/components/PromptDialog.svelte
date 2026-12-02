<script lang="ts">
  // The modal behind `promptFields` (prompt.ts): a title, some text fields,
  // Cancel and a submit button. Enter submits, Escape cancels.
  import { onMount, untrack } from "svelte";
  import type { PromptField } from "$lib/prompt";

  let {
    title,
    fields,
    submitLabel = "OK",
    onsubmit,
    ondone,
    oncancel,
  }: {
    title: string;
    fields: PromptField[];
    submitLabel?: string;
    onsubmit?: (values: Record<string, string>) => Promise<void> | void;
    ondone: (values: Record<string, string>) => void;
    oncancel: () => void;
  } = $props();

  let values = $state<Record<string, string>>(
    untrack(() => Object.fromEntries(fields.map((f) => [f.key, f.value ?? ""]))),
  );
  let error = $state("");
  let busy = $state(false);
  let first = $state<HTMLInputElement>();

  onMount(() => {
    first?.focus();
    first?.select();
  });

  async function submit() {
    if (busy) return;
    const trimmed = Object.fromEntries(Object.entries(values).map(([k, v]) => [k, v.trim()]));
    for (const f of fields) {
      const msg = f.validate?.(trimmed[f.key]);
      if (msg) return void (error = msg);
    }
    busy = true;
    try {
      await onsubmit?.(trimmed);
      ondone(trimmed);
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<div class="backdrop" role="presentation" onclick={oncancel}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={title} tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <form onsubmit={(e) => (e.preventDefault(), submit())}>
      <h2>{title}</h2>
      {#each fields as f, i (f.key)}
        <label>
          {f.label}
          {#if i === 0}
            <input bind:this={first} bind:value={values[f.key]} placeholder={f.placeholder} spellcheck="false" />
          {:else}
            <input bind:value={values[f.key]} placeholder={f.placeholder} spellcheck="false" />
          {/if}
        </label>
      {/each}
      {#if error}<p class="error">{error}</p>{/if}
      <div class="buttons">
        <button type="button" onclick={oncancel}>Cancel</button>
        <button type="submit" class="primary" disabled={busy}>{submitLabel}</button>
      </div>
    </form>
  </div>
</div>

<svelte:window
  onkeydowncapture={(e) => {
    if (e.key !== "Escape") return;
    e.stopPropagation();
    oncancel();
  }}
/>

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
    width: 26rem;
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
  h2 {
    margin: 0;
    font-size: 1em;
    font-weight: 600;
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
    user-select: text;
  }
  input:focus { outline: 1px solid var(--accent); }
  .error { color: #c0392b; font-size: 0.85em; margin: 0; }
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
  button:disabled { opacity: 0.6; cursor: default; }
</style>
