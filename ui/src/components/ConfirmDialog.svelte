<script lang="ts">
  import { t } from "../lib/strings";

  let {
    text,
    confirmLabel,
    disabled = false,
    onconfirm,
    onclose,
  }: { text: string; confirmLabel: string; disabled?: boolean; onconfirm: () => void; onclose: () => void } = $props();
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape") onclose(); }} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={onclose}>
  <div class="dialog small" role="alertdialog" aria-modal="true" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <p>{text}</p>
    <div class="row">
      <button class="btn ghost" onclick={onclose}>{t.motor.cancel}</button>
      <button
        class="btn danger"
        {disabled}
        onclick={() => {
          onconfirm();
          onclose();
        }}>{confirmLabel}</button
      >
    </div>
  </div>
</div>

<style>
  .small { width: min(440px, 92vw); }
  p { margin: 0; line-height: 1.5; }
</style>
