<script lang="ts">
  import { Toggle as TogglePrimitive } from "bits-ui";
  import "./controls.css";

  type Props = Omit<TogglePrimitive.RootProps, "child">;

  let {
    pressed = $bindable(false), ref = $bindable(null), type = "button",
    class: className = "", children, ...rest
  }: Props = $props();
</script>

<TogglePrimitive.Root {...rest} {type} bind:pressed bind:ref class={["ui-control-toggle", className]} {children} />
