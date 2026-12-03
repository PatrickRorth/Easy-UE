<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { launchProject, listProjects, type ProjectView } from "../lib/api";
  import { folderOf, hueOf, majorMinor, relativeDate } from "../lib/format";
  import { t } from "../lib/strings";
  import { showToast } from "../lib/toast.svelte";
  import UpdatePill from "../components/UpdatePill.svelte";

  let projects = $state<ProjectView[] | null>(null);
  let query = $state("");
  let broken = $state<Record<string, boolean>>({});

  const shown = $derived(
    (projects ?? []).filter((p) => p.name.toLowerCase().includes(query.trim().toLowerCase())),
  );

  async function load() {
    try {
      projects = await listProjects();
    } catch (e) {
      projects = [];
      showToast(t.error(e));
    }
  }
  load();

  // One launch per project per few seconds: a double-click must not start several editors.
  const launching = new Set<string>();

  async function open(p: ProjectView) {
    if (launching.has(p.uprojectPath)) return;
    launching.add(p.uprojectPath);
    setTimeout(() => launching.delete(p.uprojectPath), 5000);
    showToast(t.projects.launching(p.name), 2500);
    try {
      await launchProject(p.uprojectPath);
    } catch (e) {
      showToast(t.error(e));
    }
  }

  const shot = (p: ProjectView) => convertFileSrc(`${folderOf(p.uprojectPath)}\\Saved\\AutoScreenshot.png`);
</script>

<section class="view">
  <div class="view-head">
    <h1>{t.projects.title}</h1>
    <UpdatePill />
    <input class="input" placeholder={t.projects.search} bind:value={query} />
  </div>

  {#if projects === null}
    <p class="empty">{t.projects.loading}</p>
  {:else if projects.length === 0}
    <p class="empty">{t.projects.empty}</p>
  {:else if shown.length === 0}
    <p class="empty">{t.projects.noMatch}</p>
  {:else}
    <ul>
      {#each shown as p (p.uprojectPath)}
        {@const ok = !!p.editorExe}
        <li title={p.uprojectPath} ondblclick={() => ok && open(p)}>
          <div class="thumb" style="--h:{hueOf(p.name)}">
            {#if !broken[p.uprojectPath]}
              <img src={shot(p)} alt="" onerror={() => (broken[p.uprojectPath] = true)} />
            {/if}
          </div>
          <div class="name">
            {p.name}
            <small>{relativeDate(p.lastOpened)}</small>
          </div>
          {#if ok}
            <span class="badge">{majorMinor(p.engineVersion)}</span>
          {:else}
            <span class="badge warn">{t.projects.engineMissing(p.engineAssociation)}</span>
          {/if}
          <button class="play" disabled={!ok} aria-label={t.projects.open} onclick={() => open(p)} ondblclick={(e) => e.stopPropagation()}>▶</button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  ul { list-style: none; margin: 0; padding: 0; }
  li {
    display: flex; align-items: center; gap: 14px; padding: 9px 10px; border-radius: var(--radius);
  }
  li:hover { background: var(--hover); }
  .thumb {
    width: 36px; height: 36px; border-radius: 8px; overflow: hidden; flex: none;
    background: linear-gradient(135deg, hsl(var(--h) 75% 60%), hsl(calc(var(--h) + 30) 60% 38%));
  }
  .thumb img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .name { flex: 1; min-width: 0; font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .name small { display: block; color: var(--muted); font-size: 11px; margin-top: 1px; }
  .play {
    width: 32px; height: 32px; border-radius: 50%; border: 0; background: transparent;
    color: var(--accent); font-size: 14px; flex: none;
  }
  .play:hover:not(:disabled) { background: var(--accent-soft); }
  .play:disabled { color: #44464e; }
</style>
