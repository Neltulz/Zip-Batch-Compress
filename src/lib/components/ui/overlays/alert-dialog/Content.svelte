<script lang="ts">
  import { AlertDialog } from "bits-ui";
  import "../overlays.css";

  let {
    ref = $bindable(null),
    portal = {},
    overlay = {},
    showOverlay = true,
    forceMount = false,
    ...props
  }: AlertDialog.ContentProps & {
    portal?: Omit<AlertDialog.PortalProps, "children">;
    overlay?: Omit<AlertDialog.OverlayProps, "children" | "child" | "forceMount">;
    showOverlay?: boolean;
  } = $props();
</script>

<AlertDialog.Portal {...portal}>
  {#if showOverlay}<AlertDialog.Overlay {...overlay} {forceMount} />{/if}
  <AlertDialog.Content bind:ref {forceMount} {...props} />
</AlertDialog.Portal>
