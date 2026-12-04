<script lang="ts">
  // "Opret projekt" (F6): a complete Fab project into a new folder.
  import { createProjectTargets, pickFolder, type CreateTargets } from "../lib/api";
  import { t } from "../lib/strings";
  import { doCreateProject, jobRunning } from "../lib/updates.svelte";

  let { assetId, title, onclose }: { assetId: string; title: string; onclose: () => void } = $props();

  let info = $state<CreateTargets | null>(null);
  let error = $state<string | null>(null);
  let name = $state("");
  let parent = $state("");
  let engine = $state("");

  $effect(() => {
    createProjectTargets(assetId)
      .then((v) => {
        info = v;
        name = v.defaultName;
        parent = v.defaultParent;
        engine = v.engines.find((e) => e.fits)?.version ?? v.engines[0]?.version ?? "";
      })
      .catch((e) => (error = String(e)));
  });

  const chosen = $derived(info?.engines.find((e) => e.version === engine));
  const bad = $derived(/[\\/:*?"<>|]/.test(name) || name.trim() === "" || /[. ]$/.test(name));

  async function choose() {
    const p = await pickFolder();
    if (p) parent = p;
  }

  function create() {
    doCreateProject(assetId, parent, name.trim(), engine, title);
    onclose();
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape") onclose(); }} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={onclose}>
  <div class="dialog" role="dialog" aria-modal="true" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <div class="head">
      <h2>{t.lib.create.title} · {title}</h2>
      <button class="btn ghost" onclick={onclose}>{t.install.close}</button>
    </div>
    {#if error}
      <p class="muted">{error}</p>
    {:else if info === null}
      <p class="muted">{t.lib.create.loading}</p>
    {:else if info.engines.length === 0}
      <p class="muted">{t.lib.create.noEngine}</p>
    {:else}
      <div class="form">
        <label for="cp-name">{t.lib.create.name}</label>
        <input id="cp-name" class="input" bind:value={name} />
        <label for="cp-parent">{t.lib.create.folder}</label>
        <div class="row">
          <input id="cp-parent" class="input" bind:value={parent} />
          <button class="btn ghost" onclick={choose}>{t.lib.create.choose}</button>
        </div>
        <label for="cp-engine">{t.lib.create.engine}</label>
        <select id="cp-engine" class="input" bind:value={engine}>
          {#each info.engines as e (e.version)}
            <option value={e.version}>UE {e.version}{e.fits ? "" : ` · ${t.lib.create.madeFor(e.packVersion ?? "?")}`}</option>
          {/each}
        </select>
      </div>
      <p class="muted where">{parent}{parent.endsWith("\\") ? "" : "\\"}{name.trim()}</p>
      {#if chosen && !chosen.fits}<p class="muted">{t.lib.create.olderNote(chosen.packVersion ?? "?", chosen.version)}</p>{/if}
      {#if bad}<p class="warn">{t.lib.create.badName}</p>{/if}
      <div class="foot">
        <button class="btn ghost" onclick={onclose}>{t.lib.create.cancel}</button>
        <button class="btn" disabled={bad || !parent || !engine || jobRunning()} onclick={create}>{t.lib.create.create}</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .head { display: flex; align-items: center; justify-content: space-between; }
  h2 { font-size: 15px; font-weight: 600; margin: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .form { display: grid; grid-template-columns: 90px 1fr; gap: 10px; align-items: center; }
  .row { display: flex; gap: 8px; }
  .row .input { flex: 1; min-width: 0; }
  .where { font-size: 12px; word-break: break-all; margin: 0; }
  .warn { color: #e5866b; font-size: 12px; margin: 0; }
  .foot { display: flex; justify-content: flex-end; gap: 10px; }
</style>
