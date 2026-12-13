<script lang="ts">
  import { Menubar } from "bits-ui";
  import "../overlays.css";

  let {
    ref = $bindable(null),
    portal = {},
    sideOffset = 4,
    align = "start",
    collisionPadding = 8,
    ...props
  }: Menubar.ContentProps & { portal?: Omit<Menubar.PortalProps, "children"> } = $props();
</script>

<Menubar.Portal {...portal}>
  <Menubar.Content bind:ref {sideOffset} {align} {collisionPadding} {...props} />
</Menubar.Portal>
