<script lang="ts">
  import { addProjectFolder, getSettings, pickFolder, removeProjectFolder, type Settings } from "../lib/api";
  import { t } from "../lib/strings";
  import { showToast } from "../lib/toast.svelte";

  let { onchange }: { onchange: () => void } = $props();
  let settings = $state<Settings | null>(null);

  async function run(f: () => Promise<Settings>, notify = true) {
    try {
      settings = await f();
      if (notify) onchange();
    } catch (e) {
      showToast(t.error(e));
    }
  }
  run(getSettings, false);

  async function add() {
    const folder = await pickFolder();
    if (folder) run(() => addProjectFolder(folder));
  }
</script>

<section class="view">
  <div class="view-head"><h1>{t.settings.title}</h1></div>

  <h2>{t.settings.folders}</h2>
  <p class="muted help">{t.settings.foldersHelp}</p>

  {#if settings}
    {#if settings.projectFolders.length === 0}
      <p class="muted">{t.settings.none}</p>
    {:else}
      <ul>
        {#each settings.projectFolders as f (f)}
          <li>
            <span>{f}</span>
            <button class="btn ghost" onclick={() => run(() => removeProjectFolder(f))}>{t.settings.remove}</button>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
  <button class="btn" onclick={add}>{t.settings.add}</button>
</section>

<style>
  h2 { font-size: 14px; font-weight: 600; margin: 0 0 4px; }
  .help { margin: 0 0 14px; max-width: 560px; }
  ul { list-style: none; margin: 0 0 14px; padding: 0; max-width: 640px; }
  li {
    display: flex; align-items: center; justify-content: space-between; gap: 12px;
    padding: 8px 12px; border: 1px solid var(--border); border-radius: var(--radius); margin-bottom: 6px;
  }
</style>
