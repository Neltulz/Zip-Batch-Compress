<script lang="ts">
  import { ToggleGroup as ToggleGroupPrimitive } from "bits-ui";
  import "./controls.css";

  type Props = Omit<ToggleGroupPrimitive.ItemProps, "child">;

  let { ref = $bindable(null), type = "button", class: className = "", children, ...rest }: Props = $props();
</script>

<ToggleGroupPrimitive.Item {...rest} {type} bind:ref class={["ui-control-toggle", className]} {children} />
