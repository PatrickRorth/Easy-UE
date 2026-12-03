<script lang="ts">
  import { listEngines, listPlugins, type Engine, type Plugin } from "../lib/api";
  import { t } from "../lib/strings";
  import { showToast } from "../lib/toast.svelte";
  import InstallDialog from "../components/InstallDialog.svelte";
  import { doUndo, jobRunning, jobs } from "../lib/updates.svelte";

  let engines = $state<Engine[] | null>(null);
  let selected = $state<Engine | null>(null);
  // Compare by path: $state wraps objects in proxies, so identity checks fail.
  let selectedPath = $state<string | null>(null);
  let plugins = $state<Plugin[] | null>(null);
  let noThumb = $state<Record<string, boolean>>({});
  let installFor = $state<Engine | null>(null);

  // Reload the plugin list after an install or undo finishes.
  let seenChanged = jobs.changed;
  $effect(() => {
    const c = jobs.changed;
    if (c !== seenChanged) {
      seenChanged = c;
      if (selected) select(selected);
    }
  });

  async function load() {
    try {
      const list = await listEngines();
      list.sort((a, b) => b.version.localeCompare(a.version, undefined, { numeric: true }));
      engines = list;
      if (list.length) select(list[0]);
    } catch (e) {
      engines = [];
      showToast(t.error(e));
    }
  }
  load();

  async function select(e: Engine) {
    selected = e;
    selectedPath = e.path;
    plugins = null;
    try {
      const result = await listPlugins(e.path);
      if (selectedPath === e.path) plugins = result;
    } catch (err) {
      plugins = [];
      showToast(t.error(err));
    }
  }
</script>

<section class="view">
  <div class="view-head"><h1>{t.engines.title}</h1></div>

  {#if engines === null}
    <p class="empty">{t.engines.loading}</p>
  {:else if engines.length === 0}
    <p class="empty">{t.engines.empty}</p>
  {:else}
    <div class="engines">
      {#each engines as e (e.path)}
        <button class="engine" class:on={selectedPath === e.path} onclick={() => select(e)}>
          <b>UE {e.version}</b>
          <small>{e.path}</small>
          {#if e.source === "Registry"}<span class="badge">{t.engines.sourceBuild}</span>{/if}
          {#if !e.editorExe}<span class="badge warn">{t.engines.noEditor}</span>{/if}
        </button>
      {/each}
    </div>

    {#if selected}
      <div class="view-head sub">
        <h2>{t.engines.plugins} <span class="muted">· UE {selected.version}</span></h2>
        <span class="head-right">
          {#if plugins}<span class="muted">{t.engines.pluginCount(plugins.length)}</span>{/if}
          {#if selected.source === "Launcher"}
            <button class="btn" disabled={jobRunning()} onclick={() => (installFor = selected)}>{t.install.installPlugin}</button>
          {/if}
        </span>
      </div>
      {#if plugins === null}
        <p class="empty">…</p>
      {:else if plugins.length === 0}
        <p class="empty">{t.engines.noPlugins}</p>
      {:else}
        <ul>
          {#each plugins as p (p.folderName)}
            <li title={p.path}>
              <div class="thumb">
                {#if p.thumbnailUrl && !noThumb[p.folderName]}
                  <img src={p.thumbnailUrl} alt="" loading="lazy" onerror={() => (noThumb[p.folderName] = true)} />
                {/if}
              </div>
              <div class="name">
                {p.displayName}
                <small>{p.createdBy ?? ""}</small>
              </div>
              {#if p.versionName}<span class="badge">v{p.versionName}</span>{/if}
              <span class="badge" class:accent={p.isFab}>{p.isFab ? t.engines.fab : t.engines.local}</span>
              {#if p.canUndo && selected}
                {@const enginePath = selected.path}
                <button class="btn ghost small" disabled={jobRunning()} onclick={() => doUndo(enginePath, p.folderName)}>{t.install.undo}</button>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
  {/if}
</section>

{#if installFor}
  <InstallDialog engine={installFor} onclose={() => (installFor = null)} />
{/if}

<style>
  .engines { display: flex; gap: 10px; flex-wrap: wrap; margin-bottom: 26px; }
  .engine {
    text-align: left; background: var(--sidebar); border: 1px solid var(--border); border-radius: 10px;
    padding: 12px 16px; min-width: 170px; display: flex; flex-direction: column; gap: 4px; align-items: flex-start;
  }
  .engine:hover { background: var(--hover); }
  .engine.on { border-color: var(--accent); }
  .engine b { font-size: 15px; font-weight: 600; }
  .engine small { color: var(--muted); font-size: 11px; }
  .head-right { display: flex; align-items: center; gap: 12px; }
  .small { padding: 2px 8px; font-size: 11px; }
  .sub h2 { font-size: 14px; font-weight: 600; margin: 0; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; align-items: center; gap: 12px; padding: 7px 10px; border-radius: var(--radius); }
  li:hover { background: var(--hover); }
  .thumb { width: 44px; height: 28px; border-radius: 5px; overflow: hidden; background: var(--border); flex: none; }
  .thumb img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .name { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .name small { display: block; color: var(--muted); font-size: 11px; }
</style>
