<script lang="ts">
  import { dismissNewPurchases, openUrl, type CheckView } from "../lib/api";
  import { relativeDate } from "../lib/format";
  import { t } from "../lib/strings";
  import { showToast } from "../lib/toast.svelte";
  import { engineLabel, epic, isRunning, runCheck } from "../lib/updates.svelte";

  let { view }: { view: CheckView } = $props();

  const engineName = (p: string) => p.replace(/[\\/]+$/, "").split(/[\\/]/).pop() ?? p;
  const status = $derived(epic.check.status);

  async function act(f: () => Promise<unknown>) {
    try {
      await f();
    } catch (e) {
      showToast(t.error(e));
    }
  }
</script>

<div class="panel" role="dialog">
  <div class="body">
    {#if !view.engines.length && !view.newEngines.length && !view.plugins.length && !view.newPurchases.length}
      <p class="muted nothing">{t.updates.nothing}</p>
    {/if}
    {#if view.engines.length || view.newEngines.length}
      <h3>{t.updates.engines}</h3>
      <ul>
        {#each view.engines as e (e.appName)}
          <li>
            <div class="info">
              <div class="title">{t.updates.engineUpdate(engineLabel(e.appName), e.installedVersion, e.latestVersion)}</div>
              <small class="muted">{t.updates.f4}</small>
            </div>
          </li>
        {/each}
        {#each view.newEngines as e (e.appName)}
          <li>
            <div class="info">
              <div class="title">{t.updates.newEngine(engineLabel(e.appName))}</div>
              <small class="muted">{t.updates.f4}</small>
            </div>
          </li>
        {/each}
      </ul>
    {/if}

    {#if view.plugins.length}
      <h3>{t.updates.plugins}</h3>
      <ul>
        {#each view.plugins as u (u.enginePath + u.artifactId)}
          <li>
            <div class="info">
              <div class="title">{u.title}</div>
              <small class="muted">{engineName(u.enginePath)} · {t.updates.cl(u.installedCl, u.latestCl)}</small>
            </div>
            <button class="btn" onclick={() => act(() => openUrl(u.fabUrl))}>{t.updates.open}</button>
          </li>
        {/each}
      </ul>
    {/if}

    {#if view.newPurchases.length}
      <h3>
        {t.updates.library}
        <button class="btn ghost small" onclick={() => act(dismissNewPurchases)}>{t.updates.hide}</button>
      </h3>
      <ul>
        {#each view.newPurchases as p (p.assetId)}
          <li>
            <div class="info"><div class="title">{p.title}</div></div>
            <button class="btn" onclick={() => act(() => openUrl(p.url))}>{t.updates.open}</button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
  <div class="foot">
    <span class="muted">
      {#if status.kind === "failed"}
        {t.updates.lastFailed(status.message, relativeDate(status.at))}
      {:else if epic.check.lastSuccess}
        {t.updates.lastCheck(relativeDate(epic.check.lastSuccess))}
      {/if}
    </span>
    <button class="btn ghost" disabled={isRunning()} onclick={runCheck}>
      {isRunning() ? t.updates.checking : t.updates.checkNow}
    </button>
  </div>
</div>

<style>
  .panel {
    position: absolute; top: calc(100% + 8px); right: 0; width: 400px; z-index: 10;
    background: var(--sidebar); border: 1px solid var(--border); border-radius: var(--radius);
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45);
  }
  .body { max-height: 420px; overflow-y: auto; padding: 6px; }
  h3 {
    display: flex; align-items: center; justify-content: space-between;
    font-size: 11px; font-weight: 600; text-transform: uppercase; letter-spacing: 0.04em;
    color: var(--muted, #8a8d96); margin: 8px 8px 2px;
  }
  .nothing { margin: 10px 8px; font-size: 13px; }
  .small { padding: 2px 8px; font-size: 11px; text-transform: none; letter-spacing: 0; }
  ul { list-style: none; margin: 0; padding: 0; }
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
