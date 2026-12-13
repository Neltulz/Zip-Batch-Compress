<script lang="ts">
  import { Textarea as TextareaPrimitive } from "bits-ui";
  import "./forms.css";

  type Props = Omit<TextareaPrimitive.RootProps, "child">;

  let {
    value = $bindable(""),
    ref = $bindable(null),
    rows = 4,
    class: className = "",
    ...rest
  }: Props = $props();
</script>

<TextareaPrimitive.Root {...rest} {rows} bind:value bind:ref class={["ui-form-textarea", className]} />
