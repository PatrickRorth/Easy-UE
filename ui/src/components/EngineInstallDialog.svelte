<script lang="ts">
  // Install a new engine: version, folder, parts, space and time.
  import { engineParts, freeSpace, listInstallableEngines, pickFolder, type NewEngine, type PartsView } from "../lib/api";
  import { etaText, gb } from "../lib/format";
  import { t } from "../lib/strings";
  import { doInstallEngine, engineLabel, jobRunning } from "../lib/updates.svelte";

  let { appName: preset, onclose }: { appName?: string; onclose: () => void } = $props();

  let versions = $state<NewEngine[] | null>(null);
  let appName = $state("");
  let parts = $state<PartsView | null>(null);
  let folder = $state("");
  let chosen = $state<Record<string, boolean>>({});
  let free = $state<number | null>(null);
  let error = $state<string | null>(null);

  async function loadVersions() {
    try {
      versions = await listInstallableEngines();
      const pick = versions.find((v) => v.appName === preset) ?? versions[0];
      if (pick) choose(pick.appName);
    } catch (e) {
      error = String(e);
    }
  }
  loadVersions();

  async function choose(name: string) {
    appName = name;
    parts = null;
    error = null;
    try {
      const p = await engineParts(name);
      if (appName !== name) return;
      parts = p;
      folder = p.defaultFolder;
      free = p.freeBytes;
      chosen = Object.fromEntries(p.parts.map((x) => [x.tag, x.defaultOn]));
    } catch (e) {
      error = String(e);
    }
  }

  async function browse() {
    const picked = await pickFolder();
    if (!picked) return;
    // Like Epic: the picked folder gets a UE_x.y folder inside it.
    const last = picked.replace(/[\\/]+$/, "").split(/[\\/]/).pop() ?? "";
    folder = last.toLowerCase() === appName.toLowerCase() ? picked : `${picked.replace(/[\\/]+$/, "")}\\${appName}`;
    refreshFree();
  }

  let freeTimer: ReturnType<typeof setTimeout> | undefined;
  function refreshFree() {
    clearTimeout(freeTimer);
    freeTimer = setTimeout(async () => {
      try {
        free = await freeSpace(folder);
      } catch {
        free = null;
      }
    }, 300);
  }

  const download = $derived(
    parts ? parts.baseBytes + parts.parts.filter((p) => chosen[p.tag]).reduce((a, p) => a + p.bytes, 0) : 0,
  );
  // Same rule as the backend: 10 % extra room.
  const need = $derived(Math.ceil(download * 1.1));
  const enough = $derived(free === null || free >= need);
  const eta = $derived(parts && parts.rateBps > 0 ? etaText(download / parts.rateBps) : "");

  function install() {
    const tags = Object.keys(chosen).filter((k) => chosen[k]);
    doInstallEngine(appName, folder.trim(), tags);
    onclose();
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape") onclose(); }} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={onclose}>
  <div class="dialog" role="dialog" aria-modal="true" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <div class="head">
      <h2>{t.motor.dialogTitle}</h2>
      <button class="btn ghost" onclick={onclose}>{t.install.close}</button>
    </div>

    {#if error}
      <p class="muted">{error}</p>
    {/if}

    {#if versions === null && !error}
      <p class="muted">{t.install.loading}</p>
    {:else if versions && versions.length === 0}
      <p class="muted">{t.motor.noneInstallable}</p>
    {:else if versions}
      <label class="field">
        <span>{t.motor.version}</span>
        <select class="input" value={appName} onchange={(e) => choose((e.currentTarget as HTMLSelectElement).value)}>
          {#each versions as v (v.appName)}
            <option value={v.appName}>{engineLabel(v.appName)} ({v.version})</option>
          {/each}
        </select>
      </label>

      {#if parts === null && !error}
        <p class="muted">{t.install.loading}</p>
      {:else if parts}
        <label class="field">
          <span>{t.motor.folder}</span>
          <span class="folder">
            <input class="input wide" bind:value={folder} oninput={refreshFree} />
            <button class="btn ghost" onclick={browse}>{t.motor.choose}</button>
          </span>
        </label>

        <div class="field top">
          <span>{t.motor.parts}</span>
          <ul>
            <li class="muted">{t.motor.baseAlways(gb(parts.baseBytes))}</li>
            {#each parts.parts as p (p.tag)}
              <li>
                <label><input type="checkbox" bind:checked={chosen[p.tag]} /> {p.label}</label>
                <span class="muted">{gb(p.bytes)} GB</span>
              </li>
            {/each}
          </ul>
        </div>

        <p class:warn={!enough}>
          {free === null ? t.motor.needNoFree(gb(need), eta) : t.motor.need(gb(need), gb(free), eta)}
          {#if !enough}<br />{t.motor.noSpace}{/if}
        </p>

        <div class="row">
          <button class="btn ghost" onclick={onclose}>{t.motor.cancel}</button>
          <button class="btn" disabled={!enough || !folder.trim() || jobRunning()} onclick={install}>{t.install.install}</button>
        </div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .head { display: flex; align-items: center; justify-content: space-between; }
  .field { display: grid; grid-template-columns: 70px 1fr; align-items: center; gap: 10px; }
  .field.top { align-items: start; }
  .folder { display: flex; gap: 8px; }
  .wide { flex: 1; width: auto; }
  select.input { width: auto; }
  ul { list-style: none; margin: 0; padding: 0; max-height: 240px; overflow-y: auto; }
  li { display: flex; justify-content: space-between; gap: 12px; padding: 4px 0; }
  li label { display: flex; align-items: center; gap: 8px; }
  p { margin: 0; font-size: 13px; }
  .warn { color: #f08a8a; }
</style>
