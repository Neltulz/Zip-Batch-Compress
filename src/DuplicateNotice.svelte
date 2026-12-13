<script lang="ts">
  import { onDestroy } from "svelte";
  import { Dialog } from "./lib/components/ui/overlays";
  import { ScrollArea } from "./lib/components/ui/scroll-area";
  import X from "@lucide/svelte/icons/x";
  import type { DuplicateItem } from "./lib/duplicate-item";

  let { items, onDismiss, open = $bindable(false) }: { items: DuplicateItem[]; onDismiss: () => void; open?: boolean } = $props();
  let hoverPaused = $state(false);
  let resumeTimer: ReturnType<typeof setTimeout> | undefined;
  let filesCount = $derived(items.filter((item) => item.reason === "Already in Files").length);
  let queueCount = $derived(items.filter((item) => item.reason === "Already in Queue").length);
  let repeatedCount = $derived(items.filter((item) => item.reason === "Repeated in this drop").length);
  let currentItems = items;
  let remaining = 10_000;

  $effect(() => {
    const batch = items;
    const paused = open || hoverPaused;
    if (batch !== currentItems) { currentItems = batch; remaining = 10_000; }
    if (paused) return;
    const started = performance.now();
    const timer = setTimeout(onDismiss, remaining);
    return () => { clearTimeout(timer); remaining = Math.max(0, remaining - (performance.now() - started)); };
  });

  function pauseOnHover() {
    if (resumeTimer !== undefined) clearTimeout(resumeTimer);
    resumeTimer = undefined;
    hoverPaused = true;
  }
  function resumeAfterHover() {
    if (resumeTimer !== undefined) clearTimeout(resumeTimer);
    resumeTimer = setTimeout(() => { resumeTimer = undefined; hoverPaused = false; }, 1_000);
  }
  onDestroy(() => { if (resumeTimer !== undefined) clearTimeout(resumeTimer); });
</script>

<Dialog.Root bind:open>
  {#key items}
  <div class="duplicate-toast" role="status" onpointerenter={pauseOnHover} onpointerleave={resumeAfterHover}>
    <div class="toast-message">
      <span><strong>{items.length}</strong> {items.length === 1 ? "item wasn't" : "items weren't"} added.</span>
      <span class="toast-breakdown">{filesCount} already in Files · {queueCount} already in Queue{#if repeatedCount} · {repeatedCount} repeated in drop{/if}</span>
    </div>
    <div class="toast-actions">
      <Dialog.Trigger>View files</Dialog.Trigger>
      <button class="dismiss" type="button" aria-label="Dismiss duplicate notice" onclick={onDismiss}><X size="1.25rem" aria-hidden="true" /></button>
    </div>
    <div class="toast-timer" class:paused={open || hoverPaused} aria-hidden="true"></div>
  </div>
  {/key}
  <Dialog.Content class="duplicate-dialog">
    <Dialog.Title>Items not added</Dialog.Title>
    <Dialog.Description>These paths were skipped because they were already present or repeated in the drop.</Dialog.Description>
    <div class="duplicate-list-viewport">
      <ScrollArea label="Items not added">
        <ul class="duplicate-list">
          {#each items as item, index (index)}
            <li><span class="duplicate-path">{item.path}</span><span class="duplicate-reason">{item.reason}</span></li>
          {/each}
        </ul>
      </ScrollArea>
    </div>
    <div class="ui-dialog-actions"><Dialog.Close>Close</Dialog.Close></div>
  </Dialog.Content>
</Dialog.Root>

<style>
  .duplicate-toast { position: absolute; z-index: 5; inset-block-start: 0.667rem; inset-inline: 0.667rem; display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 0.5rem; padding: 0.667rem 0.833rem; border: 1px solid var(--border); border-radius: 0.4167rem; background: var(--surface); color: var(--text); box-shadow: 0 0.333rem 1rem #0004; }
  .toast-message { display: flex; flex-direction: column; gap: 0.25rem; }
  .toast-breakdown { color: var(--muted); font-size: 0.9167rem; }
  .toast-timer { position: absolute; inset-inline: 0.4167rem; inset-block-end: 0; height: 0.1667rem; border-radius: 1rem; background: var(--accent); transform-origin: left; animation: toast-countdown 10s linear forwards; pointer-events: none; }
  .toast-timer.paused { animation-play-state: paused; }
  @keyframes toast-countdown { from { transform: scaleX(1); } to { transform: scaleX(0); } }
  .toast-actions { display: flex; align-items: center; gap: 0.333rem; }
  .dismiss { display: inline-flex; align-items: center; justify-content: center; width: 2.5rem; height: 2.5rem; padding: 0; border: 0; border-radius: 0.333rem; background: transparent; color: var(--muted); cursor: pointer; }
  .dismiss:hover { background: var(--hover); color: var(--text); }
  .dismiss:focus-visible { outline: 0.1667rem solid var(--accent); outline-offset: -0.1667rem; }
  .duplicate-list-viewport { height: min(18rem, 45vh); }
  .duplicate-list { margin: 0; padding: 0; list-style: none; }
  .duplicate-list li { display: flex; flex-direction: column; gap: 0.25rem; padding: 0.667rem; }
  .duplicate-list li + li { border-top: 1px solid var(--border); }
  .duplicate-path { overflow-wrap: anywhere; user-select: text; }
  .duplicate-reason { color: var(--muted); }
</style>
