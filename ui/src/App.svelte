<script lang="ts">
  import { listEngines, listProjects } from "./lib/api";
  const counts = Promise.all([listEngines(), listProjects()]);
</script>

{#await counts}
  <p>Indlæser…</p>
{:then [engines, projects]}
  <p>{engines.length} motorer · {projects.length} projekter</p>
{:catch e}
  <p>Fejl: {e}</p>
{/await}
