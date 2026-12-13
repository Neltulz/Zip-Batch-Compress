<script lang="ts">
  import { DropdownMenu } from "bits-ui";
  import "../overlays.css";

  let {
    ref = $bindable(null),
    portal = {},
    sideOffset = 4,
    collisionPadding = 8,
    ...props
  }: DropdownMenu.SubContentProps & { portal?: Omit<DropdownMenu.PortalProps, "children"> } = $props();
</script>

<DropdownMenu.Portal {...portal}>
  <DropdownMenu.SubContent bind:ref {sideOffset} {collisionPadding} {...props} />
</DropdownMenu.Portal>
