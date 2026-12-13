<script lang="ts">
  import { RadioGroup as RadioGroupPrimitive } from "bits-ui";
  import "./forms.css";

  type Props = Omit<RadioGroupPrimitive.ItemProps, "children" | "child">;

  let { ref = $bindable(null), class: className = "", ...rest }: Props = $props();
</script>

<RadioGroupPrimitive.Item {...rest} bind:ref class={["ui-form-radio-item", className]}>
  <span class="ui-form-radio-dot" aria-hidden="true"></span>
</RadioGroupPrimitive.Item>
