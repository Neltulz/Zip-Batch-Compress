<script lang="ts">
  import { Dialog } from "bits-ui";
  import "../overlays.css";

  let {
    ref = $bindable(null),
    portal = {},
    overlay = {},
    showOverlay = true,
    forceMount = false,
    ...props
  }: Dialog.ContentProps & {
    portal?: Omit<Dialog.PortalProps, "children">;
    overlay?: Omit<Dialog.OverlayProps, "children" | "child" | "forceMount">;
    showOverlay?: boolean;
  } = $props();
</script>

<Dialog.Portal {...portal}>
  {#if showOverlay}<Dialog.Overlay {...overlay} {forceMount} />{/if}
  <Dialog.Content bind:ref {forceMount} {...props} />
</Dialog.Portal>
