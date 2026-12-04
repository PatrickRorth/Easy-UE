<script lang="ts">
  // Pick a project for an asset pack. Projects under G:\FAB never come back from Rust.
  import { listAddTargets, type AddTarget } from "../lib/api";
  import { t } from "../lib/strings";
  import { doAddToProject, jobRunning } from "../lib/updates.svelte";

  let { assetId, title, onclose }: { assetId: string; title: string; onclose: () => void } = $props();

  let targets = $state<AddTarget[] | null>(null);
  let error = $state<string | null>(null);
  $effect(() => {
    listAddTargets(assetId).then((v) => (targets = v)).catch((e) => (error = String(e)));
  });

  function note(x: AddTarget): string {
    if (x.alreadyAdded) return t.fab.add.already;
    if (!x.engineVersion) return t.fab.add.unknownEngine;
    if (x.fits || !x.packVersion) return `UE ${x.engineVersion}`;
    const [pa, pb] = x.packVersion.split(".").map(Number);
    const [ea, eb] = x.engineVersion.split(".").map(Number);
    return pa < ea || (pa === ea && pb < eb) ? t.fab.add.olderPack(x.packVersion) : t.fab.add.newerPack(x.packVersion);
  }

  function add(x: AddTarget) {
    doAddToProject(assetId, x.uprojectPath, title, x.name);
    onclose();
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape") onclose(); }} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={onclose}>
  <div class="dialog" role="dialog" aria-modal="true" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <div class="head">
      <h2>{t.fab.add.title} · {title}</h2>
      <button class="btn ghost" onclick={onclose}>{t.install.close}</button>
    </div>
    {#if error}
      <p class="muted">{error}</p>
    {:else if targets === null}
      <p class="muted">{t.fab.add.loading}</p>
    {:else if targets.length === 0}
      <p class="muted">{t.fab.add.none}</p>
    {:else}
      <ul>
        {#each targets as x (x.uprojectPath)}
          <li class:dim={!x.fits || x.alreadyAdded}>
            <div class="info"><div class="title">{x.name}</div><small class="muted">{note(x)}</small></div>
            <button class="btn" disabled={jobRunning() || x.alreadyAdded} onclick={() => add(x)}>{t.fab.add.add}</button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</div>

<style>
  .head { display: flex; align-items: center; justify-content: space-between; }
  h2 { font-size: 15px; font-weight: 600; margin: 0; }
  ul { list-style: none; margin: 0; padding: 0; overflow-y: auto; }
  li { display: flex; align-items: center; gap: 12px; padding: 8px; border-radius: var(--radius); }
  li:hover { background: var(--hover); }
  li.dim .title { opacity: 0.7; }
  .info { flex: 1; min-width: 0; }
  .title { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  small { font-size: 11px; }
</style>
