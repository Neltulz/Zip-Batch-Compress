<script lang="ts">
  import type { SettingRowProps } from "./types";
  import InfoTooltip from "../ui/InfoTooltip.svelte";
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import "./settings.css";

  let {
    label, description, icon, id, class: className = "", variant = "default",
    control, children, href, onNavigate, disabled = false, info, onReset, isDefault = false,
  }: SettingRowProps = $props();

  const uid = $props.id();
  const labelId = `${uid}-label`;
  const descriptionId = $derived(description ? `${uid}-description` : undefined);
</script>

{#snippet content()}
  {#if icon}<span class="setting-icon" aria-hidden="true">{@render icon()}</span>{/if}
  <span class="setting-copy">
    <span class="setting-label-line">
      <span class="setting-label" id={labelId}>{label}</span>
      {#if variant !== "navigation" && info}<InfoTooltip label={`About ${label}`} text={info} />{/if}
      {#if variant !== "navigation" && onReset}
        <button type="button" class="setting-reset" disabled={isDefault} aria-label={`Reset ${label} to default`} data-info-tooltip={isDefault ? undefined : `Reset ${label} to default`} onclick={onReset}><Undo2 size="1.333rem" aria-hidden="true" /></button>
      {/if}
    </span>
    {#if description}<span class="setting-description" id={descriptionId}>{description}</span>{/if}
  </span>
{/snippet}

{#if variant === "navigation"}
  {#if href !== undefined}
    <a
      {id}
      class={`setting-card setting-row setting-navigation ${className}`}
      href={disabled ? undefined : href}
      role={disabled ? "link" : undefined}
      aria-disabled={disabled || undefined}
      tabindex={disabled ? -1 : undefined}
      aria-labelledby={labelId}
      aria-describedby={descriptionId}
    >
      {@render content()}
      <span class="setting-chevron" aria-hidden="true">›</span>
    </a>
  {:else}
    <button
      {id}
      type="button"
      class={`setting-card setting-row setting-navigation ${className}`}
      {disabled}
      onclick={onNavigate}
      aria-labelledby={labelId}
      aria-describedby={descriptionId}
    >
      {@render content()}
      <span class="setting-chevron" aria-hidden="true">›</span>
    </button>
  {/if}
{:else}
  <div {id} class={`setting-card setting-row ${className}`}>
    {@render content()}
    {#if control}
      <div class="setting-control">{@render control({ labelId, descriptionId })}</div>
    {/if}
    {#if children}<div class="setting-row-content">{@render children()}</div>{/if}
  </div>
{/if}
