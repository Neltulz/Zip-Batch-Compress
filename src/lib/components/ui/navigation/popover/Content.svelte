<script lang="ts">
  import { Popover } from "bits-ui";
  import type { ContentProps } from "./types";
  import "../navigation.css";

  let {
    ref = $bindable(null),
    portal = {},
    sideOffset = 6,
    align = "start",
    collisionPadding = 8,
    ...props
  }: ContentProps = $props();
</script>

<Popover.Portal {...portal}>
  <Popover.Content bind:ref {sideOffset} {align} {collisionPadding} {...props} />
</Popover.Portal>
