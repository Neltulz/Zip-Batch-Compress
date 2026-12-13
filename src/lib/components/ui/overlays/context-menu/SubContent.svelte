<script lang="ts">
  import { ContextMenu } from "bits-ui";
  import "../overlays.css";

  let {
    ref = $bindable(null),
    portal = {},
    sideOffset = 4,
    collisionPadding = 8,
    ...props
  }: ContextMenu.SubContentProps & { portal?: Omit<ContextMenu.PortalProps, "children"> } = $props();
</script>

<ContextMenu.Portal {...portal}>
  <ContextMenu.SubContent bind:ref {sideOffset} {collisionPadding} {...props} />
</ContextMenu.Portal>
