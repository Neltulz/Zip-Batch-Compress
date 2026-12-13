<script lang="ts">
  import { Slider as SliderPrimitive } from "bits-ui";
  import "./controls.css";

  type ThumbProps = Omit<SliderPrimitive.ThumbProps, "index" | "children" | "child" | "ref">;
  type Props = Omit<Extract<SliderPrimitive.RootProps, { type: "multiple" }>, "type" | "children" | "child"> & {
    label?: string;
    getThumbProps?: (index: number, value: number) => ThumbProps;
  };

  let {
    value = $bindable([0, 100]), ref = $bindable(null), label = "Value", getThumbProps,
    class: className = "", "aria-describedby": describedBy, ...rest
  }: Props = $props();
</script>

<SliderPrimitive.Root {...rest} type="multiple" bind:value bind:ref class={["ui-control-slider", className]}>
  {#snippet children({ thumbItems })}
    <span class="ui-control-slider-track"><SliderPrimitive.Range class="ui-control-slider-range" /></span>
    {#each thumbItems as thumb (thumb.index)}
      {@const thumbProps = getThumbProps?.(thumb.index, thumb.value) ?? {}}
      <SliderPrimitive.Thumb
        {...thumbProps}
        index={thumb.index}
        aria-label={thumbProps["aria-label"] ?? `${label} ${thumb.index + 1}`}
        aria-describedby={thumbProps["aria-describedby"] ?? describedBy}
        class={["ui-control-slider-thumb", thumbProps.class]}
      />
    {/each}
  {/snippet}
</SliderPrimitive.Root>
