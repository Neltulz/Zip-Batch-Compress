<script lang="ts">
  import type { Snippet } from "svelte";
  import { Combobox as ComboboxPrimitive } from "bits-ui";
  import type { ComboboxOption } from "./types";
  import "./controls.css";

  type SingleProps = Extract<ComboboxPrimitive.RootProps, { type: "single" }>;
  type InputEvent = Parameters<NonNullable<ComboboxPrimitive.InputProps["oninput"]>>[0];
  type Props = Omit<SingleProps, "type" | "children" | "items" | "inputValue"> & {
    options: readonly ComboboxOption[];
    id?: string;
    label?: string;
    placeholder?: string;
    emptyMessage?: string;
    class?: string;
    ref?: ComboboxPrimitive.InputProps["ref"];
    inputProps?: Omit<ComboboxPrimitive.InputProps, "children" | "child" | "ref" | "defaultValue">;
    triggerProps?: Omit<ComboboxPrimitive.TriggerProps, "children" | "child">;
    contentProps?: Omit<ComboboxPrimitive.ContentProps, "children" | "child">;
    item?: Snippet<[ComboboxOption, { selected: boolean; highlighted: boolean }]>;
    filter?: (option: ComboboxOption, query: string) => boolean;
  };

  let {
    options, value = $bindable(""), open = $bindable(false), ref = $bindable(null),
    id, label, placeholder = "Search options", emptyMessage = "No matching options",
    class: className = "", inputProps = {}, triggerProps = {}, contentProps = {}, item,
    filter = (option, query) => option.label.toLocaleLowerCase().includes(query.toLocaleLowerCase()),
    allowDeselect = false, onOpenChange, ...rest
  }: Props = $props();

  let query = $state("");
  let inputText = $state("");
  const items = $derived(options.map((option) => ({ ...option })));
  const selectedLabel = $derived(options.find((option) => option.value === value)?.label ?? "");
  const filtered = $derived(query === "" ? options : options.filter((option) => filter(option, query)));

  // Leaving the editor restores the selected label; free text never becomes a value.
  $effect(() => {
    if (!open) {
      inputText = selectedLabel;
      query = "";
    }
  });

  function handleInput(event: InputEvent) {
    query = event.currentTarget.value;
    inputText = query;
    if (!open) {
      open = true;
      onOpenChange?.(true);
    }
    inputProps.oninput?.(event);
  }
</script>

<ComboboxPrimitive.Root
  {...rest} type="single" {items} {allowDeselect} {onOpenChange} bind:value bind:open
  inputValue={open ? inputText : selectedLabel}
>
  <div class={["ui-control-combobox", className]}>
    <ComboboxPrimitive.Input
      {...inputProps}
      id={id ?? inputProps.id}
      aria-label={label ?? inputProps["aria-label"]}
      placeholder={inputProps.placeholder ?? placeholder}
      oninput={handleInput}
      bind:ref
      class={["ui-control-combobox-input", inputProps.class]}
    />
    <ComboboxPrimitive.Trigger
      {...triggerProps}
      aria-label={triggerProps["aria-label"] ?? "Show options"}
      tabindex={triggerProps.tabindex ?? -1}
      class={["ui-control-combobox-trigger", triggerProps.class]}
    >
      <svg viewBox="0 0 16 16" fill="none" aria-hidden="true"><path d="m4 6 4 4 4-4" /></svg>
    </ComboboxPrimitive.Trigger>
  </div>
  <ComboboxPrimitive.Portal>
    <ComboboxPrimitive.Content sideOffset={4} align="start" {...contentProps} class={["ui-control-combobox-content", contentProps.class]}>
      <ComboboxPrimitive.ScrollUpButton class="ui-control-combobox-scroll ui-control-combobox-scroll-up" aria-hidden="true">▴</ComboboxPrimitive.ScrollUpButton>
      <ComboboxPrimitive.Viewport class="ui-control-combobox-viewport">
        {#each filtered as option (option.value)}
          <ComboboxPrimitive.Item value={option.value} label={option.label} disabled={option.disabled} class="ui-control-combobox-item">
            {#snippet children({ selected, highlighted })}
              {#if item}
                {@render item(option, { selected, highlighted })}
              {:else}
                <span>{option.label}</span>
                <svg viewBox="0 0 16 16" fill="none" aria-hidden="true">
                  {#if selected}<path d="m3 8 3 3 7-7" />{/if}
                </svg>
              {/if}
            {/snippet}
          </ComboboxPrimitive.Item>
        {:else}
          <div class="ui-control-combobox-empty" role="status">{emptyMessage}</div>
        {/each}
      </ComboboxPrimitive.Viewport>
      <ComboboxPrimitive.ScrollDownButton class="ui-control-combobox-scroll ui-control-combobox-scroll-down" aria-hidden="true">▾</ComboboxPrimitive.ScrollDownButton>
    </ComboboxPrimitive.Content>
  </ComboboxPrimitive.Portal>
</ComboboxPrimitive.Root>
