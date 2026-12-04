<script lang="ts">
  // The whole Fab library (F6): search, category, type, and the action that fits each product.
  import { listLibrary, type LibItem, type LibKind } from "../lib/api";
  import { t } from "../lib/strings";
  import { jobRunning, jobs } from "../lib/updates.svelte";
  import InstallDialog from "./InstallDialog.svelte";
  import ProjectAddDialog from "./ProjectAddDialog.svelte";
  import CreateProjectDialog from "./CreateProjectDialog.svelte";

  const PAGE = 60;

  let items = $state<LibItem[] | null>(null);
  let query = $state("");
  let category = $state("");
  let kind = $state<LibKind | "all">("all");
  let limit = $state(PAGE);
  let noImg = $state<Record<string, boolean>>({});
  let dialog = $state<{ kind: LibKind; item: LibItem } | null>(null);

  async function load() {
    items = await listLibrary().catch(() => []);
  }
  load();

  // The library is refreshed by each check; reload when a job or check ends.
  let seen = jobs.changed;
  $effect(() => {
    const c = jobs.changed;
    if (c !== seen) {
      seen = c;
      load();
    }
  });

  const categories = $derived.by(() => {
    const n = new Map<string, number>();
    for (const i of items ?? []) for (const c of i.categories) n.set(c, (n.get(c) ?? 0) + 1);
    return [...n.entries()].sort((a, b) => a[0].localeCompare(b[0])).map(([name, count]) => ({ name, count }));
  });

  const kinds: (LibKind | "all")[] = ["all", "plugin", "assetPack", "project", "other"];
  const kindCount = (k: LibKind | "all") => (items ?? []).filter((i) => k === "all" || i.kind === k).length;

  const shown = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return (items ?? []).filter(
      (i) => (kind === "all" || i.kind === kind) && (!category || i.categories.includes(category)) && (!q || i.title.toLowerCase().includes(q)),
    );
  });

  // A new search starts at the top of the list again.
  $effect(() => {
    void query;
    void category;
    void kind;
    limit = PAGE;
  });

  const action = (k: LibKind) =>
    k === "plugin" ? t.lib.installToEngine : k === "assetPack" ? t.lib.addToProject : k === "project" ? t.lib.createProject : null;
</script>

<div class="filters">
  <input class="input search" placeholder={t.lib.search} bind:value={query} />
  <select class="input" bind:value={category}>
    <option value="">{t.lib.allCategories}</option>
    {#each categories as c (c.name)}<option value={c.name}>{c.name} ({c.count})</option>{/each}
  </select>
  <span class="muted count">{t.lib.count(shown.length, items?.length ?? 0)}</span>
</div>
<div class="chips">
  {#each kinds as k (k)}
    <button class="chip" class:on={kind === k} onclick={() => (kind = k)}>{t.lib.kinds[k]} <span class="muted">{kindCount(k)}</span></button>
  {/each}
</div>

{#if items === null}
  <p class="empty">…</p>
{:else if items.length === 0}
  <p class="empty">{t.lib.empty}</p>
{:else if shown.length === 0}
  <p class="empty">{t.lib.noMatch}</p>
{:else}
  <ul class="grid">
    {#each shown.slice(0, limit) as i (i.assetId)}
      {@const label = action(i.kind)}
      <li class="card" title={i.title}>
        <div class="thumb">
          {#if i.image && !noImg[i.assetId]}
            <img src={i.image} alt="" loading="lazy" onerror={() => (noImg[i.assetId] = true)} />
          {/if}
          <span class="badge kind">{t.lib.kindOne[i.kind]}</span>
        </div>
        <div class="info">
          <div class="name">{i.title}</div>
          <small class="muted">{i.engines.length ? `UE ${i.engines[0]}${i.engines.length > 1 ? `–${i.engines[i.engines.length - 1]}` : ""}` : ""}</small>
          {#if label}
            <button
              class="btn small"
              disabled={!i.windows || jobRunning()}
              title={i.windows ? "" : t.lib.noWindows}
              onclick={() => (dialog = { kind: i.kind, item: i })}>{i.windows ? label : t.lib.noWindows}</button>
          {:else}
            <small class="muted">{t.lib.unknownKind}</small>
          {/if}
        </div>
      </li>
    {/each}
  </ul>
  {#if shown.length > limit}
    <div class="more"><button class="btn ghost" onclick={() => (limit += PAGE)}>{t.lib.more} ({shown.length - limit})</button></div>
  {/if}
{/if}

{#if dialog?.kind === "plugin"}
  <InstallDialog assetId={dialog.item.assetId} onclose={() => (dialog = null)} />
{:else if dialog?.kind === "assetPack"}
  <ProjectAddDialog assetId={dialog.item.assetId} title={dialog.item.title} onclose={() => (dialog = null)} />
{:else if dialog?.kind === "project"}
  <CreateProjectDialog assetId={dialog.item.assetId} title={dialog.item.title} onclose={() => (dialog = null)} />
{/if}

<style>
  .filters { display: flex; gap: 10px; align-items: center; margin-bottom: 10px; }
  .search { flex: 1; min-width: 0; }
  .count { white-space: nowrap; font-size: 12px; }
  .chips { display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 14px; }
  .chip {
    border: 1px solid var(--border); background: transparent; color: inherit; border-radius: 999px;
    padding: 4px 12px; font-size: 12px; cursor: pointer;
  }
  .chip.on { border-color: var(--accent); background: var(--accent-soft); }
  .grid {
    list-style: none; margin: 0; padding: 0;
    display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 12px;
  }
  .card { background: var(--sidebar); border: 1px solid var(--border); border-radius: 10px; overflow: hidden; display: flex; flex-direction: column; }
  .card:hover { border-color: var(--accent); }
  .thumb { position: relative; aspect-ratio: 16 / 9; background: var(--border); }
  .thumb img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .kind { position: absolute; left: 6px; top: 6px; background: rgba(0, 0, 0, 0.82); color: #fff; font-weight: 600; border-color: rgba(255, 255, 255, 0.25); }
  .info { padding: 8px 10px 10px; display: flex; flex-direction: column; gap: 4px; flex: 1; }
  .name { font-size: 13px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .info small { font-size: 11px; }
  .info .btn { margin-top: auto; align-self: flex-start; }
  .small { padding: 3px 10px; font-size: 12px; }
  .more { display: flex; justify-content: center; margin-top: 14px; }
</style>
