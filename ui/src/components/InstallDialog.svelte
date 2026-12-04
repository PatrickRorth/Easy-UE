<script lang="ts">
  // Two modes: pick a plugin for one engine, or pick an engine for one asset.
  import { listEngines, listInstallCandidates, type Engine, type InstallCandidate } from "../lib/api";
  import { t } from "../lib/strings";
  import { buildLabel, doInstall, jobRunning } from "../lib/updates.svelte";

  type Props = { engine: Engine; assetId?: undefined; onclose: () => void } | { engine?: undefined; assetId: string; onclose: () => void };
  let { engine, assetId, onclose }: Props = $props();

  let query = $state("");
  let candidates = $state<InstallCandidate[] | null>(null);
  let targets = $state<{ engine: Engine; c: InstallCandidate }[] | null>(null);
  let error = $state<string | null>(null);

  async function load() {
    try {
      if (engine) {
        candidates = await listInstallCandidates(engine.path);
      } else {
        const engines = (await listEngines()).filter((e) => e.source === "Launcher");
        const found: { engine: Engine; c: InstallCandidate }[] = [];
        for (const e of engines) {
          const c = (await listInstallCandidates(e.path)).find((x) => x.assetId === assetId);
          if (c) found.push({ engine: e, c });
        }
        targets = found;
      }
    } catch (e) {
      error = String(e);
    }
  }
  load();

  const shown = $derived(
    (candidates ?? []).filter((c) => c.title.toLowerCase().includes(query.trim().toLowerCase())),
  );

  function install(e: Engine, c: InstallCandidate) {
    doInstall(e.path, c);
    onclose();
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape") onclose(); }} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={onclose}>
  <div class="dialog" role="dialog" aria-modal="true" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <div class="head">
      <h2>{engine ? `${t.install.installPlugin.replace("…", "")} · UE ${engine.version}` : t.install.chooseEngine}</h2>
      <button class="btn ghost" onclick={onclose}>{t.install.close}</button>
    </div>
    {#if error}
      <p class="muted">{error}</p>
    {:else if engine}
      <!-- svelte-ignore a11y_autofocus -->
      <input class="search" placeholder={t.install.search} bind:value={query} autofocus />
      {#if candidates === null}
        <p class="muted">{t.install.loading}</p>
      {:else if candidates.length === 0}
        <p class="muted">{t.install.noneForEngine(engine.version)} {t.install.noLibrary}</p>
      {:else}
        <ul>
          {#each shown as c (c.assetId)}
            <li>
              <div class="info"><div class="title">{c.title}</div><small class="muted">{buildLabel(c.buildVersion)}</small></div>
              <button class="btn" disabled={jobRunning()} onclick={() => install(engine, c)}>{t.install.install}</button>
            </li>
          {/each}
        </ul>
      {/if}
    {:else if targets === null}
      <p class="muted">{t.install.loading}</p>
    {:else if targets.length === 0}
      <p class="muted">{t.install.noEngine}</p>
    {:else}
      <ul>
        {#each targets as x (x.engine.path)}
          <li>
            <div class="info"><div class="title">UE {x.engine.version}</div><small class="muted">{x.engine.path}</small></div>
            <button class="btn" disabled={jobRunning()} onclick={() => install(x.engine, x.c)}>{t.install.install}</button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.5); z-index: 50; display: grid; place-items: center; }
  .dialog {
    width: min(560px, 92vw); max-height: 76vh; display: flex; flex-direction: column; gap: 10px;
    background: var(--sidebar); border: 1px solid var(--border); border-radius: 10px; padding: 16px;
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.5);
  }
  .head { display: flex; align-items: center; justify-content: space-between; }
  h2 { font-size: 15px; font-weight: 600; margin: 0; }
  .search {
    background: var(--bg, #1b1c20); border: 1px solid var(--border); border-radius: var(--radius);
    color: inherit; padding: 8px 10px; font: inherit;
  }
  ul { list-style: none; margin: 0; padding: 0; overflow-y: auto; }
  li { display: flex; align-items: center; gap: 12px; padding: 8px; border-radius: var(--radius); }
  li:hover { background: var(--hover); }
  .info { flex: 1; min-width: 0; }
  .title { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  small { font-size: 11px; }
</style>
