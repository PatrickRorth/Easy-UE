<script lang="ts">
  import { dismissNewPurchases, engineUpdateInfo, keepPlugins, openUrl, type CheckView, type PartInfo } from "../lib/api";
  import { gb, relativeDate } from "../lib/format";
  import { t } from "../lib/strings";
  import { showToast } from "../lib/toast.svelte";
  import InstallDialog from "./InstallDialog.svelte";
  import EngineInstallDialog from "./EngineInstallDialog.svelte";
  import JobCard from "./JobCard.svelte";
  import { buildLabel, doCancel, doUndo, doUpdate, doUpdateEngine, engineLabel, epic, isRunning, jobRunning, jobs, pendingPlugins, reloadInstalled, runCheck } from "../lib/updates.svelte";

  let installAsset = $state<string | null>(null);
  let installEngineApp = $state<string | null>(null);
  /** New optional parts per engine update (asked once per panel opening). */
  let newParts = $state<Record<string, PartInfo[]>>({});
  const job = $derived(jobs.install);
  const mb = (b: number) => Math.max(0, Math.round(b / 1_000_000));
  const isActive = (enginePath: string, folder: string) =>
    job.kind === "running" && job.enginePath.toLowerCase() === enginePath.toLowerCase() && job.folder.toLowerCase() === folder.toLowerCase();

  let { view }: { view: CheckView } = $props();
  const plugins = $derived(pendingPlugins(view));

  const engineName = (p: string) => p.replace(/[\\/]+$/, "").split(/[\\/]/).pop() ?? p;
  const status = $derived(epic.check.status);

  $effect(() => {
    for (const e of view.engines) {
      if (newParts[e.enginePath] === undefined) {
        newParts[e.enginePath] = [];
        engineUpdateInfo(e.enginePath).then((i) => (newParts[e.enginePath] = i.newParts)).catch(() => {});
      }
    }
  });

  const oldBytes = $derived(jobs.easyueInstalled.reduce((a, e) => a + (e.backupBytes ?? 0), 0));
  async function keep(enginePath?: string, folder?: string) {
    try {
      const freed = await keepPlugins(enginePath, folder);
      showToast(t.install.kept(gb(freed)));
    } catch (e) {
      showToast(t.error(e));
    }
    reloadInstalled();
  }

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
    {#if !view.engines.length && !view.newEngines.length && !plugins.length && !view.newPurchases.length && !jobs.easyueInstalled.length}
      <p class="muted nothing">{t.updates.nothing}</p>
    {/if}
    {#if view.engines.length || view.newEngines.length}
      <h3>{t.updates.engines}</h3>
      <ul>
        {#each view.engines as e (e.appName)}
          <li>
            <div class="info">
              <div class="title">{e.installedVersion === e.latestVersion ? t.updates.engineBuild(engineLabel(e.appName), e.installedVersion, e.installedCl, e.latestCl) : t.updates.engineUpdate(engineLabel(e.appName), e.installedVersion, e.latestVersion)}</div>
              {#each newParts[e.enginePath] ?? [] as p (p.tag)}
                <small class="muted block">{t.updates.newPart(p.label, gb(p.bytes))}</small>
              {/each}
            </div>
            <button class="btn" disabled={jobRunning()} onclick={() => doUpdateEngine(e.enginePath, engineLabel(e.appName))}>{t.motor.update}</button>
          </li>
        {/each}
        {#each view.newEngines as e (e.appName)}
          <li>
            <div class="info">
              <div class="title">{t.updates.newEngine(engineLabel(e.appName))}</div>
            </div>
            <button class="btn" disabled={jobRunning()} onclick={() => (installEngineApp = e.appName)}>{t.install.installTo}</button>
          </li>
        {/each}
      </ul>
    {/if}

    {#if plugins.length}
      <h3>{t.updates.plugins}</h3>
      <ul>
        {#each plugins as u (u.enginePath + u.artifactId)}
          <li>
            <div class="info">
              <div class="title">{u.title}</div>
              <small class="muted">{engineName(u.enginePath)} · {t.updates.cl(u.installedCl, u.latestCl)}</small>
            </div>
            {#if isActive(u.enginePath, u.artifactId) && job.kind === "running"}
              <small class="muted">{job.totalBytes ? t.install.progress(mb(job.doneBytes), mb(job.totalBytes)) : t.install.preparing}</small>
              <button class="btn ghost" onclick={doCancel}>{t.install.cancel}</button>
            {:else if u.installable}
              <button class="btn" disabled={jobRunning()} onclick={() => doUpdate(u.enginePath, u.artifactId)}>{t.install.update}</button>
            {:else}
              <button class="btn ghost" onclick={() => act(() => openUrl(u.fabUrl))}>{t.install.openFab}</button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}

    {#if job.kind === "running" && job.job === "engine"}
      <div class="jobcard"><JobCard /></div>
    {:else if job.kind === "running" && !plugins.some((u) => isActive(u.enginePath, u.artifactId))}
      <h3>{job.title}</h3>
      <ul>
        <li>
          <div class="info"><small class="muted">{job.totalBytes ? t.install.progress(mb(job.doneBytes), mb(job.totalBytes)) : t.install.preparing}</small></div>
          <button class="btn ghost" onclick={doCancel}>{t.install.cancel}</button>
        </li>
      </ul>
    {/if}

    {#if jobs.easyueInstalled.length}
      <h3>
        {t.install.easyueInstalled}
        {#if jobs.easyueInstalled.length > 1 && oldBytes > 0}
          <button class="btn ghost small" disabled={jobRunning()} onclick={() => keep()}>{t.install.keepAll(gb(oldBytes))}</button>
        {/if}
      </h3>
      <ul>
        {#each jobs.easyueInstalled as e (e.enginePath + e.folder)}
          <li>
            <div class="info">
              <div class="title">{e.title}</div>
              <small class="muted">{engineName(e.enginePath)} · {t.install.updatedTo(buildLabel(e.buildVersion))}{#if e.backupBytes} · {t.install.oldCopy(gb(e.backupBytes))}{/if}</small>
            </div>
            <button class="btn ghost" disabled={jobRunning()} title={t.install.keepHint(gb(e.backupBytes ?? 0))} onclick={() => keep(e.enginePath, e.folder)}>{t.install.keep}</button>
            <button class="btn ghost" disabled={jobRunning()} onclick={() => doUndo(e.enginePath, e.folder)}>{t.install.undo}</button>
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
            <button class="btn" disabled={jobRunning()} onclick={() => (installAsset = p.assetId)}>{t.install.installTo}</button>
            <button class="btn ghost" onclick={() => act(() => openUrl(p.url))}>{t.updates.open}</button>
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

{#if installAsset}
  <InstallDialog assetId={installAsset} onclose={() => (installAsset = null)} />
{/if}

{#if installEngineApp}
  <EngineInstallDialog appName={installEngineApp} onclose={() => (installEngineApp = null)} />
{/if}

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
  .block { display: block; }
  .jobcard { padding: 8px 8px 0; }
  .foot {
    display: flex; align-items: center; justify-content: space-between; gap: 10px;
    padding: 10px 14px; border-top: 1px solid var(--border); font-size: 12px;
  }
</style>
