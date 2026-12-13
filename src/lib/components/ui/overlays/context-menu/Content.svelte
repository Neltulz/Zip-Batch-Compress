<script lang="ts">
  import { ContextMenu } from "bits-ui";
  import "../overlays.css";

  let {
    ref = $bindable(null),
    portal = {},
    collisionPadding = 8,
    ...props
  }: ContextMenu.ContentProps & { portal?: Omit<ContextMenu.PortalProps, "children"> } = $props();
</script>

<ContextMenu.Portal {...portal}>
  <ContextMenu.Content bind:ref {collisionPadding} {...props} />
</ContextMenu.Portal>
