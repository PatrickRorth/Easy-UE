<script lang="ts">
  import { t } from "../lib/strings";

  export type View = "projects" | "engines" | "fab" | "settings";
  let { current, onselect }: { current: View; onselect: (v: View) => void } = $props();

  const top: { id: View; icon: string; label: string }[] = [
    { id: "projects", icon: "▤", label: t.nav.projects },
    { id: "engines", icon: "⬢", label: t.nav.engines },
    { id: "fab", icon: "◈", label: t.nav.fab },
  ];
</script>

<nav>
  {#each top as item}
    <button class:on={current === item.id} title={item.label} aria-label={item.label} onclick={() => onselect(item.id)}>
      {item.icon}
    </button>
  {/each}
  <button class="bottom" class:on={current === "settings"} title={t.nav.settings} aria-label={t.nav.settings} onclick={() => onselect("settings")}>
    ⚙
  </button>
</nav>

<style>
  nav {
    width: 56px; background: var(--sidebar); display: flex; flex-direction: column;
    align-items: center; gap: 6px; padding: 16px 0 14px;
  }
  button {
    width: 38px; height: 38px; border: 0; border-radius: 9px; background: transparent;
    color: #6b6e78; font-size: 17px; position: relative;
  }
  button:hover { color: var(--text); background: var(--hover); }
  button.on { color: var(--accent); background: var(--accent-soft); }
  button.on::before {
    content: ""; position: absolute; left: -9px; top: 9px; bottom: 9px; width: 3px;
    border-radius: 2px; background: var(--accent);
  }
  .bottom { margin-top: auto; }
</style>
