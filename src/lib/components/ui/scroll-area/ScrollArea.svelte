<script lang="ts">
  import { ScrollArea as ScrollAreaPrimitive } from "bits-ui";
  import "./scroll-area.css";

  type Props = Omit<ScrollAreaPrimitive.RootProps, "child"> & {
    orientation?: "vertical" | "horizontal" | "both";
    /** Accessible name for the keyboard-focusable scrolling viewport. */
    label?: string;
    viewportRef?: HTMLElement | null;
    viewportProps?: Omit<ScrollAreaPrimitive.ViewportProps, "children" | "ref">;
  };

  let {
    ref = $bindable(null),
    viewportRef = $bindable(null),
    orientation = "vertical",
    type = "auto",
    label,
    viewportProps = {},
    class: className = "",
    children,
    ...rest
  }: Props = $props();
</script>

<ScrollAreaPrimitive.Root
  {...rest}
  {type}
  bind:ref
  class={["ui-scroll-area", className]}
  data-orientation={orientation}
>
  <ScrollAreaPrimitive.Viewport
    {...viewportProps}
    bind:ref={viewportRef}
    role={viewportProps.role ?? "region"}
    tabindex={viewportProps.tabindex ?? -1}
    aria-label={label ?? viewportProps["aria-label"] ?? "Scrollable content"}
    class={["ui-scroll-area-viewport", viewportProps.class]}
  >
    {@render children?.()}
  </ScrollAreaPrimitive.Viewport>
  {#if orientation === "vertical" || orientation === "both"}
    <ScrollAreaPrimitive.Scrollbar
      orientation="vertical"
      class="ui-scroll-area-scrollbar"
      aria-hidden="true"
    >
      <ScrollAreaPrimitive.Thumb class="ui-scroll-area-thumb" />
    </ScrollAreaPrimitive.Scrollbar>
  {/if}
  {#if orientation === "horizontal" || orientation === "both"}
    <ScrollAreaPrimitive.Scrollbar
      orientation="horizontal"
      class="ui-scroll-area-scrollbar"
      aria-hidden="true"
    >
      <ScrollAreaPrimitive.Thumb class="ui-scroll-area-thumb" />
    </ScrollAreaPrimitive.Scrollbar>
  {/if}
  <ScrollAreaPrimitive.Corner class="ui-scroll-area-corner" aria-hidden="true" />
</ScrollAreaPrimitive.Root>
