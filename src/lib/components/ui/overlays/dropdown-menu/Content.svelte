<script lang="ts">
  import { DropdownMenu } from "bits-ui";
  import "../overlays.css";

  let {
    ref = $bindable(null),
    portal = {},
    sideOffset = 4,
    align = "start",
    collisionPadding = 8,
    ...props
  }: DropdownMenu.ContentProps & { portal?: Omit<DropdownMenu.PortalProps, "children"> } = $props();
</script>

<DropdownMenu.Portal {...portal}>
  <DropdownMenu.Content bind:ref {sideOffset} {align} {collisionPadding} {...props} />
</DropdownMenu.Portal>
