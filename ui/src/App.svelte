<script lang="ts">
  import "./app.css";
  import Sidebar, { type View } from "./components/Sidebar.svelte";
  import Projects from "./views/Projects.svelte";
  import Engines from "./views/Engines.svelte";
  import FabShop from "./views/FabShop.svelte";
  import Settings from "./views/Settings.svelte";
  import UpdatePill from "./components/UpdatePill.svelte";
  import { toast } from "./lib/toast.svelte";
  import { initEpic } from "./lib/updates.svelte";

  initEpic();

  let view = $state<View>("projects");
  // Bumped when project folders change, so the project list reloads.
  let projectsKey = $state(0);
  // The Fab page is created on first visit and then kept (hidden) between visits.
  let fabOpened = $state(false);
  $effect(() => {
    if (view === "fab") fabOpened = true;
  });
</script>

<div class="shell">
  <Sidebar current={view} onselect={(v) => (view = v)} />
  <main>
    <!-- Updates sit at the top of the window. Not on the Fab page: its store
         page lies above all HTML and would hide the update list. -->
    {#if view !== "fab"}<header class="topbar"><UpdatePill /></header>{/if}
    <div class="content">
    {#if view === "projects"}
      {#key projectsKey}<Projects />{/key}
    {:else if view === "engines"}
      <Engines />
    {:else if view === "fab"}
      <!-- FabShop stays mounted below so the page keeps its place. -->
    {:else}
      <Settings onchange={() => projectsKey++} />
    {/if}
    </div>
    {#if fabOpened}
      <div class="keep" class:hidden={view !== "fab"}><FabShop active={view === "fab"} /></div>
    {/if}
  </main>
</div>

{#if toast.visible}
  <div class="toast" role="status">{toast.message}</div>
{/if}

<style>
  .shell { display: flex; height: 100%; }
  main { flex: 1; min-width: 0; position: relative; display: flex; flex-direction: column; }
  .topbar { display: flex; justify-content: flex-end; padding: 12px 26px 0; flex-shrink: 0; }
  .content { flex: 1; min-height: 0; position: relative; }
  .keep { position: absolute; inset: 0; }
  .keep.hidden { visibility: hidden; pointer-events: none; }
  .toast {
    position: fixed; right: 20px; bottom: 20px; background: var(--accent-soft); color: var(--accent);
    border: 1px solid #4a3a22; border-radius: var(--radius); padding: 10px 16px; max-width: 420px;
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.4);
  }
</style>
