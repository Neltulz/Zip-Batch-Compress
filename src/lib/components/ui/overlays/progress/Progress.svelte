<script lang="ts">
  import { Progress } from "bits-ui";
  import "../overlays.css";

  let {
    ref = $bindable(null),
    value = 0,
    min = 0,
    max = 100,
    children,
    child,
    ...props
  }: Progress.RootProps = $props();

  const validRange = $derived(Number.isFinite(min) && Number.isFinite(max) && Number.isFinite(max - min) && max > min);
  const safeMin = $derived(validRange ? min : 0);
  const safeMax = $derived(validRange ? max : 100);
  const safeValue = $derived(
    value === null || !Number.isFinite(value) ? null : Math.min(safeMax, Math.max(safeMin, value)),
  );
  const percentage = $derived(safeValue === null ? null : ((safeValue - safeMin) / (safeMax - safeMin)) * 100);
</script>

<Progress.Root bind:ref value={safeValue} min={safeMin} max={safeMax} {child} {...props}>
  {#if children}
    {@render children()}
  {:else}
    <div class="ui-progress-indicator" data-indeterminate={percentage === null ? "" : undefined} style:width={percentage === null ? "35%" : `${percentage}%`} />
  {/if}
</Progress.Root>
