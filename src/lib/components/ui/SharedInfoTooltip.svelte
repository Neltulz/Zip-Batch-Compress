<script lang="ts">
  import { onMount, tick } from "svelte";

  let text = $state("");
  let details = $state<{ label: string; value: string; tone?: "warning" | "accent" | "success" | "muted" }[]>([]);
  let left = $state(0);
  let top = $state(0);
  let positioned = $state(false);
  let bubble: HTMLDivElement;
  let active: HTMLElement | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let frame = 0;

  function cancelPending() {
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
  }

  function hide() {
    if (!active && timer === undefined && !frame && !text) return;
    cancelPending();
    active = null;
    positioned = false;
    text = "";
    details = [];
  }

  function scheduleHide() {
    if (timer !== undefined) clearTimeout(timer);
    timer = setTimeout(hide, 120);
  }

  function triggerFor(target: EventTarget | null): HTMLElement | null {
    return target instanceof Element ? target.closest<HTMLElement>("[data-info-tooltip]") : null;
  }

  function scheduleShow(trigger: HTMLElement) {
    if (active === trigger && text) {
      if (timer !== undefined) clearTimeout(timer);
      timer = undefined;
      return;
    }
    hide();
    active = trigger;
    timer = setTimeout(async () => {
      timer = undefined;
      if (active !== trigger || !trigger.isConnected) return;
      text = trigger.dataset.infoTooltip ?? "";
      if (!text) return;
      details = [];
      if (trigger.dataset.infoDetails) {
        try {
          const parsed: unknown = JSON.parse(trigger.dataset.infoDetails);
          if (Array.isArray(parsed)) {
            details = parsed.flatMap((entry: unknown) => {
              if (typeof entry !== "object" || entry === null) return [];
              const field = entry as Record<string, unknown>;
              if (typeof field.label !== "string" || typeof field.value !== "string") return [];
              const tone = field.tone === "warning" || field.tone === "accent" || field.tone === "success" || field.tone === "muted" ? field.tone : undefined;
              return [{ label: field.label, value: field.value, tone }];
            });
          }
        } catch { /* Ignore invalid optional tooltip details. */ }
      }
      await tick();
      frame = requestAnimationFrame(() => {
        frame = 0;
        if (active !== trigger || !trigger.isConnected || !bubble) return;
        const anchor = trigger.dataset.infoAnchorSelector
          ? trigger.closest(trigger.dataset.infoAnchorSelector) ?? trigger
          : trigger;
        const rect = anchor.getBoundingClientRect();
        const tooltipRect = bubble.getBoundingClientRect();
        const margin = 8;
        if (trigger.dataset.infoPlacement === "right" || trigger.dataset.infoPlacement === "left") {
          const right = rect.right + margin;
          const leftSide = rect.left - tooltipRect.width - margin;
          const preferred = trigger.dataset.infoPlacement === "left"
            ? (leftSide >= margin ? leftSide : right)
            : (right + tooltipRect.width <= window.innerWidth - margin ? right : leftSide);
          left = Math.max(margin, Math.min(preferred, window.innerWidth - tooltipRect.width - margin));
          top = Math.max(margin, Math.min(rect.top + (rect.height - tooltipRect.height) / 2, window.innerHeight - tooltipRect.height - margin));
        } else {
          left = Math.max(margin, Math.min(rect.left + rect.width / 2 - tooltipRect.width / 2, window.innerWidth - tooltipRect.width - margin));
          const above = rect.top - tooltipRect.height - margin;
          top = above >= margin ? above : Math.min(rect.bottom + margin, Math.max(margin, window.innerHeight - tooltipRect.height - margin));
        }
        positioned = true;
      });
    }, 120);
  }

  onMount(() => {
    function pointerOver(event: PointerEvent) {
      if (event.pointerType === "touch") return;
      if (bubble?.contains(event.target as Node)) {
        if (timer !== undefined) clearTimeout(timer);
        timer = undefined;
        return;
      }
      const trigger = triggerFor(event.target);
      if (trigger) scheduleShow(trigger);
    }
    function pointerOut(event: PointerEvent) {
      if (event.pointerType === "touch") return;
      const from = triggerFor(event.target);
      if (from && from === triggerFor(event.relatedTarget)) return;
      if (from === active || bubble?.contains(event.target as Node)) scheduleHide();
    }
    function focusIn(event: FocusEvent) {
      const trigger = triggerFor(event.target);
      if (trigger) scheduleShow(trigger);
      else hide();
    }
    function focusOut(event: FocusEvent) {
      if (triggerFor(event.target) === active) scheduleHide();
    }
    function keyDown(event: KeyboardEvent) { if (event.key === "Escape") hide(); }
    document.addEventListener("pointerover", pointerOver);
    document.addEventListener("pointerout", pointerOut);
    document.addEventListener("pointerdown", hide);
    document.addEventListener("focusin", focusIn);
    document.addEventListener("focusout", focusOut);
    document.addEventListener("keydown", keyDown);
    document.addEventListener("scroll", hide, true);
    window.addEventListener("resize", hide);
    window.addEventListener("blur", hide);
    return () => {
      hide();
      document.removeEventListener("pointerover", pointerOver);
      document.removeEventListener("pointerout", pointerOut);
      document.removeEventListener("pointerdown", hide);
      document.removeEventListener("focusin", focusIn);
      document.removeEventListener("focusout", focusOut);
      document.removeEventListener("keydown", keyDown);
      document.removeEventListener("scroll", hide, true);
      window.removeEventListener("resize", hide);
      window.removeEventListener("blur", hide);
    };
  });
</script>

{#if text}
  <div bind:this={bubble} class="shared-info-tooltip" class:positioned class:has-details={details.length > 0} style:left={`${left}px`} style:top={`${top}px`} aria-hidden="true">
    <div class="tooltip-text">{text}</div>
    {#if details.length}
      <div class="tooltip-details">
        {#each details as field}
          <div class="tooltip-row"><span class="tooltip-label">{field.label}</span><span class="tooltip-value" data-tone={field.tone}>{field.value}</span></div>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .shared-info-tooltip { position: fixed; z-index: 1200; box-sizing: border-box; max-width: min(28rem, calc(100vw - 1.333rem)); padding: 0.5rem 0.833rem; border: 1px solid var(--border); border-radius: 0.333rem; background: var(--surface); color: var(--text); box-shadow: 0 0.333rem 1rem #0003; font-size: 1rem; line-height: 1.4; white-space: pre-line; overflow-wrap: anywhere; visibility: hidden; }
  .shared-info-tooltip.positioned { visibility: visible; }
  .shared-info-tooltip.has-details { width: min(28rem, calc(100vw - 1.333rem)); padding: 1rem 1.167rem; }
  .has-details .tooltip-text { color: var(--filename-text); font-weight: 600; }
  .tooltip-details { margin-top: 0.833rem; }
  .tooltip-row { display: flex; justify-content: space-between; align-items: baseline; gap: 1.5rem; padding: 0.5rem 0; border-top: 1px solid color-mix(in srgb, var(--border) 65%, transparent); }
  .tooltip-label { color: var(--muted); }
  .tooltip-value { text-align: end; color: var(--text); font-weight: 500; }
  .tooltip-value[data-tone="warning"] { color: var(--tooltip-warning); }
  .tooltip-value[data-tone="accent"] { color: var(--accent); }
  .tooltip-value[data-tone="success"] { color: var(--tooltip-success); }
  .tooltip-value[data-tone="muted"] { color: var(--muted); }
</style>
