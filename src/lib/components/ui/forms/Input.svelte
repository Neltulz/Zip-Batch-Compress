<script lang="ts">
  import { Input as InputPrimitive } from "bits-ui";
  import "./forms.css";

  type Props = Omit<InputPrimitive.RootProps, "child">;

  let {
    value = $bindable(""),
    ref = $bindable(null),
    class: className = "",
    ...rest
  }: Props = $props();
</script>

<InputPrimitive.Root {...rest} bind:value bind:ref class={["ui-form-input", className]} />
