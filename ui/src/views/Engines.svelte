<script lang="ts">
  import { discardEnginePlan, enginePreview, engineExtra, engineSize, installedParts, listEngines, listPlugins, runPrereqs, type Engine, type EngineExtra, type EngineJobInfo, type Plugin } from "../lib/api";
  import { gb, majorMinor } from "../lib/format";
  import { t } from "../lib/strings";
  import { showToast } from "../lib/toast.svelte";
  import InstallDialog from "../components/InstallDialog.svelte";
  import EngineInstallDialog from "../components/EngineInstallDialog.svelte";
  import EnginePartsDialog from "../components/EnginePartsDialog.svelte";
  import ConfirmDialog from "../components/ConfirmDialog.svelte";
  import JobCard from "../components/JobCard.svelte";
  import FabLibrary from "../components/FabLibrary.svelte";
  import { isOpen, setOpen } from "../lib/collapse";
  import { doDeleteEngine, doResumeEngine, doUndo, doUpdateEngine, engineLabel, epic, jobRunning, jobs, reloadEngineJobs } from "../lib/updates.svelte";

  let engines = $state<Engine[] | null>(null);
  let selected = $state<Engine | null>(null);
  // Compare by path: $state wraps objects in proxies, so identity checks fail.
  let selectedPath = $state<string | null>(null);
  let plugins = $state<Plugin[] | null>(null);
  let noThumb = $state<Record<string, boolean>>({});
  let installFor = $state<Engine | null>(null);
  let installEngineOpen = $state(false);
  let partsFor = $state<{ path: string; name: string } | null>(null);
  let extra = $state<Record<string, EngineExtra>>({});
  /** "Preview 2" for preview engines, by path. */
  let preview = $state<Record<string, string>>({});
  let open = $state({ plugins: isOpen("plugins"), library: isOpen("library") });
  function toggle(s: "plugins" | "library") {
    open[s] = !open[s];
    setOpen(s, open[s]);
  }
  /** The delete waiting for confirmation: name, folder and size (null while measuring). */
  let confirmDelete = $state<{ name: string; path: string; bytes: number | null } | null>(null);

  // Reload engines and plugins after an install, update, delete or undo finishes.
  let seenChanged = jobs.changed;
  $effect(() => {
    const c = jobs.changed;
    if (c !== seenChanged) {
      seenChanged = c;
      load();
    }
  });

  const normPath = (p: string) => p.replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();
  const nameOf = (e: Engine) => `UE ${majorMinor(e.version)}`;
  const updateFor = (e: Engine) => epic.check.lastGood?.engines.find((u) => normPath(u.enginePath) === normPath(e.path));
  // The running job's own engine is shown by the job card, not as unfinished.
  const unfinished = $derived(
    jobs.engineJobs.filter((j) => !(jobs.install.kind === "running" && normPath(jobs.install.enginePath) === normPath(j.enginePath))),
  );
  const jobName = (j: EngineJobInfo) => engineLabel(j.appName);
  async function discard(path: string) {
    try {
      await discardEnginePlan(path);
    } catch (e) {
      showToast(t.error(e));
    }
    reloadEngineJobs();
  }
  const unfinishedText = (j: EngineJobInfo) =>
    j.state === "deleting" ? t.motor.unfinishedDelete : j.isNew ? t.motor.unfinishedInstall : t.motor.unfinishedUpdate;

  async function load() {
    try {
      const list = await listEngines();
      list.sort((a, b) => b.version.localeCompare(a.version, undefined, { numeric: true }));
      engines = list;
      const keep = list.find((e) => selectedPath && normPath(e.path) === normPath(selectedPath));
      if (keep ?? list[0]) select(keep ?? list[0]);
      for (const e of list) {
        if (e.source === "Launcher") {
          engineExtra(e.path).then((x) => (extra[e.path] = x)).catch(() => {});
          enginePreview(e.path).then((p) => { if (p) preview[e.path] = p; }).catch(() => {});
        }
      }
      // Warm the backend's part sizes one engine at a time, so "Change parts…" opens at once.
      (async () => {
        for (const e of list) if (e.source === "Launcher") await installedParts(e.path).catch(() => {});
      })();
    } catch (e) {
      engines = [];
      showToast(t.error(e));
    }
  }
  load();

  async function askDelete(name: string, path: string) {
    confirmDelete = { name, path, bytes: null };
    const bytes = await engineSize(path).catch(() => 0);
    if (confirmDelete?.path === path) confirmDelete.bytes = bytes;
  }

  async function prereqs(path: string) {
    try {
      await runPrereqs(path);
      showToast(t.motor.prereqsStarted);
    } catch (e) {
      showToast(t.error(e));
    }
  }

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
  <div class="view-head">
    <h1>{t.engines.title}</h1>
    <button class="btn" disabled={jobRunning() || !epic.auth.loggedIn} onclick={() => (installEngineOpen = true)}>{t.motor.installEngine}</button>
  </div>

  <JobCard />

  {#each unfinished as j (j.enginePath)}
    <div class="unfinished">
      <div class="info">
        <b>{unfinishedText(j)} · {jobName(j)}</b>
        <small class="muted">{j.enginePath}</small>
      </div>
      {#if j.canResume}
        <button class="btn" disabled={jobRunning()} onclick={() => doResumeEngine(j.enginePath, jobName(j), j.isNew)}>{t.motor.resume}</button>
      {/if}
      {#if j.state === "plan" && !j.isNew}
        <button class="btn ghost" disabled={jobRunning()} onclick={() => discard(j.enginePath)}>{t.motor.discard}</button>
      {/if}
      {#if j.isNew}
        <button class="btn ghost" disabled={jobRunning()} onclick={() => askDelete(jobName(j), j.enginePath)}>{t.motor.deleteBtn}</button>
      {/if}
    </div>
  {/each}

  {#if engines === null}
    <p class="empty">{t.engines.loading}</p>
  {:else if engines.length === 0}
    <p class="empty">{t.engines.empty}</p>
  {:else}
    <div class="engines">
      {#each engines as e (e.path)}
        <button class="engine" class:on={selectedPath === e.path} onclick={() => select(e)}>
          <b>UE {e.version}{#if preview[e.path]}<span class="preview">{" · "}{preview[e.path]}</span>{/if}</b>
          <small>{e.path}</small>
          {#if e.source === "Registry"}<span class="badge">{t.engines.sourceBuild}</span>{/if}
          {#if !e.editorExe}<span class="badge warn">{t.engines.noEditor}</span>{/if}
          {#if extra[e.path]?.parts.length}
            <span class="parts">{#each extra[e.path].parts as p (p)}<span class="badge">{p}</span>{/each}</span>
          {/if}
        </button>
      {/each}
    </div>

    {#if selected && selected.source === "Launcher"}
      {@const sel = selected}
      {@const upd = updateFor(sel)}
      <div class="actions">
        {#if upd}
          <span class="muted">{upd.installedVersion} → {upd.latestVersion}</span>
          <button class="btn" disabled={jobRunning()} onclick={() => doUpdateEngine(sel.path, nameOf(sel))}>{t.motor.update}</button>
        {/if}
        {#if extra[sel.path]?.byEasyue}
          <button class="btn ghost" onclick={() => prereqs(sel.path)}>{t.motor.prereqs}</button>
        {/if}
        <button class="btn ghost" disabled={jobRunning() || !epic.auth.loggedIn} onclick={() => (partsFor = { path: sel.path, name: nameOf(sel) })}>{t.motor.editParts}</button>
        <button class="btn ghost" disabled={jobRunning()} onclick={() => askDelete(nameOf(sel), sel.path)}>{t.motor.delete}</button>
      </div>
    {/if}

    {#if selected}
      <div class="view-head sub">
        <button class="fold" aria-expanded={open.plugins} onclick={() => toggle("plugins")}>
          <span class="caret">{open.plugins ? "▾" : "▸"}</span>
          <h2>{t.engines.plugins} <span class="muted">· UE {selected.version}</span></h2>
        </button>
        <span class="head-right">
          {#if plugins}<span class="muted">{t.engines.pluginCount(plugins.length)}</span>{/if}
          {#if selected.source === "Launcher"}
            <button class="btn" disabled={jobRunning()} onclick={() => (installFor = selected)}>{t.install.installPlugin}</button>
          {/if}
        </span>
      </div>
      {#if !open.plugins}
        <!-- folded -->
      {:else if plugins === null}
        <p class="empty">…</p>
      {:else if plugins.length === 0}
        <p class="empty">{t.engines.noPlugins}</p>
      {:else}
        <ul class="pgrid">
          {#each plugins as p (p.folderName)}
            <li class="pcard" title={p.path}>
              <div class="thumb">
                {#if p.thumbnailUrl && !noThumb[p.folderName]}
                  <img src={p.thumbnailUrl} alt="" loading="lazy" onerror={() => (noThumb[p.folderName] = true)} />
                {/if}
              </div>
              <div class="pinfo">
                <div class="name">{p.displayName}</div>
                <small class="muted">{p.createdBy ?? ""}</small>
                <div class="pmeta">
                  {#if p.versionName}<span class="badge">v{p.versionName}</span>{/if}
                  <span class="badge" class:accent={p.isFab}>{p.isFab ? t.engines.fab : t.engines.local}</span>
              {#if p.canUndo && selected}
                {@const enginePath = selected.path}
                <button class="btn ghost small" disabled={jobRunning()} onclick={() => doUndo(enginePath, p.folderName)}>{t.install.undo}</button>
              {/if}
                </div>
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    {/if}

    <div class="view-head sub lib">
      <button class="fold" aria-expanded={open.library} onclick={() => toggle("library")}>
        <span class="caret">{open.library ? "▾" : "▸"}</span>
        <h2>{t.lib.title}</h2>
      </button>
    </div>
    {#if open.library}<FabLibrary />{/if}
  {/if}
</section>

{#if installFor}
  <InstallDialog engine={installFor} onclose={() => (installFor = null)} />
{/if}

{#if partsFor}
  {@const pf = partsFor}
  <EnginePartsDialog enginePath={pf.path} name={pf.name} onclose={() => (partsFor = null)} />
{/if}

{#if installEngineOpen}
  <EngineInstallDialog onclose={() => (installEngineOpen = false)} />
{/if}

{#if confirmDelete}
  {@const d = confirmDelete}
  <ConfirmDialog
    text={d.bytes === null ? t.motor.measuring : t.motor.deleteConfirm(d.name, gb(d.bytes), d.path)}
    confirmLabel={t.motor.deleteBtn}
    disabled={d.bytes === null || jobRunning()}
    onconfirm={() => doDeleteEngine(d.path, d.name)}
    onclose={() => (confirmDelete = null)}
  />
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
  .preview { color: var(--accent); font-weight: 600; }
  .engine small { color: var(--muted); font-size: 11px; }
  .parts { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 2px; max-width: 260px; }
  .actions { display: flex; align-items: center; justify-content: flex-end; gap: 10px; margin: -14px 0 20px; }
  .unfinished {
    display: flex; align-items: center; gap: 12px; padding: 10px 14px; margin-bottom: 14px;
    border: 1px solid #4a3a22; border-radius: 10px; background: var(--accent-soft);
  }
  .unfinished .info { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .unfinished small { font-size: 11px; }
  .head-right { display: flex; align-items: center; gap: 12px; }
  .small { padding: 2px 8px; font-size: 11px; }
  .sub h2 { font-size: 14px; font-weight: 600; margin: 0; }
  .fold { display: flex; align-items: center; gap: 8px; background: none; border: 0; color: inherit; padding: 0; cursor: pointer; }
  .caret { color: var(--muted); width: 12px; font-size: 12px; }
  .lib { margin-top: 28px; }
  .pgrid {
    list-style: none; margin: 0; padding: 0;
    display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 12px;
  }
  .pcard { background: var(--sidebar); border: 1px solid var(--border); border-radius: 10px; overflow: hidden; display: flex; flex-direction: column; }
  .pcard:hover { border-color: var(--accent); }
  .thumb { aspect-ratio: 16 / 9; background: var(--border); overflow: hidden; }
  .thumb img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .pinfo { padding: 8px 10px 10px; display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .pinfo small { font-size: 11px; }
  .name { font-size: 13px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pmeta { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; margin-top: 4px; }
</style>
