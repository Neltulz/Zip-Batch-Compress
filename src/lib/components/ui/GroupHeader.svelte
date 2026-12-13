<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import { Portal } from "bits-ui";
  import CheckCheck from "@lucide/svelte/icons/check-check";
  import CircleX from "@lucide/svelte/icons/circle-x";
  import ArrowLeftRight from "@lucide/svelte/icons/arrow-left-right";
  import ListMinus from "@lucide/svelte/icons/list-minus";
  import ListX from "@lucide/svelte/icons/list-x";
  import Ungroup from "@lucide/svelte/icons/ungroup";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Check from "@lucide/svelte/icons/check";
  import X from "@lucide/svelte/icons/x";
  import { Toolbar } from "./navigation";
  import { formatSingleLinePath } from "../../format-path";
  import { observeWidth } from "../../observe-width";

  type Props = {
    name: string;
    itemCount: number;
    selectedCount?: number;
    selectionEnabled?: boolean;
    disabled?: boolean;
    moveLabel?: string;
    expanded?: boolean;
    class?: string;
    onSelectAll?: () => void;
    onDeselectAll?: () => void;
    /** Requests moving every member to the other list, independent of selection. */
    onMove?: () => void;
    /** Requests removing selected members from the list, without touching files. */
    onRemove?: () => void;
    /** Requests removing every member from the list, without touching files. */
    onClear?: () => void;
    /** Removes only the grouping; its members remain in the same list. */
    onUngroup?: () => void;
    onToggleExpanded?: () => void;
    onRename?: (name: string) => boolean;
  };

  let {
    name, itemCount, selectedCount = 0, selectionEnabled = true,
    disabled = false, moveLabel = "Move group to the other list", expanded = true,
    class: className = "", onSelectAll, onDeselectAll, onMove, onRemove,
    onClear, onUngroup, onToggleExpanded, onRename,
  }: Props = $props();

  const uid = $props.id();
  let hovered = $state(false);
  let focused = $state(false);
  let headerElement = $state<HTMLElement | null>(null);
  let actionsElement = $state<HTMLElement | null>(null);
  let actionsLeft = $state(0);
  let actionsTop = $state(0);
  let actionsPositioned = $state(false);
  let hideTimer: ReturnType<typeof setTimeout> | undefined;
  let selectionInput = $state<HTMLInputElement | null>(null);
  let editing = $state(false);
  let draft = $state("");
  let editContainer = $state<HTMLElement | null>(null);
  let nameInput = $state<HTMLInputElement | null>(null);
  let nameElement = $state<HTMLElement | null>(null);
  let nameWidth = $state(0);
  let nameFont = $state("");
  let displayedName = $derived(formatSingleLinePath(name, nameWidth, nameFont));
  let nameParts = $derived.by(() => {
    const end = /[\\/]$/.test(displayedName) ? displayedName.length - 1 : displayedName.length;
    const separator = Math.max(displayedName.lastIndexOf("\\", end - 1), displayedName.lastIndexOf("/", end - 1));
    return { directory: displayedName.slice(0, separator + 1), final: displayedName.slice(separator + 1) };
  });
  let visible = $derived(!editing && (hovered || focused));
  let countLabel = $derived(`${itemCount} ${itemCount === 1 ? "item" : "items"}`);

  $effect(() => {
    if (selectionInput) selectionInput.indeterminate = selectedCount > 0 && selectedCount < itemCount;
  });

  $effect(() => {
    const header = headerElement;
    const shell = actionsElement;
    if (!visible || !header || !shell) { actionsPositioned = false; return; }
    let frame = 0;
    function position() {
      frame = 0;
      const anchor = header!.getBoundingClientRect();
      const viewport = header!.closest<HTMLElement>("[data-scroll-area-viewport]");
      const clip = viewport?.getBoundingClientRect();
      if (clip && (anchor.bottom <= clip.top || anchor.top >= clip.bottom)) { hovered = false; focused = false; return; }
      const panel = shell!.getBoundingClientRect();
      const margin = 8;
      actionsLeft = Math.max(margin, Math.min(anchor.right - panel.width, window.innerWidth - panel.width - margin));
      actionsTop = anchor.top - panel.height >= margin ? anchor.top - panel.height : Math.min(anchor.bottom, window.innerHeight - panel.height - margin);
      actionsPositioned = true;
    }
    function schedule() { if (!frame) frame = requestAnimationFrame(position); }
    document.addEventListener("scroll", schedule, true);
    window.addEventListener("resize", schedule);
    const observer = new ResizeObserver(schedule);
    observer.observe(header);
    observer.observe(shell);
    schedule();
    return () => { if (frame) cancelAnimationFrame(frame); observer.disconnect(); document.removeEventListener("scroll", schedule, true); window.removeEventListener("resize", schedule); };
  });

  function enterActions() {
    if (hideTimer !== undefined) clearTimeout(hideTimer);
    hideTimer = undefined;
    hovered = true;
  }
  function leaveActions() {
    if (hideTimer !== undefined) clearTimeout(hideTimer);
    hideTimer = setTimeout(() => { hideTimer = undefined; hovered = false; }, 120);
  }
  onDestroy(() => { if (hideTimer !== undefined) clearTimeout(hideTimer); });

  $effect(() => {
    const element = nameElement;
    if (!element) return;
    return observeWidth(element, (width) => {
      const iconWidth = onRename ? 2 * parseFloat(getComputedStyle(document.documentElement).fontSize) : 0;
      nameWidth = Math.max(0, width - iconWidth);
      nameFont = getComputedStyle(element).font;
    });
  });

  $effect(() => {
    if (!editing) return;
    function outside(event: PointerEvent) {
      if (event.target instanceof Node && !editContainer?.contains(event.target)) editing = false;
    }
    document.addEventListener("pointerdown", outside, true);
    return () => document.removeEventListener("pointerdown", outside, true);
  });

  async function startEditing() {
    draft = name;
    editing = true;
    await tick();
    nameInput?.focus();
    nameInput?.select();
  }
  function saveName() {
    const next = draft.trim();
    if (next && (next === name || onRename?.(next))) editing = false;
  }
  function editKeydown(event: KeyboardEvent) {
    if (event.key === "Enter") { event.preventDefault(); saveName(); }
    else if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); editing = false; }
  }

  function leaveFocus(event: FocusEvent) {
    const next = event.relatedTarget;
    if (!(next instanceof Node) || (!headerElement?.contains(next) && !actionsElement?.contains(next))) focused = false;
  }
  function keyboardFocus(event: FocusEvent) {
    if (event.target instanceof HTMLElement && event.target.matches(":focus-visible")) focused = true;
  }
  async function headerKeydown(event: KeyboardEvent) {
    if (editing || event.key !== "ArrowDown") return;
    event.preventDefault();
    focused = true;
    await tick();
    actionsElement?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  }
</script>

<div
  class={["group-header", className]}
  bind:this={headerElement}
  role="group"
  aria-labelledby={`${uid}-name`}
  onpointerenter={enterActions}
  onpointerleave={leaveActions}
  onpointerdown={() => { focused = false; }}
  onfocusin={keyboardFocus}
  onfocusout={leaveFocus}
  onkeydown={headerKeydown}
>
  <div class="header-row" class:collapsed={!expanded} class:all-selected={itemCount > 0 && selectedCount === itemCount} class:partially-selected={selectedCount > 0 && selectedCount < itemCount}>
    {#if selectionEnabled}
      <input bind:this={selectionInput} class="group-checkbox" type="checkbox" checked={itemCount > 0 && selectedCount === itemCount} disabled={disabled || !itemCount || !onSelectAll || !onDeselectAll} aria-label={`Select items in ${name}`} onchange={() => selectedCount === itemCount ? onDeselectAll?.() : onSelectAll?.()} />
    {/if}
    <span id={`${uid}-name`} class="visually-hidden">{name}</span>
    <h3>
      {#if editing}
        <span class="name-editor" bind:this={editContainer}>
          <input bind:this={nameInput} bind:value={draft} class="name-input" aria-label="Group name" onkeydown={editKeydown} />
          <button type="button" class="name-action name-save" aria-label="Save group name" data-info-tooltip="Save group name" disabled={!draft.trim()} onclick={saveName}><Check size="1.333rem" aria-hidden="true" /></button>
          <button type="button" class="name-action" aria-label="Cancel renaming" data-info-tooltip="Cancel renaming" onclick={() => { editing = false; }}><X size="1.333rem" aria-hidden="true" /></button>
        </span>
      {:else}
        <span class="title-line">
          <span class="title-name" bind:this={nameElement}>
            <button type="button" class="header-select" aria-label={`${expanded ? "Collapse" : "Expand"} ${name}`} aria-expanded={expanded} aria-keyshortcuts="ArrowDown" onclick={onToggleExpanded}><span class="group-name"><span class="group-directory">{nameParts.directory}</span><span class="group-final">{nameParts.final}</span></span></button>
            {#if onRename}<button type="button" class="name-action name-edit" aria-label={`Rename ${name}`} data-info-tooltip="Rename group" disabled={disabled} onclick={startEditing}><Pencil size="1.167rem" aria-hidden="true" /></button>{/if}
            <button type="button" class="header-spacer" tabindex="-1" aria-label={`${expanded ? "Collapse" : "Expand"} ${name}`} onclick={onToggleExpanded}></button>
          </span>
          <button type="button" class="header-tail" aria-label={`${expanded ? "Collapse" : "Expand"} ${name}`} aria-expanded={expanded} aria-keyshortcuts="ArrowDown" onclick={onToggleExpanded}>
            <span id={`${uid}-count`} class="item-count" style:--count-digits={`${String(itemCount).length}ch`}><span class="selected-count">{selectedCount}</span>/{itemCount} selected</span>
            <ChevronRight class={expanded ? "group-chevron expanded" : "group-chevron"} size="1.333rem" aria-hidden="true" />
          </button>
        </span>
      {/if}
    </h3>
  </div>
  {#if visible}<Portal>
  <div class="group-actions-shell" bind:this={actionsElement} class:positioned={actionsPositioned} style:left={`${actionsLeft}px`} style:top={`${actionsTop}px`} onpointerenter={enterActions} onpointerleave={leaveActions} onfocusin={keyboardFocus} onfocusout={leaveFocus}>
  <Toolbar.Root
    id={`${uid}-actions`}
    class="group-actions"
    aria-label={`Actions for ${name}`}
    orientation="horizontal"
    loop
  >
    <Toolbar.Button class="group-action" aria-label={`Select all items in ${name}`} data-info-tooltip="Select all group items" disabled={disabled || !selectionEnabled || !itemCount || selectedCount >= itemCount || !onSelectAll} onclick={onSelectAll}><CheckCheck size="1.333rem" aria-hidden="true" /></Toolbar.Button>
    <Toolbar.Button class="group-action" aria-label={`Deselect all items in ${name}`} data-info-tooltip="Deselect all group items" disabled={disabled || !selectionEnabled || !selectedCount || !onDeselectAll} onclick={onDeselectAll}><CircleX size="1.333rem" aria-hidden="true" /></Toolbar.Button>
    <Toolbar.Separator orientation="vertical" decorative class="action-separator" />
    <Toolbar.Button class="group-action" aria-label={`${moveLabel}: ${name}`} data-info-tooltip={`${moveLabel} (all ${countLabel})`} disabled={disabled || !itemCount || !onMove} onclick={onMove}><ArrowLeftRight size="1.333rem" aria-hidden="true" /></Toolbar.Button>
    {#if onUngroup}
      <Toolbar.Button class="group-action" aria-label={`Ungroup ${name}; keep all items in the list`} data-info-tooltip="Ungroup; keep all items in this list" disabled={disabled} onclick={onUngroup}><Ungroup size="1.333rem" aria-hidden="true" /></Toolbar.Button>
    {/if}
    <Toolbar.Separator orientation="vertical" decorative class="action-separator" />
    <Toolbar.Button class="group-action group-danger" aria-label={`Remove selected items in ${name} from the list`} data-info-tooltip="Remove selected group items from the list; files are unchanged" disabled={disabled || !selectionEnabled || !selectedCount || !onRemove} onclick={onRemove}><ListMinus size="1.333rem" aria-hidden="true" /></Toolbar.Button>
    <Toolbar.Button class="group-action group-danger" aria-label={`Clear all items in ${name} from the list`} data-info-tooltip="Clear all group items from the list; files are unchanged" disabled={disabled || !itemCount || !onClear} onclick={onClear}><ListX size="1.333rem" aria-hidden="true" /></Toolbar.Button>
  </Toolbar.Root>
  </div>
  </Portal>{/if}
</div>

<style>
  .group-header { position: sticky; top: 0; z-index: 1; min-width: 0; color: var(--text); }
  .group-header:focus-within { z-index: 3; }
  .group-header:hover { z-index: 2; }
  .header-row { display: flex; align-items: center; gap: 0.5rem; min-height: 2.5rem; padding: 0.167rem 0.5rem 0.167rem 0.833rem; border-block-end: 1px solid var(--border); border-start-start-radius: 0.25rem; border-start-end-radius: 0.25rem; background: color-mix(in srgb, var(--panel) 85%, black); }
  .header-row.collapsed { border-block-end: 0; border-end-start-radius: 0.25rem; border-end-end-radius: 0.25rem; }
  .header-row.all-selected { background: var(--accent-soft); }
  .header-row.partially-selected { background: repeating-linear-gradient(135deg, color-mix(in srgb, var(--panel) 85%, black) 0, color-mix(in srgb, var(--panel) 85%, black) 0.5rem, var(--accent-soft) 0.5rem, var(--accent-soft) 1rem); }
  .group-checkbox { flex: none; margin: 0; accent-color: var(--accent); cursor: pointer; }
  .group-checkbox:disabled { cursor: default; }
  h3 { flex: 1; min-width: 0; margin: 0; font-size: 1rem; font-weight: 600; line-height: 1.4; }
  .visually-hidden { position: absolute; width: 0.0833rem; height: 0.0833rem; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  .title-line, .title-name, .name-editor { display: flex; align-items: center; min-width: 0; gap: 0.333rem; }
  .title-name { flex: 1; gap: 0; }
  .header-select { display: flex; flex: 0 1 auto; align-items: center; gap: 0.5rem; max-width: 100%; min-width: 0; padding: 0; border: 0; background: transparent; color: inherit; font: inherit; text-align: start; cursor: pointer; }
  .header-select:disabled { cursor: default; }
  .header-select:focus-visible { outline: 0.1667rem solid var(--accent); outline-offset: 0.1667rem; }
  .group-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .group-directory { color: var(--muted); opacity: 0.65; }
  .group-final { color: var(--filename-text); }
  .header-tail { display: flex; align-items: center; gap: 0.5rem; flex: none; padding: 0; border: 0; background: transparent; color: inherit; font: inherit; cursor: pointer; }
  .header-tail:focus-visible, .name-action:focus-visible, .name-input:focus-visible { outline: 0.1667rem solid var(--accent); outline-offset: 0.0833rem; }
  .header-spacer { flex: 1; align-self: stretch; min-width: 0; padding: 0; border: 0; background: transparent; cursor: pointer; }
  .name-action { display: inline-flex; flex: none; align-items: center; justify-content: center; width: 2rem; height: 2rem; padding: 0.25rem; border: 0; border-radius: 0.333rem; background: transparent; color: var(--muted); cursor: pointer; }
  .name-action:hover { background: var(--hover); color: var(--text); }
  .name-action:disabled { opacity: 0.5; cursor: default; }
  .name-edit { visibility: hidden; }
  .header-select:hover + .name-edit, .header-select:focus-visible + .name-edit, .name-edit:hover, .name-edit:focus-visible { visibility: visible; }
  .name-save { color: var(--tooltip-success); }
  .name-editor { width: 100%; }
  .name-input { box-sizing: border-box; flex: 1; min-width: 0; padding: 0.25rem 0.5rem; border: 1px solid var(--border); border-radius: 0.333rem; background: var(--surface); color: var(--text); font: inherit; }
  .group-chevron { flex: none; color: var(--muted); }
  .group-chevron.expanded { transform: rotate(90deg); }
  @media (prefers-reduced-motion: no-preference) { .group-chevron { transition: transform 150ms ease; } }
  .item-count { flex: none; color: var(--muted); font-size: 0.9167rem; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .selected-count { display: inline-block; min-inline-size: var(--count-digits); text-align: end; }
  .group-actions-shell { position: fixed; z-index: 1100; max-width: calc(100vw - 1.333rem); visibility: hidden; }
  .group-actions-shell.positioned { visibility: visible; }
  .group-actions-shell :global(.group-actions) { flex-wrap: wrap; justify-content: flex-end; gap: 0.167rem; width: max-content; max-width: min(100vw - 1.333rem, 24rem); overflow: visible; padding: 0.25rem; border-radius: 0.333rem; background: var(--surface); box-shadow: 0 0.167rem 0.667rem #0004; }
  .group-actions-shell :global(.group-action) { width: 2.5rem; min-height: 2.5rem; padding: 0.333rem; color: var(--muted); font-size: 0.9167rem; }
  .group-actions-shell :global(.group-action:hover:not(:disabled)) { color: var(--text); }
  .group-actions-shell :global(.group-action:active:not(:disabled)) { background: var(--accent-soft); color: var(--accent-text); }
  .group-actions-shell :global(.group-danger:not(:disabled)) { color: var(--error); }
  .group-actions-shell :global(.group-danger:hover:not(:disabled)) { background: color-mix(in srgb, var(--error) 14%, transparent); color: var(--error); }
  .group-actions-shell :global(.action-separator) { flex: none; align-self: center; height: 1.5rem; min-height: 0; background: var(--border); }
</style>
