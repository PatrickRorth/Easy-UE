<script lang="ts">
  import { openUrl, type UpdateInfo } from "../lib/api";
  import { t } from "../lib/strings";
  import { showToast } from "../lib/toast.svelte";
  import { epic, runCheck } from "../lib/updates.svelte";

  let { items }: { items: UpdateInfo[] } = $props();

  const engineName = (p: string) => p.replace(/[\\/]+$/, "").split(/[\\/]/).pop() ?? p;

  async function open(url: string) {
    try {
      await openUrl(url);
    } catch (e) {
      showToast(t.error(e));
    }
  }
</script>

<div class="panel" role="dialog">
  <ul>
    {#each items as u (u.enginePath + u.artifactId)}
      <li>
        <div class="info">
          <div class="title">{u.title}</div>
          <small class="muted">{engineName(u.enginePath)} · {t.updates.cl(u.installedCl, u.latestCl)}</small>
        </div>
        <button class="btn" onclick={() => open(u.fabUrl)}>{t.updates.open}</button>
      </li>
    {/each}
  </ul>
  <div class="foot">
    <span class="muted">{t.updates.f3}</span>
    <button class="btn ghost" disabled={epic.checking} onclick={runCheck}>
      {epic.checking ? t.updates.checking : t.updates.checkNow}
    </button>
  </div>
</div>

<style>
  .panel {
    position: absolute; top: calc(100% + 8px); right: 0; width: 380px; z-index: 10;
    background: var(--sidebar); border: 1px solid var(--border); border-radius: var(--radius);
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45);
  }
  ul { list-style: none; margin: 0; padding: 6px; max-height: 360px; overflow-y: auto; }
  li { display: flex; align-items: center; gap: 12px; padding: 8px; border-radius: var(--radius); }
  li:hover { background: var(--hover); }
  .info { flex: 1; min-width: 0; }
  .title { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  small { font-size: 11px; }
  .foot {
    display: flex; align-items: center; justify-content: space-between; gap: 10px;
    padding: 10px 14px; border-top: 1px solid var(--border); font-size: 12px;
  }
</style>
