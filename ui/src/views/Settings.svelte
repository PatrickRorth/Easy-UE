<script lang="ts">
  import { addProjectFolder, getSettings, pickFolder, removeProjectFolder, type Settings } from "../lib/api";
  import { lang, languages, t } from "../lib/strings";
  import { showToast } from "../lib/toast.svelte";
  import { getAutostart, logout, setAutostart, setLanguage, startLogin } from "../lib/api";
  import { epic, jobs, reloadEngineJobs } from "../lib/updates.svelte";

  async function act(f: () => Promise<void>) {
    try {
      await f();
    } catch (e) {
      showToast(t.error(e));
    }
  }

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
  reloadEngineJobs();

  let autostart = $state<boolean | null>(null);
  getAutostart().then((v) => (autostart = v)).catch(() => {});
  async function toggleAutostart(e: Event) {
    const want = (e.currentTarget as HTMLInputElement).checked;
    try {
      autostart = await setAutostart(want);
    } catch (err) {
      showToast(t.error(err));
      autostart = !want;
    }
  }

  async function changeLanguage(e: Event) {
    const want = (e.currentTarget as HTMLSelectElement).value;
    try {
      await setLanguage(want);
      location.reload();
    } catch (err) {
      showToast(t.error(err));
    }
  }

  async function add() {
    const folder = await pickFolder();
    if (folder) run(() => addProjectFolder(folder));
  }
</script>

<section class="view">
  <div class="view-head"><h1>{t.settings.title}</h1></div>

  <h2>{t.settings.account}</h2>
  <div class="account">
    {#if epic.auth.loggedIn}
      <span>{t.settings.loggedInAs(epic.auth.displayName ?? "?")}</span>
      <button class="btn ghost" onclick={() => act(logout)}>{t.settings.logout}</button>
    {:else if epic.auth.offline}
      <span class="muted">{t.settings.offline}</span>
      <button class="btn ghost" onclick={() => act(logout)}>{t.settings.logout}</button>
    {:else}
      <button class="btn" onclick={() => act(startLogin)}>{t.settings.login}</button>
      <span class="muted">{t.settings.loginHelp}</span>
    {/if}
  </div>
  {#if jobs.sync.pending > 0}
    <p class="muted help">{t.sync.waiting}</p>
  {/if}

  {#if autostart !== null}
    <label class="check">
      <input type="checkbox" checked={autostart} onchange={toggleAutostart} />
      <span>{t.settings.autostart}</span>
    </label>
    <p class="muted help">{t.settings.autostartHelp}</p>
  {/if}

  <h2>{t.settings.language}</h2>
  <select class="input lang" value={lang} onchange={changeLanguage}>
    {#each languages as l (l.code)}
      <option value={l.code}>{l.name}</option>
    {/each}
  </select>
  <p class="muted help">{t.settings.languageHelp}</p>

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
  .account { display: flex; align-items: center; gap: 12px; margin: 8px 0 26px; }
  .help { margin: 0 0 14px; max-width: 560px; }
  .check { display: flex; align-items: center; gap: 8px; margin: 0 0 4px; cursor: pointer; }
  .check + .help { margin-bottom: 26px; }
  .lang { width: auto; margin: 4px 0 6px; }
  .lang + .help { margin-bottom: 26px; }
  ul { list-style: none; margin: 0 0 14px; padding: 0; max-width: 640px; }
  li {
    display: flex; align-items: center; justify-content: space-between; gap: 12px;
    padding: 8px 12px; border: 1px solid var(--border); border-radius: var(--radius); margin-bottom: 6px;
  }
</style>
