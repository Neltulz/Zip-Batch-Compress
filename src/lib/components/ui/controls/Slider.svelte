<script lang="ts">
  import { Slider as SliderPrimitive } from "bits-ui";
  import "./controls.css";

  type ThumbProps = Omit<SliderPrimitive.ThumbProps, "index" | "children" | "child" | "ref">;
  type Props = Omit<Extract<SliderPrimitive.RootProps, { type: "single" }>, "type" | "children" | "child"> & {
    label?: string;
    thumbProps?: ThumbProps;
  };

  let {
    min, step = 1, value = $bindable(min ?? (Array.isArray(step) ? Math.min(...step) : 0)),
    ref = $bindable(null), label,
    thumbProps = {}, class: className = "",
    "aria-label": ariaLabel, "aria-labelledby": labelledBy, "aria-describedby": describedBy,
    ...rest
  }: Props = $props();
</script>

<SliderPrimitive.Root {...rest} {min} {step} type="single" bind:value bind:ref class={["ui-control-slider", className]}>
  <span class="ui-control-slider-track"><SliderPrimitive.Range class="ui-control-slider-range" /></span>
  <SliderPrimitive.Thumb
    {...thumbProps}
    index={0}
    aria-label={thumbProps["aria-label"] ?? label ?? ariaLabel ?? "Value"}
    aria-labelledby={thumbProps["aria-labelledby"] ?? labelledBy}
    aria-describedby={thumbProps["aria-describedby"] ?? describedBy}
    class={["ui-control-slider-thumb", thumbProps.class]}
  />
</SliderPrimitive.Root>
