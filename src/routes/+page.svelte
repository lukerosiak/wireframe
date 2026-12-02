<script lang="ts">
  import "$lib/theme.css";
  import { onMount } from "svelte";
  import { isMac, lastVault, type VaultInfo } from "$lib/api";
  import Welcome from "$lib/components/Welcome.svelte";
  import Shell from "$lib/components/Shell.svelte";
  import Tutorial from "$lib/components/Tutorial.svelte";

  let vault = $state<VaultInfo | null>(null);
  let loading = $state(true);
  /** The tutorial: shown on first launch (no folder chosen yet), and on ⌘/Ctrl-T. */
  let tutorial = $state(false);
  let welcome = $state<Welcome>();

  onMount(async () => {
    try {
      vault = await lastVault();
    } finally {
      loading = false;
    }
    if (!vault) tutorial = true;
  });

  function onkeydown(e: KeyboardEvent) {
    const mod = isMac ? e.metaKey : e.ctrlKey;
    if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "t") {
      e.preventDefault();
      tutorial = !tutorial;
    }
  }
</script>

<svelte:window {onkeydown} />

{#if loading}
  <div></div>
{:else if vault}
  {#key vault.dir}
    <Shell {vault} onclose={() => (vault = null)} />
  {/key}
{:else}
  <Welcome bind:this={welcome} onopen={(v) => (vault = v)} ontutorial={() => (tutorial = true)} />
{/if}

{#if tutorial && !loading}
  <Tutorial
    onclose={() => (tutorial = false)}
    onstart={vault
      ? undefined
      : () => {
          tutorial = false;
          welcome?.choose();
        }}
  />
{/if}
