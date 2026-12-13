<script lang="ts">
  import { Switch as SwitchPrimitive } from "bits-ui";
  import "./forms.css";

  type Props = Omit<SwitchPrimitive.RootProps, "children" | "child" | "value"> & {
    value?: string;
  };

  let {
    checked = $bindable(false),
    ref = $bindable(null),
    class: className = "",
    ...rest
  }: Props = $props();
</script>

<SwitchPrimitive.Root {...rest} bind:checked bind:ref class={["ui-form-switch", className]}>
  <SwitchPrimitive.Thumb class="ui-form-switch-thumb" />
</SwitchPrimitive.Root>
