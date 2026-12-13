<script lang="ts">
  import type { SettingGroupProps } from "./types";
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import "./settings.css";

  let { title, description, id, class: className = "", children, onReset, isDefault = false }: SettingGroupProps = $props();
  const uid = $props.id();
</script>

<section
  {id}
  class={`setting-group ${className}`}
  aria-labelledby={title ? `${uid}-title` : undefined}
  aria-describedby={description ? `${uid}-description` : undefined}
>
  {#if title || description}
    <div class="setting-group-heading">
      {#if title}
        <div class="setting-group-title"><h3 id={`${uid}-title`}>{title}</h3>{#if onReset}<button type="button" class="setting-reset" disabled={isDefault} aria-label={`Reset ${title} settings to defaults`} data-info-tooltip={isDefault ? undefined : `Reset ${title} settings to defaults`} onclick={onReset}><Undo2 size="1.333rem" aria-hidden="true" /></button>{/if}</div>
      {/if}
      {#if description}<p id={`${uid}-description`}>{description}</p>{/if}
    </div>
  {/if}
  <div class="setting-group-card">{@render children()}</div>
</section>
