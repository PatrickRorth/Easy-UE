<script lang="ts">
  // Progress of the running engine job: title, phase, "12,4 af 43,1 GB · ca. 18 min tilbage".
  import { etaText, gb } from "../lib/format";
  import { t } from "../lib/strings";
  import { doCancel, jobs } from "../lib/updates.svelte";

  const job = $derived(jobs.install);

  // Sliding window of the last 10 seconds of progress, for the time left.
  let samples: { at: number; done: number }[] = [];
  let key = "";
  let eta = $state<number | null>(null);

  $effect(() => {
    const j = jobs.install;
    if (j.kind !== "running") {
      samples = [];
      eta = null;
      return;
    }
    const k = j.title + j.phase;
    if (k !== key) {
      key = k;
      samples = [];
      eta = null;
    }
    const now = Date.now();
    samples.push({ at: now, done: j.doneBytes });
    samples = samples.filter((s) => now - s.at <= 10_000);
    const first = samples[0];
    const secs = (now - first.at) / 1000;
    const rate = secs >= 2 ? (j.doneBytes - first.done) / secs : 0;
    eta = rate > 0 && j.totalBytes > j.doneBytes ? (j.totalBytes - j.doneBytes) / rate : null;
  });
</script>

{#if job.kind === "running" && (job.job === "engine" || job.job === "project")}
  <div class="card">
    <div class="top">
      <b>{job.title}</b>
      <span class="muted">{t.motor.phase[job.phase] ?? ""}</span>
      <span class="grow"></span>
      {#if job.phase === "download"}
        <button class="btn ghost small" onclick={doCancel}>{t.install.cancel}</button>
      {/if}
    </div>
    <div class="bar"><div style="width: {job.totalBytes ? Math.min(100, (job.doneBytes / job.totalBytes) * 100) : 0}%"></div></div>
    <small class="muted">
      {#if !job.totalBytes}
        {t.install.preparing}
      {:else if job.phase === "swap"}
        {t.motor.ofFiles(job.doneBytes, job.totalBytes)}
      {:else}
        {t.motor.ofGb(gb(job.doneBytes), gb(job.totalBytes))}{#if eta !== null}{" · " + t.motor.left(etaText(eta))}{/if}
      {/if}
    </small>
  </div>
{/if}

<style>
  .card {
    background: var(--sidebar); border: 1px solid var(--border); border-radius: 10px;
    padding: 12px 14px; display: flex; flex-direction: column; gap: 8px; margin-bottom: 18px;
  }
  .top { display: flex; align-items: center; gap: 10px; }
  .grow { flex: 1; }
  .small { padding: 2px 8px; font-size: 11px; }
  .bar { height: 6px; border-radius: 3px; background: var(--border); overflow: hidden; }
  .bar div { height: 100%; background: var(--accent); transition: width 0.25s; }
  small { font-size: 11px; }
</style>
