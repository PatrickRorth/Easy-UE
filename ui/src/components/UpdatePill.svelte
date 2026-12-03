<script lang="ts">
  import { t } from "../lib/strings";
  import { epic, isRunning, total } from "../lib/updates.svelte";
  import UpdatesPanel from "./UpdatesPanel.svelte";

  let open = $state(false);
  let root: HTMLElement | undefined = $state();
  const n = $derived(total(epic.check.lastGood));
  const failed = $derived(epic.check.status.kind === "failed");
  const empty = { plugins: [], engines: [], newEngines: [], newPurchases: [] };

  function onDocClick(e: MouseEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }
</script>

<svelte:document onclick={onDocClick} />

{#if epic.auth.loggedIn}
  <div class="wrap" bind:this={root}>
    {#if isRunning() && !open}
      <span class="pill muted">{t.updates.checking}</span>
    {:else if n > 0}
      <button class="pill accent" onclick={() => (open = !open)}>{t.updates.count(n)}</button>
    {:else if failed}
      <button class="pill warn" onclick={() => (open = !open)}>{t.updates.failedPill}</button>
    {:else if epic.check.lastSuccess}
      <button class="pill muted" onclick={() => (open = !open)}>{t.updates.upToDate}</button>
    {/if}
    <!-- Always reachable when logged in: shows "Sidste tjek fejlede" and "Tjek nu". -->
    {#if open}<UpdatesPanel view={epic.check.lastGood ?? empty} />{/if}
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
  .pill.warn { color: #e07a6a; border-color: #5a2f2a; }
  button.pill.muted:hover, .pill.warn:hover { background: var(--hover); }
</style>
