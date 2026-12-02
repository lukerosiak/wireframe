<script lang="ts">
  import { isMac, openVault, pickFolder, type VaultInfo } from "$lib/api";

  let { onopen, ontutorial }: { onopen: (v: VaultInfo) => void; ontutorial?: () => void } = $props();

  let error = $state("");

  export async function choose() {
    error = "";
    const path = await pickFolder();
    if (!path) return;
    try {
      onopen(await openVault(path));
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="welcome" data-tauri-drag-region>
  <div class="box">
    <h1>wireframe</h1>
    <p>Choose a folder. Wireframe keeps its data in a <code>wireframe/</code> folder inside it, creating
      one if needed.</p>
    <button onclick={choose}>Open folder…</button>
    {#if ontutorial}
      <button class="link" onclick={ontutorial}>Read the tutorial ({isMac ? "⌘" : "Ctrl-"}T)</button>
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
  </div>
</div>

<style>
  .welcome {
    height: 100vh;
    display: grid;
    place-items: center;
    padding: 1rem;
  }
  .box { max-width: 30rem; }
  h1 {
    font-size: 1rem;
    font-weight: 600;
    letter-spacing: 0.15em;
    margin: 0 0 1rem;
  }
  p { color: var(--fg-muted); line-height: 1.6; }
  code { color: var(--fg); }
  .error { color: #c0392b; }
  .link { border: none; color: var(--accent); margin-left: 0.5rem; text-decoration: underline; }
  .link:hover { background: none; }
</style>
