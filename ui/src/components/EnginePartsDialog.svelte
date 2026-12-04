<script lang="ts">
  // "Ret dele" (F6): add or remove parts of an installed engine.
  import { installedParts, type PartsView } from "../lib/api";
  import { etaText, gb } from "../lib/format";
  import { t } from "../lib/strings";
  import { doChangeEngineParts, jobRunning } from "../lib/updates.svelte";

  let { enginePath, name, onclose }: { enginePath: string; name: string; onclose: () => void } = $props();

  let parts = $state<PartsView | null>(null);
  let chosen = $state<Record<string, boolean>>({});
  let error = $state<string | null>(null);

  $effect(() => {
    installedParts(enginePath)
      .then((p) => {
        parts = p;
        chosen = Object.fromEntries(p.parts.map((x) => [x.tag, x.defaultOn]));
      })
      .catch((e) => (error = String(e)));
  });

  const added = $derived(parts ? parts.parts.filter((p) => chosen[p.tag] && !p.defaultOn) : []);
  const removed = $derived(parts ? parts.parts.filter((p) => !chosen[p.tag] && p.defaultOn) : []);
  // Upper bound: files shared with an installed part are not downloaded again.
  const addBytes = $derived(added.reduce((a, p) => a + p.bytes, 0));
  const removeBytes = $derived(removed.reduce((a, p) => a + p.bytes, 0));
  const need = $derived(Math.ceil(addBytes * 1.1));
  const enough = $derived(!parts || parts.freeBytes === null || parts.freeBytes >= need);
  const eta = $derived(parts && parts.rateBps > 0 ? etaText(addBytes / parts.rateBps) : "");

  function apply() {
    doChangeEngineParts(enginePath, name, Object.keys(chosen).filter((k) => chosen[k]));
    onclose();
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape") onclose(); }} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={onclose}>
  <div class="dialog" role="dialog" aria-modal="true" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <div class="head">
      <h2>{t.motor.editTitle(name)}</h2>
      <button class="btn ghost" onclick={onclose}>{t.install.close}</button>
    </div>

    {#if error}
      <p class="muted">{error}</p>
    {:else if parts === null}
      <p class="muted">{t.install.loading}</p>
    {:else}
      <p class="muted">{t.motor.editHint}</p>
      <ul>
        <li class="muted">{t.motor.baseAlways(gb(parts.baseBytes))}</li>
        {#each parts.parts as p (p.tag)}
          <li>
            <label><input type="checkbox" bind:checked={chosen[p.tag]} /> {p.label}</label>
            <span class="muted">{gb(p.bytes)} GB</span>
          </li>
        {/each}
      </ul>

      {#if added.length === 0 && removed.length === 0}
        <p class="muted">{t.motor.editNone}</p>
      {:else}
        <p class:warn={!enough}>
          {#if added.length}{t.motor.editAdd(gb(addBytes), eta)}{/if}
          {#if added.length && removed.length}<br />{/if}
          {#if removed.length}{t.motor.editRemove(gb(removeBytes))}{/if}
          {#if !enough}<br />{t.motor.noSpace}{/if}
        </p>
      {/if}

      <div class="row">
        <button class="btn ghost" onclick={onclose}>{t.motor.cancel}</button>
        <button class="btn" disabled={!enough || (added.length === 0 && removed.length === 0) || jobRunning()} onclick={apply}>{t.motor.editApply}</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .head { display: flex; align-items: center; justify-content: space-between; }
  h2 { font-size: 15px; font-weight: 600; margin: 0; }
  ul { list-style: none; margin: 0; padding: 0; max-height: 280px; overflow-y: auto; }
  li { display: flex; justify-content: space-between; gap: 12px; padding: 4px 0; }
  li label { display: flex; align-items: center; gap: 8px; }
  p { margin: 0; font-size: 13px; }
  .warn { color: #f08a8a; }
</style>
