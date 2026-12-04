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
        <li class="card" class:off={!ok} title={p.uprojectPath} ondblclick={() => ok && open(p)}>
          <div class="thumb" style="--h:{hueOf(p.name)}">
            {#if !broken[p.uprojectPath]}
              <img src={shot(p)} alt="" onerror={() => (broken[p.uprojectPath] = true)} />
            {/if}
            <button class="play" disabled={!ok} aria-label={t.projects.open} onclick={() => open(p)} ondblclick={(e) => e.stopPropagation()}>▶</button>
          </div>
          <div class="info">
            <div class="name">{p.name}</div>
            <div class="meta">
              <small>{relativeDate(p.lastOpened)}</small>
              {#if ok}
                <span class="badge">{majorMinor(p.engineVersion)}</span>
              {:else}
                <span class="badge warn">{t.projects.engineMissing(p.engineAssociation)}</span>
              {/if}
            </div>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  ul {
    list-style: none; margin: 0; padding: 0;
    display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 14px;
  }
  .card {
    background: var(--sidebar); border: 1px solid var(--border); border-radius: 10px; overflow: hidden;
    transition: border-color 0.12s, transform 0.12s;
  }
  .card:hover { border-color: var(--accent); transform: translateY(-2px); }
  .card.off:hover { border-color: var(--border); transform: none; }
  .thumb {
    position: relative; aspect-ratio: 16 / 9; overflow: hidden;
    background: linear-gradient(135deg, hsl(var(--h) 75% 60%), hsl(calc(var(--h) + 30) 60% 38%));
  }
  .thumb img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .card.off .thumb { filter: grayscale(0.8) brightness(0.6); }
  .info { padding: 10px 12px 12px; }
  .name { font-size: 14px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .meta { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-top: 6px; min-width: 0; }
  .meta small { color: var(--muted); font-size: 11px; white-space: nowrap; }
  .meta .badge { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .play {
    position: absolute; right: 8px; bottom: 8px; width: 36px; height: 36px; border-radius: 50%; border: 0;
    background: rgba(0, 0, 0, 0.6); color: var(--accent); font-size: 14px;
  }
  .play:hover:not(:disabled) { background: rgba(0, 0, 0, 0.8); }
  .play:disabled { display: none; }
</style>
