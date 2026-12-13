<script lang="ts">
  import { Collapsible } from "bits-ui";
  import type { SettingExpanderProps } from "./types";
  import "./settings.css";

  let {
    label, description, icon, id, class: className = "", open = $bindable(false),
    disabled = false, onOpenChange, control, children,
  }: SettingExpanderProps = $props();

  const uid = $props.id();
  const labelId = `${uid}-label`;
  const descriptionId = $derived(description ? `${uid}-description` : undefined);
</script>

<div {id} class={`setting-card setting-expander ${className}`}>
  <Collapsible.Root bind:open {disabled} {onOpenChange}>
    <div class="setting-expander-heading">
      <Collapsible.Trigger
        type="button"
        class="setting-expander-trigger"
        aria-labelledby={labelId}
        aria-describedby={descriptionId}
      >
        {#if icon}<span class="setting-icon" aria-hidden="true">{@render icon()}</span>{/if}
        <span class="setting-copy">
          <span class="setting-label" id={labelId}>{label}</span>
          {#if description}<span class="setting-description" id={descriptionId}>{description}</span>{/if}
        </span>
        <svg class="setting-chevron setting-expander-chevron" viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <path d="m4 6 4 4 4-4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
      </Collapsible.Trigger>
      {#if control}
        <div class="setting-control setting-expander-control">
          {@render control({ labelId, descriptionId })}
        </div>
      {/if}
    </div>
    <Collapsible.Content class="setting-expander-content" hiddenUntilFound={false}>
      <div class="setting-expander-body">{@render children()}</div>
    </Collapsible.Content>
  </Collapsible.Root>
</div>
