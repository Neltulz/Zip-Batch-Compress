<script lang="ts">
  import { Label as LabelPrimitive } from "bits-ui";
  import "./forms.css";

  type Props = Omit<LabelPrimitive.RootProps, "child">;

  let { ref = $bindable(null), class: className = "", children, ...rest }: Props = $props();
</script>

<LabelPrimitive.Root {...rest} bind:ref class={["ui-form-label", className]}>
  {@render children?.()}
</LabelPrimitive.Root>
