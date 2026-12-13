<script lang="ts">
  import Info from "@lucide/svelte/icons/info";
  let { label, text, placement, anchorSelector }: {
    label: string;
    text: string;
    placement?: "left" | "right";
    anchorSelector?: string;
  } = $props();
</script>

<button type="button" class="info-trigger" data-info-tooltip={text} data-info-placement={placement} data-info-anchor-selector={anchorSelector} aria-label={`${label}. ${text}`}>
    <Info size="1.5rem" aria-hidden="true" />
</button>

<style>
  .info-trigger { box-sizing: border-box; display: inline-flex; align-items: center; justify-content: center; flex: none; width: 2rem; height: 2rem; padding: 0.25rem; border: 0; border-radius: 0.333rem; background: transparent; color: var(--muted); cursor: help; }
  .info-trigger:hover { color: var(--text); background: var(--hover); }
  .info-trigger:focus-visible { outline: 0.1667rem solid var(--accent); outline-offset: 0; }
  .info-trigger svg { width: 1.5rem; height: 1.5rem; }
  @media (prefers-reduced-motion: no-preference) { .info-trigger { transition: color 150ms ease, background-color 150ms ease; } }
</style>
