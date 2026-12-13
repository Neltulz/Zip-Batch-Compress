<script lang="ts">
  import { Checkbox as CheckboxPrimitive } from "bits-ui";
  import "./forms.css";

  type Props = Omit<CheckboxPrimitive.RootProps, "children" | "child" | "name"> & {
    name?: string;
  };

  let {
    checked = $bindable(false),
    indeterminate = $bindable(false),
    ref = $bindable(null),
    class: className = "",
    ...rest
  }: Props = $props();
</script>

<CheckboxPrimitive.Root
  {...rest}
  bind:checked
  bind:indeterminate
  bind:ref
  class={["ui-form-checkbox", className]}
>
  {#snippet children({ checked: isChecked, indeterminate: isIndeterminate })}
    <svg viewBox="0 0 16 16" fill="none" aria-hidden="true">
      {#if isIndeterminate}
        <path d="M3.5 8h9" />
      {:else if isChecked}
        <path d="m3 8 3 3 7-7" />
      {/if}
    </svg>
  {/snippet}
</CheckboxPrimitive.Root>
