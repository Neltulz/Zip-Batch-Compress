<script lang="ts">
  import { Button as ButtonPrimitive } from "bits-ui";
  import "./forms.css";

  type Props = Extract<ButtonPrimitive.RootProps, { href?: never }> & {
    variant?: "default" | "primary" | "ghost" | "danger";
    size?: "default" | "small" | "icon";
  };

  let {
    ref = $bindable(null),
    type = "button",
    variant = "default",
    size = "default",
    class: className = "",
    children,
    ...rest
  }: Props = $props();
</script>

<ButtonPrimitive.Root
  {...rest}
  {type}
  bind:ref
  class={["ui-form-button", className]}
  data-variant={variant}
  data-size={size}
>
  {@render children?.()}
</ButtonPrimitive.Root>
