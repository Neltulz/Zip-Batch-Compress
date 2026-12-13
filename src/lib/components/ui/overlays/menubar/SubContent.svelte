<script lang="ts">
  import { Menubar } from "bits-ui";
  import "../overlays.css";

  let {
    ref = $bindable(null),
    portal = {},
    sideOffset = 4,
    collisionPadding = 8,
    ...props
  }: Menubar.SubContentProps & { portal?: Omit<Menubar.PortalProps, "children"> } = $props();
</script>

<Menubar.Portal {...portal}>
  <Menubar.SubContent bind:ref {sideOffset} {collisionPadding} {...props} />
</Menubar.Portal>
