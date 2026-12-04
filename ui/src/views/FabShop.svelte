<script lang="ts">
  // fab.com in a native view under EasyUE's own install bar (spec F5 5.1-5.3).
  import { onDestroy, onMount } from "svelte";
  import { checkNow, fabBar, fabCurrentUrl, fabHide, fabNav, fabShow, onFabInstall, onFabPage, type FabBar } from "../lib/api";
  import { fabVisible, POLL_MAX, POLL_MS } from "../lib/fabLayer";
  import { t } from "../lib/strings";
  import { jobs } from "../lib/updates.svelte";
  import InstallDialog from "../components/InstallDialog.svelte";
  import ProjectAddDialog from "../components/ProjectAddDialog.svelte";

  let { active }: { active: boolean } = $props();

  let slot: HTMLDivElement;
  let url = $state("");
  let bar = $state<FabBar | null>(null);
  let dialog = $state<{ kind: "plugin" | "project"; assetId: string; title: string } | null>(null);
  let polls = 0;
  let waitedOut = false;
  let lastPoll = 0;

  const visible = $derived(fabVisible(active, dialog !== null));

  function place() {
    if (!visible || !slot) return;
    const r = slot.getBoundingClientRect();
    fabShow(r.left, r.top, r.width, r.height).catch(() => {});
  }

  $effect(() => {
    if (visible) place();
    else fabHide().catch(() => {});
  });

  async function refreshBar() {
    const u = url;
    if (!u) return;
    const b = await fabBar(u, waitedOut).catch(() => null);
    // A slow answer for a page the user already left is dropped.
    if (u === url) bar = b;
  }

  function setUrl(u: string) {
    if (u === url) return;
    url = u;
    bar = null;
    polls = 0;
    waitedOut = false;
    lastPoll = Date.now();
    refreshBar();
  }

  // Fab also changes page without a navigation, so the address is read every second.
  async function tick() {
    if (!visible) return;
    const u = await fabCurrentUrl().catch(() => null);
    if (u) setUrl(u);
    const s = bar?.state;
    if (s === "checking") refreshBar();
    if (s === "notOwned" && Date.now() - lastPoll >= POLL_MS) {
      lastPoll = Date.now();
      polls++;
      if (polls >= POLL_MAX) waitedOut = true;
      await checkNow().catch(() => {});
      refreshBar();
    }
  }

  function openFor(b: FabBar | null) {
    if (!b?.assetId) return;
    if (b.state === "canInstallPlugin") dialog = { kind: "plugin", assetId: b.assetId, title: b.title ?? "" };
    if (b.state === "canAddToProject") dialog = { kind: "project", assetId: b.assetId, title: b.title ?? "" };
  }

  let timer: ReturnType<typeof setInterval>;
  let observer: ResizeObserver;
  const unlisten: (() => void)[] = [];
  onMount(() => {
    observer = new ResizeObserver(place);
    observer.observe(slot);
    window.addEventListener("resize", place);
    timer = setInterval(tick, 1000);
    onFabPage((u) => setUrl(u)).then((f) => unlisten.push(f));
    // Fab's own install button: the same dialog as the bar's button.
    onFabInstall(async (id) => {
      const b = await fabBar(`https://www.fab.com/listings/${id}`, false).catch(() => null);
      if (b && (b.state === "canInstallPlugin" || b.state === "canAddToProject")) openFor(b);
      else if (b) bar = b;
    }).then((f) => unlisten.push(f));
  });
  onDestroy(() => {
    clearInterval(timer);
    observer?.disconnect();
    window.removeEventListener("resize", place);
    unlisten.forEach((f) => f());
    fabHide().catch(() => {});
  });

  // Refresh the bar when a job ends (e.g. right after a purchase was installed).
  $effect(() => {
    void jobs.changed;
    refreshBar();
  });

  const job = $derived(jobs.install);
  const status = $derived.by(() => {
    if (job.kind === "running" && (job.job === "project" || job.job === "plugin")) {
      return t.fab.bar.busy(job.title, job.totalBytes ? Math.floor((job.doneBytes / job.totalBytes) * 100) : 0);
    }
    return null;
  });
  const text = $derived.by(() => {
    switch (bar?.state) {
      case "notOwned": return t.fab.bar.notOwned;
      case "notFoundAfterWait": return t.fab.bar.notFoundAfterWait;
      case "needLogin": return t.fab.bar.needLogin;
      case "libraryDown": return t.fab.bar.libraryDown;
      case "checking": return t.fab.bar.checking;
      case "kindFailed": return t.fab.bar.kindFailed;
      case "canInstallPlugin":
      case "canAddToProject": return t.fab.bar.owned;
      case "notInstallable": return t.fab.bar.notInstallable;
      default: return "";
    }
  });
</script>

<section class="fab">
  <div class="bar">
    <button class="btn ghost icon" title={t.fab.back} onclick={() => fabNav("back")}>◀</button>
    <button class="btn ghost icon" title={t.fab.forward} onclick={() => fabNav("forward")}>▶</button>
    <button class="btn ghost icon" title={t.fab.reload} onclick={() => fabNav("reload")}>⟳</button>
    <button class="btn ghost icon" title={t.fab.home} onclick={() => fabNav("home")}>⌂</button>
    <div class="info">
      {#if bar?.title}<b>{bar.title}</b>{/if}
      <span class="muted">{status ?? text}</span>
      {#if !status && job.kind === "failed"}<span class="err">{t.fab.bar.failed(job.message)}</span>{/if}
      {#if !status && job.kind === "done"}<span class="ok">{t.fab.bar.done(job.title)}</span>{/if}
    </div>
    {#if bar?.state === "canInstallPlugin"}
      <button class="btn" disabled={job.kind === "running"} onclick={() => openFor(bar)}>{t.fab.bar.installPlugin}</button>
    {:else if bar?.state === "canAddToProject"}
      <button class="btn" disabled={job.kind === "running"} onclick={() => openFor(bar)}>{t.fab.bar.addToProject}</button>
    {/if}
  </div>
  <div class="slot" bind:this={slot}></div>
</section>

{#if dialog?.kind === "plugin"}
  <InstallDialog assetId={dialog.assetId} onclose={() => (dialog = null)} />
{:else if dialog?.kind === "project"}
  <ProjectAddDialog assetId={dialog.assetId} title={dialog.title} onclose={() => (dialog = null)} />
{/if}

<style>
  .fab { display: flex; flex-direction: column; height: 100%; }
  .bar {
    height: 44px; flex: none; display: flex; align-items: center; gap: 6px; padding: 0 12px;
    border-bottom: 1px solid var(--border); background: var(--sidebar);
  }
  .icon { padding: 4px 8px; }
  .info { flex: 1; min-width: 0; display: flex; gap: 10px; align-items: baseline; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; margin-left: 6px; }
  .err { color: #e5866b; overflow: hidden; text-overflow: ellipsis; }
  .ok { color: #7fc98f; overflow: hidden; text-overflow: ellipsis; }
  .slot { flex: 1; min-height: 0; }
</style>
