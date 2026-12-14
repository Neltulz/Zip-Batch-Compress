<script lang="ts">
  import type { QueueStatusState } from "./lib/queue-run";
  type Props = {
    state?: QueueStatusState;
    total?: number;
    previousRun?: boolean;
    runTotal?: number;
    completed?: number;
    created?: number;
    reused?: number;
    failed?: number;
    active?: number;
    maxActive?: number;
    progress?: number;
    elapsed?: string;
    error?: string;
  };

  let {
    state = "Ready", total = 0, previousRun = false, runTotal = 0, completed = 0, created = 0, reused = 0, failed = 0,
    active = 0, maxActive = 0, progress = 0, elapsed = "", error = "",
  }: Props = $props();
</script>

<footer class="status-bar" aria-label="Application status">
  <div class="status-items">
    <span aria-live="polite" aria-atomic="true">{previousRun ? "Last run: " : ""}{state}</span>
    <span>Queue: {total}</span>
    {#if state !== "Ready"}
      <span>Completed: {completed} of {runTotal}</span>
      <span>New archives: {created}</span>
      <span>Reused archives: {reused}</span>
      {#if failed > 0}<span class="attention">Failed: {failed}</span>{/if}
      {#if state === "Compressing"}<span>Active: {active} of {maxActive}</span>{/if}
      <span>{progress}%</span>
      {#if elapsed}<span>Elapsed: {elapsed}</span>{/if}
    {/if}
  </div>
  {#if error}<span class="error" role="alert">{error}</span>{/if}
</footer>

<style>
  .status-bar { box-sizing: border-box; flex: none; display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 0.333rem 1rem; min-height: 2.5rem; padding: 0.5rem 1.167rem; border-top: 1px solid var(--border); color: var(--muted); background: var(--title); }
  .status-items { display: flex; align-items: center; flex-wrap: wrap; gap: 0.333rem 0; }
  .status-items span + span::before { content: "·"; margin-inline: 0.667rem; color: var(--muted); }
  .attention, .error { color: var(--error); }
</style>
