<script lang="ts">
  import { t } from "../lib/strings";
  import { epic } from "../lib/updates.svelte";
  import UpdatesPanel from "./UpdatesPanel.svelte";

  let open = $state(false);
  let root: HTMLElement | undefined = $state();

  function onDocClick(e: MouseEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }
  // Panel closes itself when the list empties after a re-check.
  $effect(() => {
    if (!epic.updates?.length) open = false;
  });
</script>

<svelte:document onclick={onDocClick} />

{#if epic.auth.loggedIn}
  <div class="wrap" bind:this={root}>
    {#if epic.checking && !open}
      <span class="pill muted">{t.updates.checking}</span>
    {:else if epic.updates && epic.updates.length > 0}
      <button class="pill accent" onclick={() => (open = !open)}>{t.updates.count(epic.updates.length)}</button>
      {#if open}<UpdatesPanel items={epic.updates} />{/if}
    {/if}
  </div>
{/if}

<style>
  .wrap { position: relative; margin-left: auto; }
  .pill {
    display: inline-block; border-radius: 999px; padding: 4px 12px; font-size: 12px;
    border: 1px solid var(--border); background: transparent; white-space: nowrap;
  }
  .pill.accent { color: var(--accent); background: var(--accent-soft); border-color: #4a3a22; }
  .pill.accent:hover { background: #3a2d18; }
</style>
