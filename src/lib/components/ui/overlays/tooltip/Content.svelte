<script lang="ts">
  import { Tooltip } from "bits-ui";
  import "../overlays.css";

  let {
    ref = $bindable(null),
    portal = {},
    sideOffset = 6,
    collisionPadding = 8,
    ...props
  }: Tooltip.ContentProps & { portal?: Omit<Tooltip.PortalProps, "children"> } = $props();
</script>

<Tooltip.Portal {...portal}>
  <Tooltip.Content bind:ref {sideOffset} {collisionPadding} {...props} />
</Tooltip.Portal>
