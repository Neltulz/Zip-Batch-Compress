<script lang="ts">
  import type { Snippet } from "svelte";
  import { Select as SelectPrimitive } from "bits-ui";
  import type { SelectOption } from "./types";
  import "./forms.css";

  type SingleRootProps = Extract<SelectPrimitive.RootProps, { type: "single" }>;
  type Props = Omit<SingleRootProps, "type" | "items" | "children"> & {
    options: readonly SelectOption[];
    placeholder?: string;
    id?: string;
    label?: string;
    class?: string;
    ref?: HTMLElement | null;
    triggerProps?: Omit<SelectPrimitive.TriggerProps, "children" | "child" | "ref">;
    contentProps?: Omit<SelectPrimitive.ContentProps, "children" | "child">;
    item?: Snippet<[SelectOption, { selected: boolean; highlighted: boolean }]>;
  };

  let {
    options,
    value = $bindable(""),
    open = $bindable(false),
    ref = $bindable(null),
    placeholder = "Choose an option",
    id,
    label,
    class: className = "",
    triggerProps = {},
    contentProps = {},
    item,
    ...rest
  }: Props = $props();

  // Bits uses these labels for keyboard typeahead while the popup is closed.
  const items = $derived(options.map((option) => ({ ...option })));
  const selectedLabel = $derived(options.find((option) => option.value === value)?.label);
</script>

<SelectPrimitive.Root {...rest} type="single" {items} bind:value bind:open>
  <SelectPrimitive.Trigger
    {...triggerProps}
    id={id ?? triggerProps.id}
    aria-label={label ?? triggerProps["aria-label"]}
    bind:ref
    class={["ui-form-select-trigger", triggerProps.class, className]}
  >
    <span class="ui-form-select-value" data-placeholder={selectedLabel === undefined ? "" : undefined}>
      {selectedLabel ?? placeholder}
    </span>
    <svg class="ui-form-select-chevron" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path d="m4 6 4 4 4-4" />
    </svg>
  </SelectPrimitive.Trigger>
  <SelectPrimitive.Portal>
    <SelectPrimitive.Content
      sideOffset={4}
      align="start"
      {...contentProps}
      class={["ui-form-select-content", contentProps.class]}
    >
      <SelectPrimitive.ScrollUpButton class="ui-form-select-scroll ui-form-select-scroll-up" aria-hidden="true">▴</SelectPrimitive.ScrollUpButton>
      <SelectPrimitive.Viewport class="ui-form-select-viewport">
      {#each options as option (option.value)}
        <SelectPrimitive.Item
          value={option.value}
          label={option.label}
          disabled={option.disabled}
          class="ui-form-select-item"
        >
          {#snippet children({ selected, highlighted })}
            {#if item}
              {@render item(option, { selected, highlighted })}
            {:else}
              <span>{option.label}</span>
              <svg viewBox="0 0 16 16" fill="none" aria-hidden="true" class="ui-form-select-check">
                {#if selected}<path d="m3 8 3 3 7-7" />{/if}
              </svg>
            {/if}
          {/snippet}
        </SelectPrimitive.Item>
      {/each}
      </SelectPrimitive.Viewport>
      <SelectPrimitive.ScrollDownButton class="ui-form-select-scroll ui-form-select-scroll-down" aria-hidden="true">▾</SelectPrimitive.ScrollDownButton>
    </SelectPrimitive.Content>
  </SelectPrimitive.Portal>
</SelectPrimitive.Root>
