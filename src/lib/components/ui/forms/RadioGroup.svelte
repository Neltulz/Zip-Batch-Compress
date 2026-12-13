<script lang="ts">
  import { RadioGroup as RadioGroupPrimitive } from "bits-ui";
  import "./forms.css";

  type Props = Omit<RadioGroupPrimitive.RootProps, "child">;

  let {
    value = $bindable(""),
    ref = $bindable(null),
    class: className = "",
    children,
    ...rest
  }: Props = $props();
</script>

<RadioGroupPrimitive.Root {...rest} bind:value bind:ref class={["ui-form-radio-group", className]}>
  {@render children?.()}
</RadioGroupPrimitive.Root>
