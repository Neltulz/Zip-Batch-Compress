<script lang="ts">
  import type { RunSnapshot } from "./lib/queue-run";
  let { run }: { run: RunSnapshot | null } = $props();
  let limit = $state(200);
  const outcomes = $derived(run?.items.flatMap((item) => item.cleanupOutcomes ?? []) ?? []);
  const labels = { recycled: "Recycled", retained: "Retained", failed: "Failed", "recovery-needed": "Recovery needed" };
</script>

{#if outcomes.length}
  <details class="cleanup-outcomes">
    <summary>Per-file cleanup outcomes ({outcomes.length})</summary>
    <div class="outcomes-scroll"><table><thead><tr><th>Outcome</th><th>Original path and details</th></tr></thead><tbody>
      {#each outcomes.slice(0, limit) as outcome, index (`${outcome.path}:${index}`)}<tr><td>{labels[outcome.state]}</td><td><strong>{outcome.path}</strong><span>{outcome.message}</span>{#if outcome.recoveryId}<span>Recovery record: {outcome.recoveryId}</span>{/if}</td></tr>{/each}
    </tbody></table></div>
    {#if outcomes.length > limit}<button type="button" onclick={() => { limit += 200; }}>Show 200 more</button>{/if}
  </details>
{/if}

<style>
  .cleanup-outcomes { overflow-wrap: anywhere; }
  .outcomes-scroll { max-height: 16rem; overflow: auto; }
  table { width: 100%; border-collapse: collapse; text-align: left; }
  th, td { vertical-align: top; border-bottom: 1px solid var(--border); padding: .5rem; }
  strong, span { display: block; }
</style>
