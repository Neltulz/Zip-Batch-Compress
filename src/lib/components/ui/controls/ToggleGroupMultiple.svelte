<script lang="ts">
  import { ToggleGroup as ToggleGroupPrimitive } from "bits-ui";
  import "./controls.css";

  type Props = Omit<Extract<ToggleGroupPrimitive.RootProps, { type: "multiple" }>, "child" | "type">;

  let { value = $bindable([]), ref = $bindable(null), class: className = "", children, ...rest }: Props = $props();
</script>

<ToggleGroupPrimitive.Root {...rest} type="multiple" bind:value bind:ref class={["ui-control-toggle-group", className]} {children} />
